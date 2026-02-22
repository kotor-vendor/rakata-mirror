//! Crate-internal shared utilities.

pub(crate) use rakata_core::cmp_ascii_case_insensitive;

/// Conditional `tracing::debug!` — emits at debug level when the `tracing`
/// feature is enabled, compiles to nothing otherwise.
macro_rules! trace_debug {
    ($($arg:tt)*) => {
        #[cfg(feature = "tracing")]
        {
            tracing::debug!($($arg)*);
        }
    };
}

pub(crate) use trace_debug;
