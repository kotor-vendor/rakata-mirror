//! Module root for decoded views over typed generic models.
//!
//! Each GFF-backed generic that grows a decoded view lives in its own
//! submodule (`uti`, future `utc`, ...). This root file re-exports the
//! public items so external callers stay on `rakata_generics::decoded::*`
//! paths regardless of which submodule a particular item lives in.
//!
//! The two-stage `project()` / `snapshot()` rule documented in the
//! architecture guide applies uniformly: every decoded view splits into
//! a cheap, scope-free projection and a per-scope resolved snapshot.

pub mod utc;
pub mod uti;

pub use utc::{
    ClassKindFilter, DecodedClass, DecodedFeat, DecodedSpecialAbility, FeatKindFilter,
    UtcProjection, UtcSnapshot,
};
pub use uti::{DecodedProperty, PropertyKindFilter, UtiProjection, UtiSnapshot};
