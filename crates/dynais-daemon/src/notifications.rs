//! dbus-monitor --binary emits complete D-Bus messages, with no text escaping.
//! Decode Notify and the GSConnect notification envelope. A payload can never supply framing or another sender.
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
fn envelope(b: &[u8]) -> Option<([&str; 10], Cursor<'_>)> {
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
    Some((headers, c))
}

// GSConnect uses GApplication notifications on GNOME. Only a paired device
// and the unique name of its live service can produce a transient badge.
// Never forward caller names, message text, actions, or the notification ID.
pub fn phone_event(b: &[u8]) -> Option<(&str, &str, bool)> {
    let (h, mut body) = envelope(b)?;
    if h[1] != "/org/gtk/Notifications"
        || h[2] != "org.gtk.Notifications"
        || h[3] != "AddNotification"
        || h[8] != "ssa{sv}"
        || !h[7].starts_with(':')
        || h[7].len() > 128
    {
        return None;
    }
    body.align(8)?;
    if body.string(false)? != "org.gnome.Shell.Extensions.GSConnect" {
        return None;
    }
    let key = body.string(false)?;
    if key.len() > 1024 {
        return None;
    }
    let (device, event) = key.split_once('|')?;
    if device.is_empty() || device.len() > 160 {
        return None;
    }
    let call = event.starts_with("ringing|");
    if !call
        && !event.split('|').any(|part| {
            matches!(
                part,
                "sms"
                    | "com.android.mms"
                    | "com.android.messaging"
                    | "com.google.android.apps.messaging"
                    | "com.samsung.android.messaging"
                    | "com.textra"
                    | "com.moez.QKSMS"
            )
        })
    {
        return None;
    }
    body.array(8)?;
    (body.p == b.len()).then_some((h[7], device, call))
}

// Only exported string-target actions have a route that can safely be
// addressed to the original connection without impersonating the portal.
#[derive(Debug)]
pub struct Portal<'a> {
    pub owner: &'a str,
    pub id: &'a str,
    pub reply: Option<[&'a str; 4]>,
}
fn fields<'a>(mut dict: Cursor<'a>) -> Option<std::collections::BTreeMap<&'a str, &'a str>> {
    let mut result = std::collections::BTreeMap::new();
    while dict.p < dict.b.len() {
        dict.align(8)?;
        let key = dict.string(false)?;
        match dict.string(true)? {
            "s" => {
                let value = dict.string(false)?;
                if value.len() > 4096 || result.insert(key, value).is_some() {
                    return None;
                }
            }
            "b" | "i" | "u" => {
                dict.int()?;
            }
            "as" => {
                dict.array(4)?;
            }
            "(sv)" => {
                dict.align(8)?;
                dict.string(false)?;
                match dict.string(true)? {
                    "ay" => {
                        dict.array(1)?;
                    }
                    "as" => {
                        dict.array(4)?;
                    }
                    "s" => {
                        dict.string(false)?;
                    }
                    _ => return None,
                }
            }
            _ => return None,
        }
    }
    Some(result)
}
pub fn portal(b: &[u8]) -> Option<Portal<'_>> {
    let (h, mut c) = envelope(b)?;
    if h[1] != "/org/freedesktop/portal/desktop"
        || h[2] != "org.freedesktop.portal.Notification"
        || h[6] != "org.freedesktop.portal.Desktop"
        || !h[7].starts_with(':')
    {
        return None;
    }
    c.align(8)?;
    let id = c.string(false)?;
    if id.len() > 512 {
        return None;
    }
    let mut event = Portal {
        owner: h[7],
        id,
        reply: None,
    };
    match (h[3], h[8]) {
        ("RemoveNotification", "s") => {}
        ("AddNotification", "sa{sv}") => {
            let mut dict = c.array(8)?;
            // Capture the button's purpose and parameters from the same dictionary.
            // Top-level action/target keys never authorize a reply.
            let mut title = "";
            let mut body = "";
            let mut category = "";
            let mut pair = None;
            while dict.p < dict.b.len() {
                dict.align(8)?;
                let key = dict.string(false)?;
                let ty = dict.string(true)?;
                match ty {
                    "s" => {
                        let v = dict.string(false)?;
                        match key {
                            "title" => title = v,
                            "body" => body = v,
                            "category" => category = v,
                            _ => {}
                        }
                    }
                    "u" | "i" | "b" => {
                        dict.int()?;
                    }
                    "as" => {
                        dict.array(4)?;
                    }
                    "(sv)" => {
                        dict.align(8)?;
                        dict.string(false)?;
                        match dict.string(true)? {
                            "ay" => {
                                dict.array(1)?;
                            }
                            "as" => {
                                dict.array(4)?;
                            }
                            "s" => {
                                dict.string(false)?;
                            }
                            _ => return Some(event),
                        }
                    }
                    "aa{sv}" if key == "buttons" => {
                        let mut rows = dict.array(4)?;
                        while rows.p < rows.b.len() {
                            let button = fields(rows.array(8)?)?;
                            if button.get("purpose") == Some(&"im.reply-with-text") {
                                if pair.is_some() {
                                    return Some(event);
                                }
                                pair = Some((*button.get("action")?, *button.get("target")?));
                            }
                        }
                    }
                    _ => return Some(event),
                }
            }
            if let Some((action, target)) = pair {
                let action = action.strip_prefix("app.")?;
                if category == "im.received"
                    && !title.is_empty()
                    && title.len() <= 4096
                    && body.len() <= 65536
                    && !action.is_empty()
                    && action.len() <= 128
                    && action
                        .bytes()
                        .all(|x| x.is_ascii_alphanumeric() || b".-".contains(&x))
                {
                    event.reply = Some([title, body, action, target]);
                }
            }
        }
        _ => return None,
    }
    (c.p == b.len()).then_some(event)
}

