//! Crate-internal shared utilities.

pub(crate) use rakata_core::cmp_ascii_case_insensitive;

/// Conditional `tracing::debug!` - emits at debug level when the `tracing`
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

/// Conditional `tracing::warn!` - emits at warn level when the `tracing`
/// feature is enabled, compiles to nothing otherwise.
///
/// Used where a resource is skipped rather than served: the caller sees a
/// gap, so the reason should not vanish silently.
///
/// Callers binding a value only to report it here should pair this with
/// `let _ = &value;`, since the macro expands to nothing when the feature is
/// off and the binding would otherwise read as unused.
macro_rules! trace_warn {
    ($($arg:tt)*) => {
        #[cfg(feature = "tracing")]
        {
            tracing::warn!($($arg)*);
        }
    };
}

pub(crate) use trace_warn;
