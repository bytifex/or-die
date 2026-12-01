# Changelog

## 2.0.0
### Breaking changes
- The `no-std` feature is replaced by a `std` feature, enabled by default. Features in Cargo are
  merged across the dependency graph, so a crate enabling `no-std` changed the API for every
  other crate depending on `or-die`.
  - Replace `features = ["no-std"]` with `default-features = false`.
- A die handler now takes a single `&DieInfo`, with the same signature with and without `std`:
  - `fn(location, backtrace, args) -> !` becomes `fn(info: &DieInfo) -> !`, using
    `info.location()`, `info.backtrace()` (only with `std`) and `info.message()`.
- Without a handler, dying panics with just the message. It used to prefix it with the backtrace
  (`backtrace: disabled backtrace, ...` if backtraces were disabled); the panic hook prints the
  backtrace when `RUST_BACKTRACE` enables it. Code matching the panic message may need updating.
- The hidden `die_handler()` function is removed.

### Other changes
- The backtrace is only captured if a die handler is set.
- The dying path is out of line and `#[cold]`, so the `or_die` methods inline only the happy
  path.
- Documented the traits, their methods and `die!`; the README is now the crate documentation,
  and its examples are compiled as doctests.
- Fixed the README example, which imported the non-existent `or_die::OrDieWith`.
- `die!` no longer depends on what is in scope at the call site.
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
