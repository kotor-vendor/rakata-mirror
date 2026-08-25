//! Diagnostic types for lint results.

use std::fmt;

use rakata_formats::gff::GffPath;
use rakata_formats::schema::FieldRoute;

/// The address a rule wrote as a literal.
///
/// Every argument in this crate is a string constant in its own source, so
/// parsing one cannot fail at run time. What makes that a checked claim rather
/// than an assertion is `every_anchor_a_rule_writes_names_a_real_field`, which
/// parses all of them and resolves each against its view's schema.
pub(crate) fn path(literal: &str) -> GffPath {
    literal
        .parse()
        .expect("every anchor in this crate is a literal, and a test resolves them all")
}

/// The address a rule wrote as a literal route, with its indices supplied.
///
/// What turns "every class" into "the fourth one": the literal is the route
/// `ClassList[].Class` and the rule holds the index that fired. Same guarantee
/// as [`path`] and the same test covers it, indices included, since a route's
/// hole count is fixed by the literal beside them.
pub(crate) fn at(literal: &str, indices: &[usize]) -> GffPath {
    literal
        .parse::<FieldRoute>()
        .expect("every anchor in this crate is a literal, and a test resolves them all")
        .at(indices)
        .expect("the literal beside these indices declares exactly as many holes")
}

/// A single lint finding from validating a GFF resource.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintDiagnostic {
    /// Machine-readable rule identifier (e.g., `"UTW-001"`, `"SCHEMA-001"`).
    pub rule_id: &'static str,
    /// Where in the resource the finding is, one address per place.
    ///
    /// Addresses in the file rather than in the format: a finding about the
    /// fourth class carries `ClassList[3].Class`, because a consumer wants to
    /// navigate to the one that fired rather than to every class a creature
    /// could have. [`FieldRoute::at`](rakata_formats::schema::FieldRoute::at)
    /// is how a rule with an index in hand builds one.
    ///
    /// Empty for a finding about the resource rather than about a place in it.
    pub fields: Vec<GffPath>,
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
            let field_str = self
                .fields
                .iter()
                .map(GffPath::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            write!(
                f,
                "[{}] {:?} in [{}]: {}",
                self.rule_id, self.severity, field_str, self.message
            )
        }
    }
}
