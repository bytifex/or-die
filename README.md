# or-die
The aim of this package is to add methods for `Option` and `Result` in the style of `or_die(..)`. These methods unwrap the value, or die on `Err`s and `None`s: they panic, or call the die handler if one is set (see [DieHandler](#diehandler)).


## Macro
The `die!` macro takes the same arguments as `format!`, and panics or calls the die handler.


## Methods
All methods are in the form of `or_die..(..)`. The following methods can be used:
- Options
  - `Option::or_die()`
  - `Option::or_die_with(f: impl FnOnce() -> ToErrorType)`
  - `Option::or_die_with_msg(msg: &str)`
- Results
  - `Result::or_die()`
  - `Result::or_die_with(f: impl FnOnce(FromErrorType) -> ToErrorType)`
  - `Result::or_die_with_msg(msg: &str)`


## Error chains
Errors usually describe only their own context and link the error they wrap as their `source`, so their `Debug` output shows the chain only as nested fields. Wrap an error in `ErrorReport` to die with the whole chain as text instead, e.g. `could not load model: could not read file: file not found`:
- `result.or_die_with(ErrorReport)`
- `result.map_err(ErrorReport).or_die_with_msg("my error message")`

`ErrorReport` formats the same with `{}` and `{:?}`, and it also takes a reference, e.g. for logging: `log::warn!("{}", ErrorReport(&error))`.


### Example
```rust
use or_die::OrDieWithOnResult;

fn read_file_to_string(file_path: impl AsRef<std::path::Path>) -> String {
    std::fs::read_to_string(file_path.as_ref()).or_die_with(|e| {
        format!(
            "could not read file, path = {:?}, error = {e:?}",
            file_path.as_ref()
        )
    })
}
```


## DieHandler
By default, dying panics with the message; the panic hook reports the location and, if enabled with `RUST_BACKTRACE`, the backtrace.

A handler can be set that is called instead of panicking whenever `die!` or one of the `or_die` methods dies. It receives a `&DieInfo`, which provides:
- `location()`: the location of the `die!` or `or_die` call
- `message()`: the message, as `core::fmt::Arguments`
- `backtrace()`: the backtrace (only with the `std` feature)

The following functions set and reset the handler:
- `set_die_handler(..)`
- `reset_die_handler()`


### Examples

**Using a function**
```rust
use or_die::{DieInfo, die};

fn die_handler(info: &DieInfo) -> ! {
    eprintln!(
        "location: {}, backtrace: {}, {}",
        info.location(),
        info.backtrace(),
        info.message()
    );

    std::process::exit(0);
}

fn main() {
    or_die::set_die_handler(die_handler);

    die!("my error message");
}
```

**Using a closure**
```rust
use or_die::die;

fn main() {
    or_die::set_die_handler(|info| {
        eprintln!(
            "location: {}, backtrace: {}, {}",
            info.location(),
            info.backtrace(),
            info.message()
        );

        std::process::exit(0);
    });

    die!("my error message");
}
```


## `no_std`
The crate uses `std` through the default `std` feature. Disable default features to build it without linking `std`:

```toml
or-die = { version = "2", default-features = false }
```

Without `std`, everything is available except `DieInfo::backtrace()`.


## Upgrading from 1.x
See the [changelog](https://github.com/bytifex/or-die/blob/main/CHANGELOG.md#200).
