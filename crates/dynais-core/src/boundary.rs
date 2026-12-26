//! Rust owns the mutable buffers for the entire QApplication lifetime.
use std::{
    ffi::{c_char, c_int, CString},
    os::unix::ffi::OsStrExt,
    sync::{
        atomic::{AtomicBool, AtomicI32, Ordering},
        Mutex, MutexGuard,
    },
};
/// The Qt runner blocks until shutdown. Allow it to drop the transient
/// JSON allocation as soon as it has copied the bytes. The String itself
/// remains owned by the calling stack even if Qt fails before the copy.
#[repr(C)]
pub struct InitialJson<'a> {
    data: *const c_char,
    len: usize,
    owner: *mut std::ffi::c_void,
    borrow: std::marker::PhantomData<&'a mut String>,
    release: unsafe extern "C" fn(*mut std::ffi::c_void),
}
impl<'a> InitialJson<'a> {
    pub fn borrow(value: &'a mut String) -> Self {
        unsafe extern "C" fn release(owner: *mut std::ffi::c_void) {
            // The bridge invokes this synchronously, on the calling thread.
            unsafe { *owner.cast::<String>() = String::new() };
        }
        Self {
            data: value.as_ptr().cast(),
            len: value.len(),
            owner: std::ptr::from_mut(value).cast(),
            borrow: std::marker::PhantomData,
            release,
        }
    }
}

pub struct QtArgs {
    _storage: Vec<Vec<u8>>,
    pub argc: c_int,
    pub argv: Vec<*mut c_char>,
}
impl QtArgs {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let mut storage = std::env::args_os()
            .map(|a| CString::new(a.as_bytes()).map(CString::into_bytes_with_nul))
            .collect::<Result<Vec<_>, _>>()?;
        if storage.is_empty() {
            storage.push(b"dynais\0".to_vec());
        }
        let argc = c_int::try_from(storage.len())?;
        let mut argv: Vec<_> = storage.iter_mut().map(|a| a.as_mut_ptr().cast()).collect();
        argv.push(std::ptr::null_mut());
        Ok(Self {
            _storage: storage,
            argc,
            argv,
        })
    }
}
static FAULT: AtomicBool = AtomicBool::new(false);
static WAKE: AtomicI32 = AtomicI32::new(-1);
pub fn failed() -> bool {
    FAULT.load(Ordering::Acquire)
}
pub fn request_shutdown() {
    notify(0);
}
pub fn stop_fd() -> i32 {
    WAKE.load(Ordering::Acquire)
}
pub fn fault() {
    FAULT.store(true, Ordering::Release);
    notify(0);
}
extern "C" fn notify(_: i32) {
    let fd = WAKE.load(Ordering::Relaxed);
    if fd >= 0 {
        unsafe {
            let err = libc::__errno_location();
            let saved = *err;
            libc::write(fd, (&1u64 as *const u64).cast(), 8);
            *err = saved;
        }
    }
}
// No blocked signal mask leaks into launched applications. The only operation
// in the handler is a nonblocking async-signal-safe write to a process-lifetime fd.
pub fn shutdown_fd() -> std::io::Result<i32> {
    let fd = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    WAKE.store(fd, Ordering::Release);
    for sig in [libc::SIGINT, libc::SIGTERM] {
        let mut act: libc::sigaction = unsafe { std::mem::zeroed() };
        act.sa_sigaction = notify as *const () as usize;
        act.sa_flags = libc::SA_RESTART;
        if unsafe { libc::sigaction(sig, &act, std::ptr::null_mut()) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(fd)
}
pub fn callback(f: impl FnOnce()) {
    if failed() {
        return;
    }
    if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        std::mem::forget(payload);
        fault();
    }
}
pub trait StateLock<T> {
    fn state_guard(&self) -> MutexGuard<'_, T>;
}
impl<T> StateLock<T> for Mutex<T> {
    fn state_guard(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| {
            fault();
            e.into_inner()
        })
    }
}
/// Keep the Qt wire format at the boundary. Reject mismatched types, numeric
/// overflow and missing or surplus arguments before entering the dispatcher.
#[macro_export]
macro_rules! qt_commands {
    ($name:ident { $($wire:literal => $variant:ident { $($key:ident: $ty:ty),* }),* $(,)? }) => {
        pub(super) enum $name { $($variant { $($key: $ty),* }),* }
        impl $name {
            pub(super) fn decode(method:&str, args:&[serde_json::Value]) -> Option<Self> {
                let mut fields = args.iter();
                let command = match method {
                    $($wire => Self::$variant {
                        $($key: <$ty as serde::Deserialize>::deserialize(fields.next()?).ok()?),*
                    },)*
                    _ => return None,
                };
                fields.next().is_none().then_some(command)
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sentinel() {
        let a = QtArgs::new().unwrap();
        assert!(a.argv[a.argc as usize].is_null());
        assert!(a.argc > 0);
    }
}
