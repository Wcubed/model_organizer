use std::num::ParseFloatError;

use godot::{classes::Os, global::Error, prelude::*};

use crate::paths::AbsolutePath;

mod library;
mod model;
mod paths;
mod stl;
mod threemf;
mod ui;

struct RustNativeExtension;

#[gdextension]
unsafe impl ExtensionLibrary for RustNativeExtension {}

trait ToCorruptError<T> {
    fn corrupt_err(self) -> Result<T, Error>;
}

impl<T> ToCorruptError<T> for Result<T, ()> {
    fn corrupt_err(self) -> Result<T, Error> {
        self.map_err(|()| Error::ERR_FILE_CORRUPT)
    }
}

impl<T> ToCorruptError<T> for Result<T, ParseFloatError> {
    fn corrupt_err(self) -> Result<T, Error> {
        self.map_err(|_| Error::ERR_FILE_CORRUPT)
    }
}

/// Convenience macro for connecting signals to a function on another object.
/// For example `self`.
/// These are called immediately, so watch out for re-borrowing an object twice.
#[macro_export]
macro_rules! connect_signals_immediate {
    ($target:expr, [$($source:expr, $signal:ident => $function:expr;)*]) => {{
        $(
            $source.signals()
                .$signal()
                .connect_other($target, $function);
        )*

    }};
}

/// Convenience macro for connecting signals to a function on another object.
/// For example `self`.
/// Signals will be called during idle time. This should prevent re-borrows of the same object.
///
/// ```
/// connect_signals!(self, [
///     Library::singleton(), model_search_complete => Self::on_model_search_complete;
/// ]);
/// ```
#[macro_export]
macro_rules! connect_signals {
    ($target:expr, [$($source:expr, $signal:ident => $function:expr;)*]) => {{
        use godot::classes::object::ConnectFlags;
        $(
            $source.signals()
                .$signal().builder().flags(ConnectFlags::DEFERRED)
                .connect_other_mut($target, $function);
        )*

    }};
}

pub fn open_file_in_default_program(path: &AbsolutePath) {
    Os::singleton().shell_open(path.as_str());
}

/// Transforms a string into a version that feels more logical to search for.
pub fn normalize_string_for_search(input: &str) -> String {
    input
        .to_lowercase()
        .replace("_", " ")
        .replace("-", " ")
        .replace("+", " ")
}
