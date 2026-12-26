use dynais_core::{boundary, lyrics::Lyrics};
use std::sync::LazyLock;
static SERVICE: LazyLock<Lyrics> = LazyLock::new(Lyrics::default);

#[no_mangle]
extern "C" fn rust_lyrics_change(ticket: u64, clear: bool) {
    boundary::callback(|| SERVICE.change(ticket, clear));
}

// Both buffers belong to the calling worker and live until this function returns.
#[no_mangle]
unsafe extern "C" fn rust_lyrics_read(
    input: *const u8,
    len: usize,
    ticket: u64,
    output: *mut u8,
    cap: usize,
) -> usize {
    let mut n = 0;
    boundary::callback(|| {
        if input.is_null() || output.is_null() || len > 8192 {
            return;
        }
        let bytes = SERVICE.lookup(unsafe { std::slice::from_raw_parts(input, len) }, ticket);
        if !bytes.is_empty() && bytes.len() <= cap {
            unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len()) };
            n = bytes.len();
        }
    });
    n
}
