#![cfg_attr(not(feature = "std"), no_std)]
// The README's examples call `DieInfo::backtrace`, so they are only compiled as doctests with the
// `std` feature.
#![cfg_attr(feature = "std", doc = include_str!("../README.md"))]
#![cfg_attr(
    not(feature = "std"),
    doc = "Deterrent methods for unwrapping `Option`s and `Result`s. See the README for details."
)]
#![warn(missing_docs)]

use core::fmt;
use core::panic::Location;
use core::sync::atomic::{AtomicPtr, Ordering};

/// What a [`DieHandler`] is told about where and why the program dies.
#[derive(Debug)]
pub struct DieInfo<'a> {
    location: &'static Location<'static>,
    message: fmt::Arguments<'a>,
    #[cfg(feature = "std")]
    backtrace: std::backtrace::Backtrace,
}

impl<'a> DieInfo<'a> {
    /// The location of the `die!` or `or_die` call that died.
    pub fn location(&self) -> &'static Location<'static> {
        self.location
    }

    /// The message to die with.
    pub fn message(&self) -> fmt::Arguments<'a> {
        self.message
    }

    /// The backtrace captured when dying. Like [`Backtrace::capture`](std::backtrace::Backtrace::capture),
    /// it is only captured if the `RUST_BACKTRACE` or `RUST_LIB_BACKTRACE` environment variable
    /// enables it.
    #[cfg(feature = "std")]
    pub fn backtrace(&self) -> &std::backtrace::Backtrace {
        &self.backtrace
    }
}

/// A global handler invoked by `die!` in place of panicking, if one has been set.
pub type DieHandler = fn(&DieInfo<'_>) -> !;

static DIE_HANDLER: AtomicPtr<()> = AtomicPtr::new(core::ptr::null_mut());

/// Sets a global handler that `die!` (and the `or_die` family) will call instead of panicking.
pub fn set_die_handler(handler: DieHandler) {
    DIE_HANDLER.store(handler as *mut (), Ordering::SeqCst);
}

/// Clears the global die handler, reverting `die!` to its default panicking behavior.
pub fn reset_die_handler() {
    DIE_HANDLER.store(core::ptr::null_mut(), Ordering::SeqCst);
}

fn die_handler() -> Option<DieHandler> {
    let ptr = DIE_HANDLER.load(Ordering::SeqCst);
    // SAFETY: `Option<DieHandler>` is guaranteed null-pointer-optimized, and `ptr` is either
    // null (unset) or a value stored from a `DieHandler` via `set_die_handler`.
    unsafe { core::mem::transmute::<*mut (), Option<DieHandler>>(ptr) }
}

#[doc(hidden)]
pub mod __private {
    use super::*;

    /// Calls the die handler, or panics with the message if none is set.
    ///
    /// Out of line and cold, so that the `or_die` methods inline only the happy path.
    #[cold]
    #[inline(never)]
    #[track_caller]
    pub fn die(message: fmt::Arguments<'_>) -> ! {
        if let Some(handler) = die_handler() {
            handler(&DieInfo {
                location: Location::caller(),
                message,
                #[cfg(feature = "std")]
                backtrace: std::backtrace::Backtrace::capture(),
            });
        }

        // The panic hook reports the location and, if enabled, the backtrace.
        panic!("{message}")
    }
}

/// Calls the die handler set with [`set_die_handler`], or panics if none is set.
///
/// Takes the same arguments as [`format!`](https://doc.rust-lang.org/std/macro.format.html):
///
/// ```should_panic
/// or_die::die!("could not load model, path = {:?}", "model.bin");
/// ```
#[macro_export]
macro_rules! die {
    ($($arg:tt)*) => {
        $crate::__private::die(::core::format_args!($($arg)*))
    };
}

/// Unwraps the value, or dies.
pub trait OrDie<T> {
    /// Returns the contained value, or dies with the error (`Result`) or without details
    /// (`Option`).
    #[track_caller]
    fn or_die(self) -> T;
}

/// Unwraps the value of a `Result`, or dies with the error mapped by a closure.
pub trait OrDieWithOnResult<T, FromErrorType, ToErrorType> {
    /// Returns the `Ok` value, or dies with `f(error)` formatted with `{:?}`.
    ///
    /// Pass [`ErrorReport`] as `f` to die with the whole error chain.
    #[track_caller]
    fn or_die_with<F: FnOnce(FromErrorType) -> ToErrorType>(self, f: F) -> T;
}

/// Unwraps the value of an `Option`, or dies with an error created by a closure.
pub trait OrDieWithOnOption<T, ToErrorType> {
    /// Returns the `Some` value, or dies with `f()` formatted with `{:?}`.
    #[track_caller]
    fn or_die_with<F: FnOnce() -> ToErrorType>(self, f: F) -> T;
}

/// Unwraps the value, or dies with a message.
pub trait OrDieWithMsg<T> {
    /// Returns the contained value, or dies with `msg` (and the error, for a `Result`).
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
