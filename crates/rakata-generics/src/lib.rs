//! Typed views over the game's blueprint and template resources.
//!
//! KotOR stores most of its non-asset content in [GFF](rakata_formats::Gff),
//! a generic labelled-tree container. The files in this crate are the formats
//! built on it: creatures, doors, items, placeables, triggers, waypoints,
//! sounds, merchants, areas, dialogue, factions and module info. A typed view
//! reads one of those trees and presents its contents as named Rust fields, so
//! a caller works with `creature.hp` rather than looking up the label
//! `HitPoints` and unwrapping a `GffValue`.
//!
//! ## A typed view is a projection, not a copy
//!
//! **A typed view models a field only where the engine reads it at that path.**
//! Fields the engine never looks at are deliberately absent, even when vanilla
//! files carry them. The consequence is the thing to know before choosing
//! between this crate and the raw container:
//!
//! **`from_gff` followed by `to_gff` does not round-trip byte for byte.**
//! Anything the view does not model is dropped, because the view has nowhere to
//! keep it. That is intended rather than a limitation to work around: the point
//! of a typed view is to say what the engine reads, and silently carrying
//! unmodelled data would make it a worse answer to that question.
//!
//! So pick by what the job needs. **Reading or editing engine-meaningful
//! fields**, which is validation, inspection and most editing, is what these
//! types are for. **Preserving a file exactly**, which is byte-faithful
//! round-tripping and diffing against an original, means holding the
//! [`Gff`](rakata_formats::Gff) tree and editing that.
//!
//! ## `author_`, not `write_`
//!
//! Every other format in the tree pairs `read_x_from_bytes` with
//! `write_x_to_vec`, and that pair reads as a promise: what came out goes back
//! in. These functions cannot keep it, for the reason above. So they are
//! spelled `author_` and the shape is otherwise unchanged, `<W: Write>` sibling
//! included.
//!
//! ## Clone discipline in `to_gff()` methods
//!
//! Serialization methods take `&self` and must hand owned data to
//! `GffValue` variants (which store owned `String`, `GffLocalizedString`,
//! `Vec<_>`, etc.). Cloning is necessary because `&self` cannot move
//! fields out. This is a uniform pattern across all typed generics and
//! is not flagged per-clone.

#![forbid(unsafe_code)]
#![warn(clippy::as_conversions)]
#![deny(missing_docs)]

/// Typed ARE (`.are`) area environment and conversion helpers.
pub mod are;
/// Typed DLG (`.dlg`) dialogue tree and conversion helpers.
pub mod dlg;
/// Typed FAC (`.fac`) faction table and conversion helpers.
pub mod fac;
mod from_gff;
/// Typed GIT (`.git`) area instance layout and conversion helpers.
pub mod git;
/// Typed IFO (`.ifo`) module info and conversion helpers.
pub mod ifo;
/// Which of this crate's views models a given container.
pub mod schema;
/// Shared typed components reused across generic wrappers.
pub mod shared;
/// Typed UTC (`.utc`) creature blueprint and conversion helpers.
pub mod utc;
/// Typed UTD (`.utd`) door blueprint and conversion helpers.
pub mod utd;
/// Typed UTE (`.ute`) encounter blueprint and conversion helpers.
pub mod ute;
/// Typed UTI (`.uti`) item blueprint and conversion helpers.
pub mod uti;
/// Typed UTM (`.utm`) merchant blueprint and conversion helpers.
pub mod utm;
/// Typed UTP (`.utp`) placeable blueprint and conversion helpers.
pub mod utp;
/// Typed UTS (`.uts`) sound emitter blueprint and conversion helpers.
pub mod uts;
/// Typed UTT (`.utt`) trigger blueprint and conversion helpers.
pub mod utt;
/// Typed UTW (`.utw`) waypoint blueprint and conversion helpers.
pub mod utw;

