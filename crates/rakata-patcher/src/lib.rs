#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![warn(clippy::as_conversions)]

//! Installing loose-file mods where the filesystem distinguishes case.
//!
//! # The problem this exists for
//!
//! A mod build is an ordered list, and later mods are meant to overwrite parts
//! of earlier ones. On Windows that happens by itself: the second mod's
//! `Appearance.2da` lands on the first mod's `appearance.2da` because the
//! filesystem does not distinguish them. On a filesystem that does, both files
//! sit in the override, the engine loads whichever the directory walk hands
//! back first, and an install order somebody followed carefully did not happen.
//!
//! So this is a tool for making an intended overwrite occur, not one for
//! preventing an accidental one.
//!
//! # Nothing here writes a file it parsed
//!
//! Placement takes the bytes a read produced and the path they go to. It never
//! receives a parsed value, so it cannot write one, and the rule holds as this
//! crate grows into a patcher that does parse for other reasons.
//!
//! What that buys: a file this workspace has no reader for still installs, a
//! file cannot be corrupted by being round-tripped through a writer, and a mod
//! is never refused because a reader was strict about it.

mod apply;
mod classify;
mod destination;
mod inventory;
mod patcher;
mod payload;
mod plan;
mod record;
mod tiers;
mod undo;

pub use apply::{apply, place, ApplyError};
pub use classify::{classify, selected, Classified, Ignored, Kind};
pub use destination::{Destination, DestinationError, Destinations, Place};
pub use inventory::{Collision, Content, Entry, FileKey, Inventory, InventoryError};
pub use patcher::{patcher_in, Patcher};
pub use payload::{Packed, PayloadError, Progress, Unpacked};
pub use plan::{Concern, Plan, PlanError, Step};
pub use record::{stamp_now, Applied, Checksum, Displaced, Record, RecordError, Standing, Wrote};
pub use tiers::{report, Copy, Resource, Tier};
pub use undo::{undo, undo_plan, Undo, UndoError};
