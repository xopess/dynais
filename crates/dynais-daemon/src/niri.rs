//! Niri's event stream carries changes to window focus and layout separately.
//! Only the focused window is retained. Older versions lack an explicit flag.
use super::WatchInput;
use dynais_core::ipc;
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::Path,
    time::Duration,
};

fn request(path: &Path, kind: &str) -> io::Result<UnixStream> {
    let mut s = UnixStream::connect(path)?;
    ipc::verify(&s)?;
    s.set_read_timeout(Some(Duration::from_millis(700)))?;
    s.set_write_timeout(Some(Duration::from_millis(700)))?;
    writeln!(s, "\"{kind}\"")?;
    Ok(s)
}

fn frame(reader: &mut impl BufRead) -> io::Result<Value> {
    let mut bytes = Vec::new();
    reader.take(4 * 1024 * 1024).read_until(b'\n', &mut bytes)?;
    if bytes.last() != Some(&b'\n') {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}

fn query(path: &Path, kind: &str) -> io::Result<Value> {
    let reply = frame(&mut BufReader::new(request(path, kind)?))?;
    reply["Ok"]
        .get(kind)
        .cloned()
        .ok_or(io::ErrorKind::InvalidData.into())
}

fn fullscreen(window: &Value, output: &Value) -> bool {
    if let Some(fs) = window["is_fullscreen"]
        .as_bool()
        .or_else(|| window["fullscreen"].as_bool())
    {
        return fs;
    }
    if window["is_floating"] == true {
        return false;
    }
    let layout = &window["layout"];
    ["width", "height"].iter().enumerate().all(|(i, key)| {
        let pos = layout["tile_pos_in_workspace_view"][i]
            .as_f64()
            .unwrap_or_default();
        let size = output["logical"][*key].as_f64();
        pos.abs() <= 2.0
            && size
                .zip(layout["tile_size"][i].as_f64())
                .is_some_and(|(a, b)| a > 0.0 && (a - b).abs() <= 2.0)
    })
}

fn changed(
    window: &mut Value,
    event: &Value,
    mut focused: impl FnMut() -> io::Result<Value>,
) -> io::Result<bool> {
    if let Some(windows) = event["WindowsChanged"]["windows"].as_array() {
        *window = windows
            .iter()
            .find(|w| w["is_focused"] == true)
            .cloned()
            .unwrap_or_default();
    } else if let Some(w) = event["WindowOpenedOrChanged"].get("window") {
        if w["is_focused"] != true {
            if w["id"] != window["id"] {
                return Ok(false);
            }
            *window = Value::Null;
        } else {
            let relevant = [
                "id",
                "app_id",
                "pid",
                "layout",
                "is_fullscreen",
                "fullscreen",
                "is_floating",
                "workspace_id",
            ];
            if relevant.iter().all(|&k| w[k] == window[k]) {
                return Ok(false);
            }
            *window = w.clone();
        }
    } else if let Some(id) = event["WindowFocusChanged"].get("id") {
        *window = if id.is_null() {
            Value::Null
        } else {
            focused()?
        };
    } else if let Some(id) = event["WindowClosed"].get("id") {
        if id != &window["id"] {
            return Ok(false);
        }
        *window = Value::Null;
    } else if let Some(changes) = event["WindowLayoutsChanged"]["changes"].as_array() {
        let Some(row) = changes
            .iter()
            .find(|c| !window.is_null() && c[0] == window["id"])
        else {
            return Ok(false);
        };
        window["layout"] = row[1].clone();
    } else if event.get("WorkspacesChanged").is_some() || event.get("WorkspaceActivated").is_some()
    {
        *window = focused()?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

pub fn listen(path: &Path, mut emit: impl FnMut(bool, &str, u32)) -> io::Result<()> {
    let mut stream = BufReader::with_capacity(1, request(path, "EventStream")?);
    if frame(&mut stream)?["Ok"].is_null() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    stream.get_ref().set_read_timeout(None)?;
    // A one-byte reader for the short handshake avoids consuming queued events.
    let mut window = Value::Null;
    let mut reader = BufReader::new(WatchInput(stream.into_inner()));
    loop {
        let event = frame(&mut reader)?;
        // A transient focus query failure (output removal, for example)
        // must not tear down the event stream for the rest of the session.
        if !changed(&mut window, &event, || query(path, "FocusedWindow")).unwrap_or(false) {
            continue;
        }
        let output = if window.is_null() {
            Value::Null
        } else {
            match query(path, "FocusedOutput") {
                Ok(out) => out,
                Err(_)
                    if window["is_fullscreen"].is_boolean()
                        || window["fullscreen"].is_boolean() =>
                {
                    Value::Null
                }
                Err(_) => continue,
            }
        };
        let rect = &output["logical"];
        if let (Some(x), Some(y)) = (rect["x"].as_i64(), rect["y"].as_i64()) {
            unsafe {
                crate::ffi::qt_focus_point(x as i32, y as i32, false);
            }
        }
        emit(
            fullscreen(&window, &output),
            window["app_id"].as_str().unwrap_or_default(),
            window["pid"].as_u64().unwrap_or_default() as u32,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn event_stream_handles_batched_frames_without_a_cli() {
        use std::os::unix::net::UnixListener;
        let path = std::env::temp_dir().join(format!("dynais-niri-{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path).unwrap();
        let mock = std::thread::spawn(move || {
            let next = |expected: &str| {
                let (mut socket, _) = listener.accept().unwrap();
                assert_eq!(frame(&mut BufReader::new(&mut socket)).unwrap(), expected);
                socket
            };
            let mut stream = next("EventStream");
            let initial = json!({"WindowsChanged":{"windows":[{"id":8,"pid":99,"app_id":"mpv","is_focused":true,"layout":{"tile_size":[1920,1080]}}]}});
            let closed = json!({"WindowClosed":{"id":8}});
            writeln!(stream, "{{\"Ok\":\"Handled\"}}\n{initial}\n{closed}").unwrap();
            let mut out = next("FocusedOutput");
            writeln!(
                out,
                "{}",
                json!({"Ok":{"FocusedOutput":{"logical":{"width":1920,"height":1080}}}})
            )
            .unwrap();
        });
        let mut frames = Vec::new();
        let result = listen(&path, |fs, app, pid| {
            frames.push((fs, app.to_string(), pid))
        });
        mock.join().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(
            frames,
            [(true, "mpv".into(), 99), (false, String::new(), 0)]
        );
    }

    #[test]
    fn normal_windows_enter_and_leave_fullscreen() {
        let out = json!({"logical":{"width":1920,"height":1080}});
        let mut w = Value::Null;
        let state = json!({"WindowsChanged":{"windows":[{"id":4,"app_id":"player","is_focused":true,
            "layout":{"tile_size":[1920,1080],"tile_pos_in_workspace_view":[0,0]}}]}});
        assert!(changed(&mut w, &state, || unreachable!()).unwrap());
        assert!(fullscreen(&w, &out));
        let resized = json!({"WindowLayoutsChanged":{"changes":[[4,{"tile_size":[1920,1000]}]]}});
        assert!(changed(&mut w, &resized, || unreachable!()).unwrap());
        assert!(!fullscreen(&w, &out));
        w["is_fullscreen"] = json!(true);
        assert!(fullscreen(&w, &out));
        let close = json!({"WindowClosed":{"id":4}});
        assert!(changed(&mut w, &close, || unreachable!()).unwrap());
        assert!(!fullscreen(&w, &out));
    }
}
