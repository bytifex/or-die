# Changelog

## Unreleased
- Documented the traits, their methods and `die!`; the README is now the crate documentation,
  and its examples are compiled as doctests.
- Fixed the README example, which imported the non-existent `or_die::OrDieWith`.
- `die!` no longer depends on `std` being in scope at the call site.
- Declared the minimum supported Rust version: 1.85.

## 1.4.0 - 2026-12-01
- Added `ErrorReport`, which formats an error followed by its chain of sources.

## 1.3.1 - 2026-10-01
- Fixed the expansion of `die!` depending on the features of the calling crate.

## 1.3.0 - 2026-10-01
- The die handler receives the caller's location, and in `std` mode a backtrace.

## 1.2.0 - 2026-10-01
- Added `set_die_handler` and `reset_die_handler`, to call a custom handler instead of
  panicking.

## 1.1.0 - 2026-02-23
- Updated the panic messages.

## 1.0.0 - 2026-02-23
- Initial release.
