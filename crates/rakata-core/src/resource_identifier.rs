use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};
use std::path::Path;

use crate::ResRef;

use crate::resource_type::ResourceType;

#[cfg(feature = "tracing")]
macro_rules! trace_debug {
    ($($arg:tt)*) => {
        tracing::debug!($($arg)*);
    };
}

#[cfg(not(feature = "tracing"))]
macro_rules! trace_debug {
    ($($arg:tt)*) => {};
}

/// Case-insensitive `(resname, restype)` identifier.
///
/// Equality and hashing are normalized to lowercase filename form so that
/// identifiers compare the way KotOR resource lookups typically behave.
#[derive(Debug, Clone)]
pub struct ResourceIdentifier {
    resname: String,
    restype: ResourceType,
    canonical_lower: String,
}

impl ResourceIdentifier {
    /// Creates a new identifier from parts.
    pub fn new(resname: impl Into<String>, restype: ResourceType) -> Self {
        let resname = resname.into();
        let canonical_lower = Self::build_canonical_lower(&resname, restype);
        Self {
            resname,
            restype,
            canonical_lower,
        }
    }

    /// Parses an identifier from a path-like input.
    ///
    /// Parsing uses the final path component and maps its extension to
    /// [`ResourceType`]. Unknown extensions map to [`ResourceType::Invalid`].
    #[cfg_attr(feature = "tracing", tracing::instrument(level = "debug", skip(path)))]
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let path = path.as_ref();
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();

        if filename.is_empty() {
            trace_debug!("resource identifier path had empty filename");
            return Self::new("", ResourceType::Invalid);
        }

        if filename.ends_with('.') {
            trace_debug!(
                filename,
                "resource identifier filename ended with trailing dot"
            );
            return Self::new(filename, ResourceType::Invalid);
        }

        if let Some((stem, ext)) = filename.rsplit_once('.') {
            if stem.is_empty() {
                // Keep full filename when it is only an extension-like token.
                trace_debug!(
                    filename,
                    "resource identifier filename had empty stem before extension"
                );
                return Self::new(filename, ResourceType::Invalid);
            }
            let restype = ResourceType::from_extension(ext);
            trace_debug!(filename, stem, ext, restype = ?restype, "resource identifier parsed");
            return Self::new(stem, restype);
        }

        trace_debug!(
            filename,
            "resource identifier filename had no extension; defaulting to invalid type"
        );
        Self::new(filename, ResourceType::Invalid)
    }

    /// Returns the resource name without extension.
    pub fn resname(&self) -> &str {
        &self.resname
    }

    /// Returns the parsed resource type.
    pub fn restype(&self) -> ResourceType {
        self.restype
    }

    /// Returns `(resname, restype)` as borrowed values.
    pub fn unpack(&self) -> (&str, ResourceType) {
        (&self.resname, self.restype)
    }

    /// Converts the resource name into a validated [`ResRef`].
    ///
    /// # Errors
    ///
    /// Whatever [`ResRef::new`] reports: a name longer than sixteen bytes once
    /// encoded, or one carrying a character Windows-1252 cannot hold. An
    /// identifier can be built from a name that is not a legal resref, so this
    /// is where that shows up.
    pub fn resref(&self) -> Result<ResRef, crate::ResRefError> {
        ResRef::new(&self.resname)
    }

    fn build_canonical_lower(resname: &str, restype: ResourceType) -> String {
        if restype == ResourceType::Invalid {
            resname.to_ascii_lowercase()
        } else {
            format!("{}.{}", resname.to_ascii_lowercase(), restype.extension())
        }
    }
}

impl PartialEq for ResourceIdentifier {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_lower == other.canonical_lower
    }
}

impl Eq for ResourceIdentifier {}

impl Hash for ResourceIdentifier {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.canonical_lower.hash(state);
    }
}

impl Display for ResourceIdentifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.canonical_lower)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_resource_path() {
        let ident = ResourceIdentifier::from_path("foo/bar/P_Bastila.utc");
        assert_eq!(ident.resname(), "P_Bastila");
        assert_eq!(ident.restype(), ResourceType::Utc);
    }

    #[test]
    fn equality_is_case_insensitive() {
        let a = ResourceIdentifier::new("p_bastila", ResourceType::Utc);
        let b = ResourceIdentifier::new("P_BASTILA", ResourceType::Utc);
        assert_eq!(a, b);
    }

    #[test]
    fn display_is_cached_and_canonical() {
        let ident = ResourceIdentifier::new("P_Bastila", ResourceType::Utc);
        assert_eq!(ident.to_string(), "p_bastila.utc");
    }
}
