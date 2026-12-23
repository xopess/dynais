//! Linux UAPI inet_diag.h + tcp.h. All fields used here are native endian.
//! Parse bytes instead of casting: tcp_info is variable length and unaligned.
use super::{ProcessSample, TcpSocket, Traffic};
use std::{
    collections::HashMap,
    fs, mem,
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    time::Instant,
};

const SOCK_DIAG_BY_FAMILY: u16 = 20;
const INET_DIAG_INFO: u16 = 2;
const HEADER: usize = 16;
const MSG: usize = 72;
type Dump = HashMap<u64, (u32, Traffic)>;

fn field<const N: usize>(data: &[u8], at: usize) -> Option<[u8; N]> {
    data.get(at..at + N)?.try_into().ok()
}

fn socket(data: &[u8], uid: u32, out: &mut Dump) -> Option<()> {
    let inode = u32::from_ne_bytes(field(data, 68)?);
    if inode == 0 || u32::from_ne_bytes(field(data, 64)?) != uid {
        return Some(());
    }
    let cookie = u32::from_ne_bytes(field(data, 44)?) as u64
        | ((u32::from_ne_bytes(field(data, 48)?) as u64) << 32);
    if cookie == 0 || cookie == u64::MAX {
        return Some(());
    }
    let mut attrs = data.get(MSG..)?;
    while !attrs.is_empty() {
        let len = u16::from_ne_bytes(field(attrs, 0)?) as usize;
        let value = attrs.get(4..len)?;
        if u16::from_ne_bytes(field(attrs, 2)?) == INET_DIAG_INFO {
            // tcpi_bytes_acked and tcpi_bytes_received (Linux >= 4.2).
            out.insert(
                cookie,
                (
                    inode,
                    Traffic {
                        sent: u64::from_ne_bytes(field(value, 120)?),
                        received: u64::from_ne_bytes(field(value, 128)?),
                    },
                ),
            );
            return Some(());
        }
        attrs = attrs.get(len.next_multiple_of(4)..)?;
    }
    None
}

fn packet(mut bytes: &[u8], family: u8, uid: u32, out: &mut Dump) -> Option<bool> {
    while !bytes.is_empty() {
        let len = u32::from_ne_bytes(field(bytes, 0)?) as usize;
        let flags = u16::from_ne_bytes(field(bytes, 6)?);
        if flags & 0x10 != 0 || u32::from_ne_bytes(field(bytes, 8)?) != family as u32 {
            return None;
        } // NLM_F_DUMP_INTR
        let data = bytes.get(HEADER..len)?;
        match u16::from_ne_bytes(field(bytes, 4)?) {
            3 if data.is_empty() || i32::from_ne_bytes(field(data, 0)?) == 0 => return Some(true),
            2 if family == libc::AF_INET6 as u8
                && i32::from_ne_bytes(field(data, 0)?) == -libc::EAFNOSUPPORT =>
            {
                return Some(true)
            }
            SOCK_DIAG_BY_FAMILY if *data.first()? == family => socket(data, uid, out)?,
            _ => return None,
        }
        bytes = bytes.get(len.next_multiple_of(4)..)?;
    }
    Some(false)
}

