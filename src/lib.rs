#![cfg_attr(feature = "no-std", no_std)]

use core::sync::atomic::{AtomicPtr, Ordering};

/// A global handler invoked by `die!` in place of panicking, if one has been set.
#[cfg(not(feature = "no-std"))]
pub type DieHandler = fn(
    &'static core::panic::Location<'static>,
    std::backtrace::Backtrace,
    core::fmt::Arguments,
) -> !;
#[cfg(feature = "no-std")]
pub type DieHandler = fn(&'static core::panic::Location<'static>, core::fmt::Arguments) -> !;

static DIE_HANDLER: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

/// Sets a global handler that `die!` (and the `or_die` family) will call instead of panicking.
pub fn set_die_handler(handler: DieHandler) {
    DIE_HANDLER.store(handler as *mut (), Ordering::SeqCst);
}

/// Clears the global die handler, reverting `die!` to its default panicking behavior.
pub fn reset_die_handler() {
    DIE_HANDLER.store(core::ptr::null_mut(), Ordering::SeqCst);
}

#[doc(hidden)]
pub fn die_handler() -> Option<DieHandler> {
    let ptr = DIE_HANDLER.load(Ordering::SeqCst);
    // SAFETY: `Option<DieHandler>` is guaranteed null-pointer-optimized, and `ptr` is either
    // null (unset) or a value stored from a `DieHandler` via `set_die_handler`.
    unsafe { core::mem::transmute::<*mut (), Option<DieHandler>>(ptr) }
}

#[macro_export]
#[cfg(not(feature = "no-std"))]
macro_rules! die {
    ($($arg:tt)*) => {
        match $crate::die_handler() {
            ::core::option::Option::Some(handler) => handler(
                ::core::panic::Location::caller(),
                std::backtrace::Backtrace::capture(),
                ::core::format_args!($($arg)*),
            ),
            ::core::option::Option::None => ::core::panic!(
                "backtrace: {}, {}",
                std::backtrace::Backtrace::capture(),
                ::core::format_args!($($arg)*),
            ),
        }
    }
}

#[macro_export]
#[cfg(feature = "no-std")]
macro_rules! die {
    ($($arg:tt)*) => {
        match $crate::die_handler() {
            ::core::option::Option::Some(handler) => handler(
                ::core::panic::Location::caller(),
                ::core::format_args!($($arg)*),
            ),
            ::core::option::Option::None => ::core::panic!(
                $($arg)*,
            ),
        }
    }
}

pub trait OrDie<T> {
    #[track_caller]
    fn or_die(self) -> T;
}

pub trait OrDieWithOnResult<T, FromErrorType, ToErrorType> {
    #[track_caller]
    fn or_die_with<F: FnOnce(FromErrorType) -> ToErrorType>(self, f: F) -> T;
}

pub trait OrDieWithOnOption<T, ToErrorType> {
    #[track_caller]
    fn or_die_with<F: FnOnce() -> ToErrorType>(self, f: F) -> T;
}

pub trait OrDieWithMsg<T> {
    #[track_caller]
    fn or_die_with_msg(self, msg: &str) -> T;
}

/// Formats an error followed by its sources: `error: source: source of the source`.
///
/// Errors that link the error they wrap as their [`source`](core::error::Error::source) usually
/// describe only their own context in their message, so formatting them with `{}` shows only the
/// outermost message.
///
/// `Debug` prints the same as `Display`, so the chain shows up wherever an `or_die` method prints
/// the error with `{:?}`:
///
/// ```should_panic
/// use or_die::{ErrorReport, OrDieWithMsg, OrDieWithOnResult};
///
/// # fn run() -> Result<(), std::io::Error> { Err(std::io::Error::other("disk on fire")) }
/// run().or_die_with(ErrorReport);
/// run().map_err(ErrorReport).or_die_with_msg("could not run");
/// ```
///
/// It also borrows, e.g. for logging: `ErrorReport(&error)`.
pub struct ErrorReport<ErrorType>(pub ErrorType);

impl<ErrorType: core::error::Error> core::fmt::Display for ErrorReport<ErrorType> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.0)?;

        let mut source = self.0.source();
        while let Some(error) = source {
            write!(f, ": {error}")?;
            source = error.source();
        }

        Ok(())
    }
}

impl<ErrorType: core::error::Error> core::fmt::Debug for ErrorReport<ErrorType> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(self, f)
    }
}

impl<T, ErrorType: core::fmt::Debug> OrDie<T> for Result<T, ErrorType> {
    #[track_caller]
    #[inline(always)]
    fn or_die(self) -> T {
        match self {
            Ok(value) => value,
            Err(e) => {
                die!("internal error: error = '{:?}'", e);
            }
        }
    }
}

impl<T, FromErrorType, ToErrorType: core::fmt::Debug>
    OrDieWithOnResult<T, FromErrorType, ToErrorType> for Result<T, FromErrorType>
{
    #[track_caller]
    #[inline(always)]
    fn or_die_with<F: FnOnce(FromErrorType) -> ToErrorType>(self, f: F) -> T {
        match self {
            Ok(value) => value,
            Err(e) => {
                die!("internal error: error = '{:?}'", f(e));
            }
        }
    }
}

impl<T, ErrorType: core::fmt::Debug> OrDieWithMsg<T> for Result<T, ErrorType> {
    #[inline(always)]
    #[track_caller]
    fn or_die_with_msg(self, msg: &str) -> T {
        match self {
            Ok(value) => value,
            Err(e) => {
                die!("internal error: message = '{}', error = '{:?}'", msg, e);
            }
        }
    }
}

impl<T> OrDie<T> for Option<T> {
    #[inline(always)]
    #[track_caller]
    fn or_die(self) -> T {
        match self {
            Some(value) => value,
            None => {
                die!("internal error");
            }
        }
    }
}

impl<T, ToErrorType: core::fmt::Debug> OrDieWithOnOption<T, ToErrorType> for Option<T> {
    #[inline(always)]
    #[track_caller]
    fn or_die_with<F: FnOnce() -> ToErrorType>(self, f: F) -> T {
        match self {
            Some(value) => value,
            None => {
                die!("internal error: error = '{:?}'", f());
            }
        }
    }
}

impl<T> OrDieWithMsg<T> for Option<T> {
    #[inline(always)]
    #[track_caller]
    fn or_die_with_msg(self, msg: &str) -> T {
        match self {
            Some(value) => value,
            None => {
                die!("internal error: message = '{}'", msg);
            }
        }
    }
}