/// Authors the ARE file the typed view describes, into a writer.
pub use are::author_are;
/// Authors the ARE file the typed view describes, as bytes.
pub use are::author_are_to_vec;
/// Reads typed ARE data from a reader.
pub use are::read_are;
/// Reads typed ARE data from bytes.
pub use are::read_are_from_bytes;
/// Typed ARE model.
pub use are::Are;
/// Errors produced while reading/writing typed ARE data.
pub use are::AreError;
pub use are::AreMap;
/// Typed mini-game model for ARE resources.
pub use are::AreMiniGame;
/// Ballistics of one mini-game gun bank.
pub use are::AreMiniGameBullet;
/// Typed mini-game enemy model for ARE resources.
pub use are::AreMiniGameEnemy;
/// One weapon hardpoint on a mini-game vehicle.
pub use are::AreMiniGameGunBank;
/// Typed mini-game model entry for ARE resources.
pub use are::AreMiniGameModel;
/// Typed mini-game mouse settings for ARE resources.
pub use are::AreMiniGameMouse;
/// Base script slots shared by every mini-game object.
pub use are::AreMiniGameObjectScripts;
/// Typed mini-game obstacle model for ARE resources.
pub use are::AreMiniGameObstacle;
/// Typed mini-game player model for ARE resources.
pub use are::AreMiniGamePlayer;
/// Engine and destruction sounds on a mini-game vehicle.
pub use are::AreMiniGameSounds;
/// AI aiming parameters on an enemy gun bank.
pub use are::AreMiniGameTargeting;
/// Fields shared by the mini-game player and every enemy.
pub use are::AreMiniGameVehicle;
/// Script slots a mini-game vehicle adds over the base set.
pub use are::AreMiniGameVehicleScripts;
/// Typed nested room model for ARE resources.
pub use are::AreRoom;
/// The `BankID` value meaning the engine skips a gun bank.
pub use are::BANK_ID_NONE;
/// Authors the DLG file the typed view describes, into a writer.
pub use dlg::author_dlg;
/// Authors the DLG file the typed view describes, as bytes.
pub use dlg::author_dlg_to_vec;
/// Reads typed DLG data from a reader.
pub use dlg::read_dlg;
/// Reads typed DLG data from bytes.
pub use dlg::read_dlg_from_bytes;
/// Typed DLG model.
pub use dlg::Dlg;
/// Typed DLG animation entry model.
pub use dlg::DlgAnimation;
/// Errors produced while reading/writing typed DLG data.
pub use dlg::DlgError;
/// Typed DLG link model.
pub use dlg::DlgLink;
/// Typed DLG dialogue node model.
pub use dlg::DlgNode;
/// Typed DLG cutscene stunt model.
pub use dlg::DlgStunt;
/// Authors the FAC file the typed view describes, into a writer.
pub use fac::author_fac;
/// Authors the FAC file the typed view describes, as bytes.
pub use fac::author_fac_to_vec;
/// Reads typed FAC data from a reader.
pub use fac::read_fac;
/// Reads typed FAC data from bytes.
pub use fac::read_fac_from_bytes;
/// Typed FAC faction-table model.
pub use fac::Fac;
/// Errors produced while reading/writing typed FAC data.
pub use fac::FacError;
/// One faction from a FAC `FactionList`.
pub use fac::FacFaction;
/// Reaction band a faction standing falls into.
pub use fac::FacReaction;
/// One stored standing from a FAC `RepList`.
pub use fac::FacReputation;
/// Authors the GIT file the typed view describes, into a writer.
pub use git::author_git;
/// Authors the GIT file the typed view describes, as bytes.
pub use git::author_git_to_vec;
/// Shared lock state for doors and placeables.
pub use git::blocks::LockState;
/// Shared position and facing block for door and placeable placements.
pub use git::blocks::Placement;
/// Shared saving throws for doors and placeables.
pub use git::blocks::SavingThrows;
/// How a saved object names its portrait.
pub use git::blocks::{DoorPortraitLabels, SavedPortrait, SavedPortraitLabels};
/// One class entry from a saved creature's ClassList.
pub use git::creature::SavedClass;
/// A creature as stored inside a save game's module GIT.
pub use git::creature::SavedCreature;
/// A door as stored inside a save game's module GIT.
pub use git::door::SavedDoor;
/// One item as stored in a save.
pub use git::item::SavedItem;
/// A placeable as stored inside a save game's module GIT.
pub use git::placeable::SavedPlaceable;
/// Reads typed GIT data from a reader.
pub use git::read_git;
/// Reads typed GIT data from bytes.
pub use git::read_git_from_bytes;
/// A sound emitter as stored inside a save game's module GIT.
pub use git::sound::SavedSound;
/// A merchant store as stored inside a save game's module GIT.
pub use git::store::SavedStore;
/// A trigger as stored inside a save game's module GIT.
pub use git::trigger::SavedTrigger;
/// Typed GIT model.
pub use git::Git;
/// Typed GIT area-of-effect instance model.
pub use git::GitAreaEffect;
/// The dimensions an area-of-effect object covers.
pub use git::GitAreaEffectShape;
/// Typed GIT area properties model.
pub use git::GitAreaProperties;
/// Typed GIT camera model.
pub use git::GitCamera;
/// Typed GIT creature instance model.
pub use git::GitCreature;
/// The two forms a GIT `Creature List` can take.
pub use git::GitCreatures;
/// Typed GIT door instance model.
pub use git::GitDoor;
/// Typed GIT encounter instance model.
pub use git::GitEncounter;
/// Typed GIT encounter geometry point model.
pub use git::GitEncounterPoint;
/// Errors produced while reading/writing typed GIT data.
pub use git::GitError;
/// Typed GIT item instance model.
pub use git::GitItem;
/// A waypoint map note.
pub use git::GitMapNote;
/// The two forms any GIT object list can take.
pub use git::GitObjects;
/// Typed GIT placeable instance model.
pub use git::GitPlaceable;
/// Typed GIT sound instance model.
pub use git::GitSound;
/// Typed GIT spawn point model.
pub use git::GitSpawnPoint;
/// Typed GIT store instance model.
pub use git::GitStore;
/// Typed GIT trigger instance model.
pub use git::GitTrigger;
/// Typed GIT waypoint instance model.
pub use git::GitWaypoint;
/// Authors the IFO file the typed view describes, into a writer.
pub use ifo::author_ifo;
/// Authors the IFO file the typed view describes, as bytes.
pub use ifo::author_ifo_to_vec;
/// Reads typed IFO data from a reader.
pub use ifo::read_ifo;
/// Reads typed IFO data from bytes.
pub use ifo::read_ifo_from_bytes;
/// Typed IFO model.
pub use ifo::Ifo;
/// Typed IFO area list entry model.
pub use ifo::IfoArea;
/// Typed IFO cutscene list entry model.
pub use ifo::IfoCutScene;
/// Errors produced while reading/writing typed IFO data.
pub use ifo::IfoError;
/// Typed IFO expansion list entry model.
pub use ifo::IfoExpansion;
/// Typed IFO player list entry model.
pub use ifo::IfoPlayer;
/// Typed IFO token entry model.
pub use ifo::IfoToken;
/// The schema of the view modelling a container, found by its magic.
pub use schema::schema_for;
/// A runtime object handle, defaulting to the engine's invalid placeholder.
pub use shared::ObjectId;
/// Authors the UTC file the typed view describes, into a writer.
pub use utc::author_utc;
/// Authors the UTC file the typed view describes, as bytes.
pub use utc::author_utc_to_vec;
/// Reads typed UTC data from a reader.
pub use utc::read_utc;
/// Reads typed UTC data from bytes.
pub use utc::read_utc_from_bytes;
/// Typed UTC model.
pub use utc::Utc;
/// Typed UTC class entry model.
pub use utc::UtcClass;
/// Errors produced while reading/writing typed UTC data.
pub use utc::UtcError;
/// Typed UTC skill set model.
pub use utc::UtcSkills;
/// Authors the UTD file the typed view describes, into a writer.
pub use utd::author_utd;
/// Authors the UTD file the typed view describes, as bytes.
pub use utd::author_utd_to_vec;
/// Reads typed UTD data from a reader.
pub use utd::read_utd;
/// Reads typed UTD data from bytes.
pub use utd::read_utd_from_bytes;
/// Typed UTD model.
pub use utd::Utd;
/// Errors produced while reading/writing typed UTD data.
pub use utd::UtdError;
/// Authors the UTE file the typed view describes, into a writer.
pub use ute::author_ute;
/// Authors the UTE file the typed view describes, as bytes.
pub use ute::author_ute_to_vec;
/// Reads typed UTE data from a reader.
pub use ute::read_ute;
/// Reads typed UTE data from bytes.
pub use ute::read_ute_from_bytes;
/// Typed UTE model.
pub use ute::Ute;
/// Typed UTE area list entry model.
pub use ute::UteAreaEntry;
/// Typed UTE creature entry model.
pub use ute::UteCreature;
/// Errors produced while reading/writing typed UTE data.
pub use ute::UteError;
/// Typed UTE geometry vertex model.
pub use ute::UteGeometryVertex;
/// Typed UTE spawn entry model.
pub use ute::UteSpawnEntry;
/// Typed UTE spawn point model.
pub use ute::UteSpawnPoint;
/// Authors the UTI file the typed view describes, into a writer.
pub use uti::author_uti;
/// Authors the UTI file the typed view describes, as bytes.
pub use uti::author_uti_to_vec;
/// Reads typed UTI data from a reader.
pub use uti::read_uti;
/// Reads typed UTI data from bytes.
pub use uti::read_uti_from_bytes;
/// Typed UTI model.
pub use uti::Uti;
/// Errors produced while reading/writing typed UTI data.
pub use uti::UtiError;
/// Typed UTI property entry model.
pub use uti::UtiProperty;
/// Authors the UTM file the typed view describes, into a writer.
pub use utm::author_utm;
/// Authors the UTM file the typed view describes, as bytes.
pub use utm::author_utm_to_vec;
/// Reads typed UTM data from a reader.
pub use utm::read_utm;
/// Reads typed UTM data from bytes.
pub use utm::read_utm_from_bytes;
/// Typed UTM model.
pub use utm::Utm;
/// Errors produced while reading/writing typed UTM data.
pub use utm::UtmError;
/// Typed UTM inventory entry model.
pub use utm::UtmInventoryItem;
/// Authors the UTP file the typed view describes, into a writer.
pub use utp::author_utp;
/// Authors the UTP file the typed view describes, as bytes.
pub use utp::author_utp_to_vec;
/// Reads typed UTP data from a reader.
pub use utp::read_utp;
/// Reads typed UTP data from bytes.
pub use utp::read_utp_from_bytes;
/// Typed UTP model.
pub use utp::Utp;
/// Errors produced while reading/writing typed UTP data.
pub use utp::UtpError;
/// Typed UTP inventory entry model.
pub use utp::UtpInventoryItem;
/// Authors the UTS file the typed view describes, into a writer.
pub use uts::author_uts;
/// Authors the UTS file the typed view describes, as bytes.
pub use uts::author_uts_to_vec;
/// Reads typed UTS data from a reader.
pub use uts::read_uts;
/// Reads typed UTS data from bytes.
pub use uts::read_uts_from_bytes;
/// Typed UTS model.
pub use uts::Uts;
/// Errors produced while reading/writing typed UTS data.
pub use uts::UtsError;
/// Typed UTS sound entry model.
pub use uts::UtsSound;
/// Authors the UTT file the typed view describes, into a writer.
pub use utt::author_utt;
/// Authors the UTT file the typed view describes, as bytes.
pub use utt::author_utt_to_vec;
/// Reads typed UTT data from a reader.
pub use utt::read_utt;
/// Reads typed UTT data from bytes.
pub use utt::read_utt_from_bytes;
/// Typed UTT model.
pub use utt::Utt;
/// Errors produced while reading/writing typed UTT data.
pub use utt::UttError;
/// Authors the UTW file the typed view describes, into a writer.
pub use utw::author_utw;
/// Authors the UTW file the typed view describes, as bytes.
pub use utw::author_utw_to_vec;
/// Reads typed UTW data from a reader.
pub use utw::read_utw;
/// Reads typed UTW data from bytes.
pub use utw::read_utw_from_bytes;
/// Typed UTW model.
pub use utw::Utw;
/// Errors produced while reading/writing typed UTW data.
pub use utw::UtwError;
