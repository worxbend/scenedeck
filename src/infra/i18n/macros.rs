//! The `fl!` lookup macro.

/// Look up a Fluent message by its literal id, with optional named
/// arguments.
///
/// The two call shapes are `fl!(LANGUAGE_LOADER, "message-id")` and
/// `fl!(LANGUAGE_LOADER, "message-id", name = value, ...)`. Each value
/// converts into a Fluent value with `.into()`: strings, string slices and
/// numbers all work. The macro never panics: an id no catalog defines
/// renders a marker that names it. `architecture_tests::fluent` checks every
/// call's id and argument names against the catalogs.
#[macro_export]
macro_rules! fl {
    ($loader:expr, $id:literal) => {
        ($loader).get($id)
    };
    ($loader:expr, $id:literal, $($name:ident = $value:expr),+ $(,)?) => {
        ($loader).get_args_concrete($id, {
            let mut args = ::std::collections::HashMap::new();
            $(args.insert(::core::stringify!($name), ($value).into());)+
            args
        })
    };
}
