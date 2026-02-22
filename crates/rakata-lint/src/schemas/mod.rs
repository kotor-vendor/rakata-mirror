//! Per-type GFF field schemas derived from Phase 0 engine audits.
//!
//! Each submodule exports a `SCHEMA` constant: a static slice of [`FieldSchema`]
//! entries describing every field the K1 engine reads for that GFF type.

/// ARE (Area) field schema.
pub mod are;
/// DLG (Dialogue) field schema.
pub mod dlg;
/// GIT (Game Instance Template) field schema.
pub mod git;
/// IFO (Module Info) field schema.
pub mod ifo;
/// UTC (Creature) field schema.
pub mod utc;
/// UTD (Door) field schema.
pub mod utd;
/// UTE (Encounter) field schema.
pub mod ute;
/// UTI (Item) field schema.
pub mod uti;
/// UTM (Store / Merchant) field schema.
pub mod utm;
/// UTP (Placeable) field schema.
pub mod utp;
/// UTS (Sound Object) field schema.
pub mod uts;
/// UTT (Trigger) field schema.
pub mod utt;
/// UTW (Waypoint) field schema.
pub mod utw;