pub fn decode<'a>(b: &'a [u8], watch: Option<(&str, &str)>) -> Option<Notice<'a>> {
    let (headers, mut c) = envelope(b)?;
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
    fn gtk_frame(app: &str, key: &str) -> Vec<u8> {
        fn string(b: &mut Vec<u8>, s: &str) {
            b.resize(b.len().next_multiple_of(4), 0);
            b.extend_from_slice(&(s.len() as u32).to_le_bytes());
            b.extend_from_slice(s.as_bytes());
            b.push(0);
        }
        let mut b = vec![b'l', 1, 0, 1];
        b.resize(16, 0);
        for (i, value) in [
            (1, "/org/gtk/Notifications"),
            (2, "org.gtk.Notifications"),
            (3, "AddNotification"),
            (7, ":1.42"),
        ] {
            b.resize(b.len().next_multiple_of(8), 0);
            b.extend_from_slice(&[i, 1, if i == 1 { b'o' } else { b's' }, 0]);
            string(&mut b, value);
        }
        b.resize(b.len().next_multiple_of(8), 0);
        b.extend_from_slice(b"\x08\x01g\0\x07ssa{sv}\0");
        let fields = (b.len() - 16) as u32;
        b[12..16].copy_from_slice(&fields.to_le_bytes());
        b.resize(b.len().next_multiple_of(8), 0);
        let start = b.len();
        string(&mut b, app);
        string(&mut b, key);
        b.resize((b.len().next_multiple_of(4) + 4).next_multiple_of(8), 0);
        let len = (b.len() - start) as u32;
        b[4..8].copy_from_slice(&len.to_le_bytes());
        b
    }

    #[test]
    fn gsconnect_only_forwards_origin_device_and_category() {
        let app = "org.gnome.Shell.Extensions.GSConnect";
        let call = gtk_frame(app, "d1|ringing|private caller");
        assert_eq!(phone_event(&call), Some((":1.42", "d1", true)));
        assert!(decode(&call, None).is_none());
        for n in 0..call.len() {
            assert!(phone_event(&call[..n]).is_none());
        }
        let sms = gtk_frame(app, "d2|0|com.android.messaging|31");
        assert_eq!(phone_event(&sms), Some((":1.42", "d2", false)));
        assert!(phone_event(&gtk_frame(app, "d2|app|not-sms")).is_none());
        assert!(phone_event(&gtk_frame("other", "d1|ringing|abc")).is_none());
    }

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
