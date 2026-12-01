use or_die::{ErrorReport, OrDie, OrDieWithMsg, OrDieWithOnOption, OrDieWithOnResult, die};

// Guards the tests that die since the die handler is process-global state shared across
// test threads.
static DIE_HANDLER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Holds the die handler lock with no handler set, and resets the handler when dropped, even if
/// the test panics.
struct DefaultDieHandler {
    _guard: std::sync::MutexGuard<'static, ()>,
}

impl Drop for DefaultDieHandler {
    fn drop(&mut self) {
        or_die::reset_die_handler();
    }
}

fn default_die_handler() -> DefaultDieHandler {
    // A `#[should_panic]` test poisons the lock; the guarded state is still valid.
    let guard = DIE_HANDLER_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    or_die::reset_die_handler();
    DefaultDieHandler { _guard: guard }
}
static DIE_HANDLER_CALLED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

fn test_die_handler(info: &or_die::DieInfo) -> ! {
    DIE_HANDLER_CALLED.store(true, std::sync::atomic::Ordering::SeqCst);

    #[cfg(feature = "std")]
    let _: &std::backtrace::Backtrace = info.backtrace();

    panic!("location: {}, message: {}", info.location(), info.message());
}

/// Runs `f`, which must die, and returns the panic message.
fn die_message(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let payload = std::panic::catch_unwind(f).unwrap_err();
    payload.downcast_ref::<String>().unwrap().clone()
}

#[test]
fn set_die_handler_is_invoked_by_die() {
    let _handler = default_die_handler();
    DIE_HANDLER_CALLED.store(false, std::sync::atomic::Ordering::SeqCst);

    or_die::set_die_handler(test_die_handler);
    let message = die_message(|| die!("my error message, value = {}", 42));

    assert!(DIE_HANDLER_CALLED.load(std::sync::atomic::Ordering::SeqCst));
    assert!(
        message.ends_with(", message: my error message, value = 42"),
        "{message}"
    );
}

#[test]
fn set_die_handler_closure_is_invoked_by_die() {
    let _handler = default_die_handler();
    DIE_HANDLER_CALLED.store(false, std::sync::atomic::Ordering::SeqCst);

    or_die::set_die_handler(|info| test_die_handler(info));
    let result = std::panic::catch_unwind(|| {
        die!("my error message");
    });

    assert!(result.is_err());
    assert!(DIE_HANDLER_CALLED.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn die_handler_is_told_the_location_of_the_or_die_call() {
    let _handler = default_die_handler();
    or_die::set_die_handler(test_die_handler);

    // The line of the `or_die_with_msg` call below.
    let line = line!() + 2;
    let message = die_message(|| {
        None::<u8>.or_die_with_msg("my error message");
    });

    assert!(
        message.starts_with(&format!("location: {}:{line}:", file!())),
        "{message}"
    );
}

#[test]
fn reset_die_handler_restores_default_panic_behavior() {
    let _handler = default_die_handler();
    or_die::set_die_handler(test_die_handler);
    or_die::reset_die_handler();
    DIE_HANDLER_CALLED.store(false, std::sync::atomic::Ordering::SeqCst);

    let result = std::panic::catch_unwind(|| {
        die!("my error message");
    });

    assert!(result.is_err());
    assert!(!DIE_HANDLER_CALLED.load(std::sync::atomic::Ordering::SeqCst));
}

#[test]
fn die_without_handler_panics_with_just_the_message() {
    let _handler = default_die_handler();

    assert_eq!(
        die_message(|| die!("my error message, value = {}", 42)),
        "my error message, value = 42"
    );
}

#[test]
#[should_panic(expected = "could not read file, path = ")]
fn file_handling() {
    let _handler = default_die_handler();

    fn read_file_to_string(file_path: impl AsRef<std::path::Path>) -> String {
        std::fs::read_to_string(file_path.as_ref()).or_die_with(|e| {
            format!(
                "could not read file, path = {:?}, error = {e:?}",
                file_path.as_ref()
            )
        })
    }

    read_file_to_string("non-existing-file");
}

#[test]
#[should_panic(expected = "my error message")]
fn die() {
    let _handler = default_die_handler();

    die!("my error message");
}

#[test]
fn or_die_on_ok() {
    let value = Ok::<&str, u64>("foobar").or_die();
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error: error = '42'")]
fn or_die_on_err() {
    let _handler = default_die_handler();

    Err::<&str, u64>(42).or_die();
}

#[test]
fn or_die_on_some() {
    let value = Some::<&str>("foobar").or_die();
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error")]
fn or_die_on_none() {
    let _handler = default_die_handler();

    None::<&str>.or_die();
}

#[test]
fn or_die_with_on_ok() {
    let value =
        Ok::<&str, u64>("foobar").or_die_with(|e| format!("my error message, error = '{e}'"));
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error: error = '\"my error message, error = '42'\"'")]
fn or_die_with_on_err() {
    let _handler = default_die_handler();

    Err::<&str, u64>(42).or_die_with(|e| format!("my error message, error = '{e}'"));
}

#[test]
fn or_die_with_on_some() {
    let value = Some::<&str>("foobar").or_die_with(|| "my error message".to_string());
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error: error = '\"my error message\"'")]
fn or_die_with_on_none() {
    let _handler = default_die_handler();

    None::<&str>.or_die_with(|| "my error message".to_string());
}

#[test]
fn or_die_with_msg_on_ok() {
    let value = Ok::<&str, u64>("foobar").or_die_with_msg("my error message");
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error: message = 'my error message', error = '42'")]
fn or_die_with_msg_on_err() {
    let _handler = default_die_handler();

    Err::<&str, u64>(42).or_die_with_msg("my error message");
}

#[test]
fn or_die_with_msg_on_some() {
    let value = Some::<&str>("foobar").or_die_with_msg("my error message");
    assert_eq!(value, "foobar");
}

#[test]
#[should_panic(expected = "internal error: message = 'my error message'")]
fn or_die_with_msg_on_none() {
    let _handler = default_die_handler();

    None::<&str>.or_die_with_msg("my error message");
}

#[derive(Debug)]
struct OuterError(InnerError);

impl core::fmt::Display for OuterError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "could not load model")
    }
}

impl core::error::Error for OuterError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        Some(&self.0)
    }
}

#[derive(Debug)]
struct InnerError;

impl core::fmt::Display for InnerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "could not read file")
    }
}

impl core::error::Error for InnerError {}

#[test]
fn error_report_displays_every_error_of_the_chain_once() {
    assert_eq!(
        ErrorReport(&OuterError(InnerError)).to_string(),
        "could not load model: could not read file"
    );
}

#[test]
fn error_report_debug_displays_the_chain_too() {
    assert_eq!(
        format!("{:?}", ErrorReport(&OuterError(InnerError))),
        "could not load model: could not read file"
    );
}

fn load_model() -> Result<&'static str, OuterError> {
    Err(OuterError(InnerError))
}

#[test]
fn or_die_with_error_report_dies_with_the_error_chain() {
    let _handler = default_die_handler();

    let message = die_message(|| {
        load_model().or_die_with(ErrorReport);
    });

    assert!(
        message.contains("error = 'could not load model: could not read file'"),
        "{message}"
    );
}

#[test]
fn or_die_with_msg_on_error_report_dies_with_the_message_and_the_error_chain() {
    let _handler = default_die_handler();

    let message = die_message(|| {
        load_model()
            .map_err(ErrorReport)
            .or_die_with_msg("my error message");
    });

    assert!(
        message.contains(
            "message = 'my error message', error = 'could not load model: could not read file'"
        ),
        "{message}"
    );
}
