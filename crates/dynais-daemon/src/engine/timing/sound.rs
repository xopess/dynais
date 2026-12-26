//! Only an explicitly selected, local PCM WAV is imported. Never ask an
//! external player to open an untrusted URL, playlist or command line.
use super::*;
use std::os::unix::fs::OpenOptionsExt;

const MAX_BYTES: u64 = 4 * 1024 * 1024;
struct Samples<'a> {
    data: &'a [u8],
    rate: u32,
    channels: u8,
}

fn u32le(b: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(..4)?.try_into().ok()?))
}

fn parse(bytes: &[u8]) -> Option<Samples<'_>> {
    if bytes.get(..4)? != b"RIFF"
        || bytes.get(8..12)? != b"WAVE"
        || u32le(&bytes[4..])? as usize != bytes.len() - 8
    {
        return None;
    }
    let mut fmt = None;
    let mut audio = None;
    let mut rest = &bytes[12..];
    while !rest.is_empty() {
        let tag = rest.get(..4)?;
        let size = u32le(&rest[4..])? as usize;
        let body = rest.get(8..)?;
        let chunk = body.get(..size)?;
        rest = body.get(size.checked_add(size % 2)?..)?;
        match tag {
            b"fmt " if fmt.is_none() => fmt = Some(chunk),
            b"data" if audio.is_none() => audio = Some(chunk),
            b"fmt " | b"data" => return None,
            _ => {}
        }
    }
    let f = fmt?;
    let data = audio?;
    if f.len() < 16
        || f[..2] != [1, 0]
        || f[14..16] != [16, 0]
        || f[3] != 0
        || !matches!(f[2], 1 | 2)
    {
        return None;
    }
    let rate = u32le(&f[4..])?;
    let channels = f[2];
    let frame = channels * 2;
    if !(8000..=96000).contains(&rate)
        || f[12..14] != [frame, 0]
        || u32le(&f[8..])? != rate * u32::from(frame)
        || data.is_empty()
        || !data.len().is_multiple_of(frame as usize)
        || data.len() > rate as usize * frame as usize * 10
    {
        return None;
    }
    Some(Samples {
        data,
        rate,
        channels,
    })
}

fn file() -> PathBuf {
    config_dir().join("timer-sound-v1.wav")
}

pub(super) fn configured() -> bool {
    fs::symlink_metadata(file()).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES)
}

fn read(file: &Path) -> io::Result<Vec<u8>> {
    let input = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(file)?;
    let m = input.metadata()?;
    if !m.is_file() || m.len() > MAX_BYTES {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::with_capacity(m.len() as usize);
    input.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != m.len() || parse(&bytes).is_none() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

fn import(source: &str, dest: &Path) -> io::Result<()> {
    if source.is_empty() {
        return match fs::remove_file(dest) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        };
    }
    let p = Path::new(source);
    if !p.is_absolute() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    dynais_core::config::replace_config_file(dest, &read(p)?)
}

impl DynaisEngine {
    pub(in crate::engine) fn timer_audio(self: &Arc<Self>, source: String) {
        {
            let st = self.state.state_guard();
            if !st.cfg.timer_sound || st.mode != "control_center" || st.cc_sub_menu != "timer" {
                return;
            }
        }
        let eng = Arc::clone(self);
        WRITES.run(move || {
            let failed = import(&source, &file()).is_err();
            let wav = configured();
            let mut st = eng.state.state_guard();
            st.timing.wav = wav;
            st.timing.wav_error = failed;
            st.timing.revision = st.timing.revision.wrapping_add(1);
            drop(st);
            eng.emit_groups(SIG_TIMING, 0);
        });
    }
}

pub(super) fn play() {
    let sample = read(&file()).ok();
    if let Some(s) = sample.as_deref().and_then(parse) {
        // SAFETY: playback is synchronous. The owned buffer outlives the call.
        unsafe { qt_timer_chime(s.data.as_ptr(), s.data.len(), s.rate, s.channels) };
    } else {
        // SAFETY: null selects the existing built-in chime.
        unsafe { qt_timer_chime(std::ptr::null(), 0, 0, 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_sound_does_not_replace_previous_choice() {
        let d = tempfile::tempdir().unwrap();
        let source = d.path().join("input.wav");
        let dest = d.path().join("previous");
        fs::write(&dest, b"unchanged").unwrap();
        for invalid in [
            b"RIFF".as_slice(),
            b"RIFF\x0c\0\0\0WAVEdata\xff\xff\xff\xff",
            b"#EXTM3U",
        ] {
            fs::write(&source, invalid).unwrap();
            assert!(import(source.to_str().unwrap(), &dest).is_err());
            assert_eq!(fs::read(&dest).unwrap(), b"unchanged");
        }
        assert!(import("https://example.invalid/file.wav", &dest).is_err());
        import("", &dest).unwrap();
        assert!(!dest.exists());
    }
}
