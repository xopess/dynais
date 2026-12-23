//! dbus-monitor --binary emits complete D-Bus messages, with no text escaping.
//! Decode only Notify. A payload can never supply framing or another sender.
use std::io::{self, Read};

#[derive(Default, Debug)]
pub struct Notice<'a> {
    pub id: u32,
    pub app: &'a str,
    pub icon: &'a str,
    pub title: &'a str,
    pub text: &'a str,
    pub actions: Vec<(&'a str, &'a str)>,
    pub desktop: &'a str,
}
fn word(b: &[u8], le: bool) -> Option<usize> {
    let a = b.get(..4)?.try_into().ok()?;
    Some(
        (if le {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        }) as usize,
    )
}
struct Cursor<'a> {
    b: &'a [u8],
    p: usize,
    le: bool,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.p.checked_add(n)?;
        let v = self.b.get(self.p..end)?;
        self.p = end;
        Some(v)
    }
    fn align(&mut self, n: usize) -> Option<()> {
        self.take((n - self.p % n) % n)?;
        Some(())
    }
    fn int(&mut self) -> Option<usize> {
        self.align(4)?;
        word(self.take(4)?, self.le)
    }
    fn string(&mut self, sig: bool) -> Option<&'a str> {
        let n = if sig {
            self.take(1)?[0] as usize
        } else {
            self.int()?
        };
        let s = self.take(n)?;
        if self.take(1)?[0] != 0 || s.contains(&0) {
            return None;
        }
        std::str::from_utf8(s).ok()
    }
    fn array(&mut self, alignment: usize) -> Option<Cursor<'a>> {
        let n = self.int()?;
        self.align(alignment)?;
        Some(Cursor {
            b: self.take(n)?,
            p: 0,
            le: self.le,
        })
    }
}
const MAX: usize = 2 * 1024 * 1024;
pub fn read_frame(r: &mut impl Read, buf: &mut Vec<u8>) -> io::Result<()> {
    buf.resize(16, 0);
    r.read_exact(buf)?;
    let le = buf[0] == b'l';
    let bad = || io::Error::from(io::ErrorKind::InvalidData);
    if (!le && buf[0] != b'B') || buf[3] != 1 {
        return Err(bad());
    }
    let fields = word(&buf[12..], le).ok_or_else(bad)?;
    let body = word(&buf[4..], le).ok_or_else(bad)?;
    if fields > 65536 || body > MAX {
        return Err(bad());
    }
    buf.resize(16 + fields.next_multiple_of(8) + body, 0);
    r.read_exact(&mut buf[16..])
}
pub fn decode<'a>(b: &'a [u8], watch: Option<(&str, &str)>) -> Option<Notice<'a>> {
    if b.get(1) != Some(&1) {
        return None;
    }
    let mut c = Cursor {
        b,
        le: b[0] == b'l',
        p: 12,
    };
    let mut h = c.array(8)?;
    let mut headers = [""; 10];
    while h.p < h.b.len() {
        h.align(8)?;
        let key = usize::from(h.take(1)?[0]);
        let val = match h.string(true)? {
            "o" | "s" => h.string(false)?,
            "g" => h.string(true)?,
            "u" => {
                h.int()?;
                continue;
            }
            _ => return None,
        };
        *headers.get_mut(key)? = val;
    }
    if headers[3] != "Notify" {
        return None;
    }
    let signature = headers[8];
    if let Some((owner, dest)) = watch {
        if headers[2] != "org.kde.NotificationWatcher"
            || headers[7] != owner
            || headers[6] != dest
            || !matches!(signature, "ususssasa{sv}i" | "ussssasa{sv}i")
        {
            return None;
        }
    } else if headers[2] != "org.freedesktop.Notifications"
        || signature != "susssasa{sv}i"
        || headers[1] != "/org/freedesktop/Notifications"
    {
        return None;
    }
    c.align(8)?;
    let mut n = Notice::default();
    if watch.is_some() {
        n.id = c.int()? as u32;
    }
    n.app = c.string(false)?;
    if signature.contains("su") {
        c.int()?;
    }
    n.icon = c.string(false)?;
    n.title = c.string(false)?;
    n.text = c.string(false)?;
    if n.app.len() > 512 || n.icon.len() > 4096 || n.title.len() > 4096 || n.text.len() > 65536 {
        return None;
    }
    let mut actions = c.array(4)?;
    while n.id != 0 && actions.p < actions.b.len() && n.actions.len() < 16 {
        let key = actions.string(false)?;
        let label = actions.string(false)?;
        if !key.is_empty() && key.len() <= 256 && label.len() <= 512 {
            n.actions.push((key, label));
        }
    }
    let mut hints = c.array(8)?;
    c.int()?;
    if c.p != b.len() {
        return None;
    }
    while hints.p < hints.b.len() {
        hints.align(8)?;
        let key = hints.string(false)?;
        if key == "x-shell-sender" && watch.is_none() {
            return None;
        }
        match hints.string(true)? {
            "s" | "o" => {
                let v = hints.string(false)?;
                if key == "desktop-entry" && v.len() <= 256 {
                    n.desktop = v;
                }
            }
            "y" => {
                hints.take(1)?;
            }
            "u" | "i" | "b" => {
                hints.int()?;
            }
            "d" | "t" | "x" => {
                hints.align(8)?;
                hints.take(8)?;
            }
            "ay" => {
                hints.array(1)?;
            }
            "(iiibiiay)" => {
                hints.align(8)?;
                hints.take(24)?;
                hints.array(1)?;
            }
            _ => break, // unknown optional hint does not grant any capability
        }
    }
    Some(n)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_oversized_or_partial_frames() {
        let mut b = [0; 16];
        b[0] = b'l';
        b[3] = 1;
        b[7] = 1;
        assert!(read_frame(&mut &b[..], &mut Vec::new()).is_err());
        for i in 0..16 {
            assert!(decode(&b[..i], None).is_none());
        }
    }
}
