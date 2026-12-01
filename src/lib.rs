#![cfg_attr(feature = "no-std", no_std)]
// The README's examples use the `std` die handler signature, so they are only compiled as
// doctests without the `no-std` feature.
#![cfg_attr(not(feature = "no-std"), doc = include_str!("../README.md"))]
#![cfg_attr(
    feature = "no-std",
    doc = "Deterrent methods for unwrapping `Option`s and `Result`s. See the README for details."
)]
#![warn(missing_docs)]

use core::sync::atomic::{AtomicPtr, Ordering};

/// A global handler invoked by `die!` in place of panicking, if one has been set.
#[cfg(not(feature = "no-std"))]
pub type DieHandler = fn(
    &'static core::panic::Location<'static>,
    std::backtrace::Backtrace,
    core::fmt::Arguments,
) -> !;
/// A global handler invoked by `die!` in place of panicking, if one has been set.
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

// Paths used by `die!`, so that its expansion does not depend on what is in scope at the call
// site (e.g. a local `std` module, or a `#![no_std]` calling crate).
#[doc(hidden)]
#[cfg(not(feature = "no-std"))]
pub mod __private {
    pub use std::backtrace::Backtrace;
}

/// Calls the die handler set with [`set_die_handler`], or panics if none is set.
///
/// Takes the same arguments as [`format!`]:
///
/// ```should_panic
/// or_die::die!("could not load model, path = {:?}", "model.bin");
/// ```
#[macro_export]
#[cfg(not(feature = "no-std"))]
macro_rules! die {
    ($($arg:tt)*) => {
        match $crate::die_handler() {
            ::core::option::Option::Some(handler) => handler(
                ::core::panic::Location::caller(),
                $crate::__private::Backtrace::capture(),
                ::core::format_args!($($arg)*),
            ),
            ::core::option::Option::None => ::core::panic!(
                "backtrace: {}, {}",
                $crate::__private::Backtrace::capture(),
                ::core::format_args!($($arg)*),
            ),
        }
    }
}

/// Calls the die handler set with [`set_die_handler`], or panics if none is set.
///
/// Takes the same arguments as [`core::format_args!`].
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
