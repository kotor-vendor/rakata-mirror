use std::fmt::{Display, Formatter};
use std::hash::{Hash, Hasher};
use std::path::Path;

use kotor_core::ResRef;

use crate::resource_type::ResourceType;

/// Case-insensitive `(resname, restype)` identifier.
///
/// Equality and hashing are normalized to lowercase filename form so that
/// identifiers compare the way KotOR resource lookups typically behave.
#[derive(Debug, Clone)]
pub struct ResourceIdentifier {
    /// Resource name without extension.
    pub resname: String,
    /// Resource type derived from extension or explicitly provided.
    pub restype: ResourceType,
}

impl ResourceIdentifier {
    /// Creates a new identifier from parts.
    pub fn new(resname: impl Into<String>, restype: ResourceType) -> Self {
        Self {
            resname: resname.into(),
            restype,
        }
    }

    /// Parses an identifier from a path-like input.
    ///
    /// Parsing uses the final path component and maps its extension to
    /// [`ResourceType`]. Unknown extensions map to [`ResourceType::Invalid`].
    pub fn from_path(path: impl AsRef<Path>) -> Self {
        let filename = path
            .as_ref()
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();

        if filename.is_empty() {
            return Self::new("", ResourceType::Invalid);
        }

        if filename.ends_with('.') {
            return Self::new(filename, ResourceType::Invalid);
        }

        if let Some((stem, ext)) = filename.rsplit_once('.') {
            if stem.is_empty() {
                // Keep full filename when it is only an extension-like token.
                return Self::new(filename, ResourceType::Invalid);
            }
            return Self::new(stem, ResourceType::from_extension(ext));
        }

        Self::new(filename, ResourceType::Invalid)
    }

    /// Returns `(resname, restype)` as borrowed values.
    pub fn unpack(&self) -> (&str, ResourceType) {
        (&self.resname, self.restype)
    }

    /// Converts the resource name into a validated [`ResRef`].
    pub fn resref(&self) -> Result<ResRef, kotor_core::ResRefError> {
        ResRef::new(&self.resname)
    }

    /// Returns canonical lowercase identifier text used for equality/hashing.
    fn canonical_lower(&self) -> String {
        if self.restype == ResourceType::Invalid {
            self.resname.to_ascii_lowercase()
        } else {
            format!(
                "{}.{}",
                self.resname.to_ascii_lowercase(),
                self.restype.extension()
            )
        }
    }
}

impl PartialEq for ResourceIdentifier {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_lower() == other.canonical_lower()
    }
}

impl Eq for ResourceIdentifier {}

impl Hash for ResourceIdentifier {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.canonical_lower().hash(state);
    }
}

impl Display for ResourceIdentifier {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if self.restype == ResourceType::Invalid {
            return f.write_str(&self.resname.to_ascii_lowercase());
        }
        write!(
            f,
            "{}.{}",
            self.resname.to_ascii_lowercase(),
            self.restype.extension()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_resource_path() {
        let ident = ResourceIdentifier::from_path("foo/bar/P_Bastila.utc");
        assert_eq!(ident.resname, "P_Bastila");
        assert_eq!(ident.restype, ResourceType::Utc);
    }

    #[test]
    fn equality_is_case_insensitive() {
        let a = ResourceIdentifier::new("p_bastila", ResourceType::Utc);
        let b = ResourceIdentifier::new("P_BASTILA", ResourceType::Utc);
        assert_eq!(a, b);
    }
}
