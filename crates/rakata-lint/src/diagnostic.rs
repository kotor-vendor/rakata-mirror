//! Diagnostic types for lint results.

use std::fmt;

/// A single lint finding from validating a GFF resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintDiagnostic {
    /// Machine-readable rule identifier (e.g., `"UTW-001"`, `"SCHEMA-001"`).
    pub rule_id: &'static str,
    /// GFF field label paths that triggered this diagnostic.
    ///
    /// For nested fields, uses dot notation (e.g., `"ClassList[0].Class"`).
    /// Empty list for resource-level diagnostics.
    pub fields: Vec<String>,
    /// How severe the finding is.
    pub severity: Severity,
    /// Human-readable explanation of the finding.
    pub message: String,
}

/// Severity of a lint diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    /// Engine would crash, corrupt state, or silently produce wrong behavior.
    Error,
    /// Engine silently truncates, clamps, or ignores the value.
    Warning,
    /// Dead data, toolset-only fields, forced defaults - not harmful but
    /// worth knowing about.
    Info,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Severity::Error => write!(f, "error"),
            Severity::Warning => write!(f, "warning"),
            Severity::Info => write!(f, "info"),
        }
    }
}

impl fmt::Display for LintDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.fields.is_empty() {
            write!(
                f,
                "[{}] {:?}: {}",
                self.rule_id, self.severity, self.message
            )
        } else {
            let field_str = self.fields.join(", ");
            write!(
                f,
                "[{}] {:?} in [{}]: {}",
                self.rule_id, self.severity, field_str, self.message
            )
        }
    }
}