fn dump() -> Option<Dump> {
    let raw = unsafe {
        libc::socket(
            libc::AF_NETLINK,
            libc::SOCK_RAW | libc::SOCK_CLOEXEC,
            libc::NETLINK_SOCK_DIAG,
        )
    };
    if raw < 0 {
        return None;
    }
    let fd = unsafe { OwnedFd::from_raw_fd(raw) };
    let mut peer: libc::sockaddr_nl = unsafe { mem::zeroed() };
    peer.nl_family = libc::AF_NETLINK as _;
    let mut buf = vec![0u8; 65536];
    let mut out = Dump::new();
    let uid = unsafe { libc::getuid() };
    let started = Instant::now();
    for family in [libc::AF_INET as u8, libc::AF_INET6 as u8] {
        let mut req = [0u8; HEADER + 56]; // nlmsghdr + inet_diag_req_v2
        req[..4].copy_from_slice(&72u32.to_ne_bytes());
        req[4..6].copy_from_slice(&SOCK_DIAG_BY_FAMILY.to_ne_bytes());
        req[6..8].copy_from_slice(&0x301u16.to_ne_bytes()); // REQUEST | DUMP
        req[8..12].copy_from_slice(&(family as u32).to_ne_bytes());
        req[16..19].copy_from_slice(&[family, libc::IPPROTO_TCP as u8, 1 << (INET_DIAG_INFO - 1)]);
        req[20..24].copy_from_slice(&(!(1u32 << 10 | 1 << 6)).to_ne_bytes()); // skip LISTEN and TIME_WAIT
        if unsafe {
            libc::sendto(
                raw,
                req.as_ptr().cast(),
                req.len(),
                0,
                (&raw const peer).cast(),
                mem::size_of_val(&peer) as _,
            )
        } != req.len() as isize
        {
            return None;
        }
        loop {
            let mut p = libc::pollfd {
                fd: fd.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            if started.elapsed().as_millis() > 250 || unsafe { libc::poll(&mut p, 1, 100) } != 1 {
                return None;
            }
            let mut from: libc::sockaddr_nl = unsafe { mem::zeroed() };
            let mut size = mem::size_of_val(&from) as libc::socklen_t;
            let n = unsafe {
                libc::recvfrom(
                    raw,
                    buf.as_mut_ptr().cast(),
                    buf.len(),
                    libc::MSG_TRUNC | libc::MSG_DONTWAIT,
                    (&raw mut from).cast(),
                    &mut size,
                )
            };
            if n <= 0 || size as usize != mem::size_of_val(&from) || from.nl_pid != 0 {
                return None;
            }
            if packet(buf.get(..n as usize)?, family, uid, &mut out)? {
                break;
            }
        }
    }
    Some(out)
}

#[derive(Default)]
pub(super) struct Owners {
    // Cookie, PID, start time and descriptor must all still match.
    known: HashMap<u64, Vec<(u32, u64, u32)>>,
    // Keep a bounded set of unfinished scans. Large browser processes can
    // own more descriptors than a single pass should visit.
    partial: HashMap<u32, (u64, fs::ReadDir)>,
    cursor: usize,
    primed: bool,
}
fn inode(pid: u32, fd: u32) -> Option<u32> {
    let link = fs::read_link(format!("/proc/{pid}/fd/{fd}")).ok()?;
    link.to_str()?
        .strip_prefix("socket:[")?
        .strip_suffix(']')?
        .parse()
        .ok()
}

impl Owners {
    pub(super) fn sample(
        &mut self,
        procs: &HashMap<u32, ProcessSample>,
        previous: Option<&HashMap<u64, TcpSocket>>,
    ) -> Option<(Instant, HashMap<u64, TcpSocket>)> {
        let sockets = dump()?;
        let now = Instant::now();
        self.known.retain(|cookie, _| sockets.contains_key(cookie));
        let mut missing = false;
        for (&cookie, &(ino, traffic)) in &sockets {
            if !previous
                .and_then(|p| p.get(&cookie))
                .is_some_and(|old| traffic.bytes_since(old.traffic) > 0)
            {
                continue;
            }
            let owners = self.known.entry(cookie).or_default();
            owners.retain(|&(pid, start, fd)| {
                procs.get(&pid).is_some_and(|p| p.start_ticks == start)
                    && inode(pid, fd) == Some(ino)
            });
            missing |= owners.is_empty();
        }
        if missing {
            // Capture every socket encountered in this pass, including idle
            // ones. Otherwise each newly active connection costs a full scan.
            let wanted: HashMap<_, _> = sockets
                .iter()
                .map(|(&cookie, &(ino, _))| (ino, cookie))
                .collect();
            self.partial
                .retain(|pid, (start, _)| procs.get(pid).is_some_and(|p| p.start_ticks == *start));
            let mut pids: Vec<_> = procs.keys().copied().collect();
            pids.sort_unstable();
            let mut budget = if self.primed { 2048 } else { 16384 };
            self.primed = true;
            for _ in 0..pids.len() {
                if budget == 0 || now.elapsed().as_millis() > 25 {
                    break;
                }
                let pid = pids[self.cursor % pids.len()];
                self.cursor = self.cursor.wrapping_add(1);
                let mut entries = match self.partial.remove(&pid) {
                    Some((_, entries)) => entries,
                    None => match fs::read_dir(format!("/proc/{pid}/fd")) {
                        Ok(entries) => entries,
                        Err(_) => continue,
                    },
                };
                let limit = budget.min(4096);
                for index in 0..=limit {
                    if index == limit || (index % 128 == 0 && now.elapsed().as_millis() > 25) {
                        if self.partial.len() < 8 {
                            self.partial.insert(pid, (procs[&pid].start_ticks, entries));
                        }
                        break;
                    }
                    let Some(entry) = entries.next() else { break };
                    budget -= 1;
                    let Ok(entry) = entry else { continue };
                    let Ok(fd) = entry.file_name().to_string_lossy().parse() else {
                        continue;
                    };
                    let Some(cookie) = inode(pid, fd).and_then(|ino| wanted.get(&ino)) else {
                        continue;
                    };
                    let list = self.known.entry(*cookie).or_default();
                    let owner = (pid, procs[&pid].start_ticks, fd);
                    if !list.contains(&owner) {
                        list.push(owner);
                    }
                }
            }
        } else {
            self.partial.clear();
        }
        Some((
            now,
            sockets
                .into_iter()
                .map(|(cookie, (_, traffic))| {
                    let owners = self
                        .known
                        .get(&cookie)
                        .into_iter()
                        .flatten()
                        .map(|v| v.0)
                        .collect();
                    (cookie, TcpSocket { owners, traffic })
                })
                .collect(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diag_rejects_incomplete_or_interrupted_messages() {
        let mut b = [0u8; 228];
        b[..4].copy_from_slice(&228u32.to_ne_bytes());
        b[4..6].copy_from_slice(&20u16.to_ne_bytes());
        b[8..12].copy_from_slice(&2u32.to_ne_bytes());
        b[16] = 2;
        b[60] = 1;
        b[84] = 1;
        b[88..90].copy_from_slice(&140u16.to_ne_bytes());
        b[90..92].copy_from_slice(&2u16.to_ne_bytes());
        b[212..220].copy_from_slice(&123u64.to_ne_bytes());
        b[220..].copy_from_slice(&456u64.to_ne_bytes());
        let mut d = Dump::new();
        for i in 1..b.len() {
            assert_eq!(packet(&b[..i], 2, 0, &mut d), None);
        }
        assert_eq!(packet(&b, 2, 0, &mut d), Some(false));
        let t = d.values().next().unwrap().1;
        assert_eq!((t.sent, t.received), (123, 456));
        b[6..8].copy_from_slice(&16u16.to_ne_bytes());
        assert_eq!(packet(&b, 2, 0, &mut d), None);
    }
    #[test]
    #[ignore = "requires Linux SOCK_DIAG and IPv4/IPv6 loopback"]
    fn live_tcp_counters() {
        use std::{
            io::{Read, Write},
            net::{TcpListener, TcpStream},
            os::unix::fs::MetadataExt,
        };
        for addr in ["127.0.0.1:0", "[::1]:0"] {
            let listener = TcpListener::bind(addr).unwrap();
            let mut a = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
            let mut b = listener.accept().unwrap().0;
            let ino = fs::metadata(format!("/proc/self/fd/{}", b.as_raw_fd()))
                .unwrap()
                .ino();
            let count = || {
                dump()
                    .unwrap()
                    .into_values()
                    .find(|v| v.0 as u64 == ino)
                    .unwrap()
                    .1
                    .received
            };
            let pid = std::process::id();
            let procs = HashMap::from([(
                pid,
                ProcessSample {
                    start_ticks: 1,
                    cpu_ticks: 0,
                    disk: None,
                    rss_kib: 0,
                    pss: None,
                },
            )]);
            let mut owners = Owners::default();
            let before = owners.sample(&procs, None).unwrap().1;
            let start = count();
            a.write_all(&[1; 512]).unwrap();
            b.read_exact(&mut [0; 512]).unwrap();
            assert_eq!(count() - start, 512);
            let after = owners.sample(&procs, Some(&before)).unwrap().1;
            let cookie = dump()
                .unwrap()
                .into_iter()
                .find(|(_, v)| v.0 as u64 == ino)
                .unwrap()
                .0;
            assert_eq!(after[&cookie].owners, vec![pid]);
        }
    }
}
