// The circuit breaker is process-wide, so run this in a separate test binary.
use dynais_core::boundary::{self, StateLock};
use std::sync::Mutex;

#[test]
fn panic_while_locked_cannot_escape_or_trigger_a_second_callback() {
    let lock = Mutex::new(12);
    boundary::callback(|| {
        let _guard = lock.state_guard();
        panic!("simulated callback failure");
    });
    assert!(boundary::failed() && lock.is_poisoned());
    assert_eq!(*lock.state_guard(), 12);
    let mut called = false;
    boundary::callback(|| called = true);
    assert!(!called);
}
