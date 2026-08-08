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

mod gff_helpers;

/// Typed ARE (`.are`) model and conversion helpers.
pub mod are;
/// Schema paths the typed views do not carry.
pub mod coverage;
/// Table-backed decoded views over typed generic models.
pub mod decoded;
/// Typed DLG (`.dlg`) model and conversion helpers.
pub mod dlg;
/// Typed FAC (`.fac`) faction table and conversion helpers.
pub mod fac;
/// Typed GIT (`.git`) model and conversion helpers.
pub mod git;
/// Typed IFO (`.ifo`) model and conversion helpers.
pub mod ifo;
/// Saved creature snapshots from a save game's module GIT.
/// Doors as stored inside a save game.
/// Items as stored inside a save game.
/// Placeables as stored inside a save game.
/// Sound emitters as stored inside a save game.
/// Merchant stores as stored inside a save game.
/// Triggers as stored inside a save game.
/// Shared typed components reused across generic wrappers.
pub mod shared;
/// Typed UTC (`.utc`) model and conversion helpers.
pub mod utc;
/// Typed UTD (`.utd`) model and conversion helpers.
pub mod utd;
/// Typed UTE (`.ute`) model and conversion helpers.
pub mod ute;
/// Typed UTI (`.uti`) model and conversion helpers.
pub mod uti;
/// Typed UTM (`.utm`) model and conversion helpers.
pub mod utm;
/// Typed UTP (`.utp`) model and conversion helpers.
pub mod utp;
/// Typed UTS (`.uts`) model and conversion helpers.
pub mod uts;
/// Typed UTT (`.utt`) model and conversion helpers.
pub mod utt;
/// Typed UTW (`.utw`) model and conversion helpers.
pub mod utw;

/// Reads typed ARE data from a reader.
pub use are::read_are;
/// Reads typed ARE data from bytes.
pub use are::read_are_from_bytes;
/// Writes typed ARE data to a writer.
pub use are::write_are;
/// Writes typed ARE data to bytes.
pub use are::write_are_to_vec;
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
/// Categorical filter for [`UtcResolved::has_class`].
pub use decoded::ClassKindFilter;
/// One decoded UTC class entry surfaced via [`UtcResolved::classes`].
pub use decoded::DecodedClass;
/// One decoded UTC feat entry surfaced via [`UtcResolved::feats`].
pub use decoded::DecodedFeat;
/// One decoded item-property entry surfaced via [`UtiProjection`] /
/// [`UtiResolved`].
pub use decoded::DecodedProperty;
/// One decoded UTC special-ability entry surfaced via
/// [`UtcResolved::special_abilities`].
pub use decoded::DecodedSpecialAbility;
/// Family / aggregation filter for [`UtcResolved::has_feat`].
pub use decoded::FeatKindFilter;
/// Categorical filter for [`UtiResolved::has_property_kind`].
pub use decoded::PropertyKindFilter;
/// File-native projection of a [`Utc`] (wraps the source UTC ready to
/// feed one or more per-scope resolutions).
pub use decoded::UtcProjection;
/// Per-scope resolved view of a [`Utc`] built from a [`UtcProjection`] and
/// a 2DA cache; queries read from cached resolutions and take `&self`.
pub use decoded::UtcResolved;
/// File-native projection of a [`Uti`] (typed-variant dispatch only,
/// no per-scope resolution).
pub use decoded::UtiProjection;
/// Per-scope resolved view of a [`Uti`] built from a [`UtiProjection`] and
/// a 2DA cache; queries read from cached resolutions and take `&self`.
pub use decoded::UtiResolved;
/// Reads typed DLG data from a reader.
pub use dlg::read_dlg;
/// Reads typed DLG data from bytes.
pub use dlg::read_dlg_from_bytes;
/// Writes typed DLG data to a writer.
pub use dlg::write_dlg;
/// Writes typed DLG data to bytes.
pub use dlg::write_dlg_to_vec;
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
/// Reads typed FAC data from a reader.
pub use fac::read_fac;
/// Reads typed FAC data from bytes.
pub use fac::read_fac_from_bytes;
/// Writes typed FAC data to a writer.
pub use fac::write_fac;
/// Writes typed FAC data to bytes.
pub use fac::write_fac_to_vec;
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
/// Writes typed GIT data to a writer.
pub use git::write_git;
/// Writes typed GIT data to bytes.
pub use git::write_git_to_vec;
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
/// Reads typed IFO data from a reader.
pub use ifo::read_ifo;
/// Reads typed IFO data from bytes.
pub use ifo::read_ifo_from_bytes;
/// Writes typed IFO data to a writer.
pub use ifo::write_ifo;
/// Writes typed IFO data to bytes.
pub use ifo::write_ifo_to_vec;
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
/// Shared script hook bundle for door/placeable trap-related scripts.
pub use shared::CommonTrapScripts;
/// Typed GIT trigger geometry point model.
pub use shared::GitTriggerPoint;
/// Shared inventory grid/repository position.
pub use shared::InventoryGridPosition;
/// Typed nested map model for ARE resources.
/// Shared lock state for doors and placeables.
pub use shared::LockState;
/// A runtime object handle, defaulting to the engine's invalid placeholder.
pub use shared::ObjectId;
/// Shared position and facing block for door and placeable placements.
pub use shared::Placement;
/// How a saved object names its portrait.
pub use shared::SavedPortrait;
/// Shared saving throws for doors and placeables.
pub use shared::SavingThrows;
/// Shared trap settings block used by multiple generic wrappers.
pub use shared::TrapSettings;
/// Reads typed UTC data from a reader.
pub use utc::read_utc;
/// Reads typed UTC data from bytes.
pub use utc::read_utc_from_bytes;
/// Writes typed UTC data to a writer.
pub use utc::write_utc;
/// Writes typed UTC data to bytes.
pub use utc::write_utc_to_vec;
/// Typed UTC model.
pub use utc::Utc;
/// Typed UTC class entry model.
pub use utc::UtcClass;
/// Errors produced while reading/writing typed UTC data.
pub use utc::UtcError;
/// Typed UTC skill set model.
pub use utc::UtcSkills;
/// Reads typed UTD data from a reader.
pub use utd::read_utd;
/// Reads typed UTD data from bytes.
pub use utd::read_utd_from_bytes;
/// Writes typed UTD data to a writer.
pub use utd::write_utd;
/// Writes typed UTD data to bytes.
pub use utd::write_utd_to_vec;
/// Typed UTD model.
pub use utd::Utd;
/// Errors produced while reading/writing typed UTD data.
pub use utd::UtdError;
/// Reads typed UTE data from a reader.
pub use ute::read_ute;
/// Reads typed UTE data from bytes.
pub use ute::read_ute_from_bytes;
/// Writes typed UTE data to a writer.
pub use ute::write_ute;
/// Writes typed UTE data to bytes.
pub use ute::write_ute_to_vec;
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
/// Reads typed UTI data from a reader.
pub use uti::read_uti;
/// Reads typed UTI data from bytes.
pub use uti::read_uti_from_bytes;
/// Writes typed UTI data to a writer.
pub use uti::write_uti;
/// Writes typed UTI data to bytes.
pub use uti::write_uti_to_vec;
/// Typed UTI model.
pub use uti::Uti;
/// Errors produced while reading/writing typed UTI data.
pub use uti::UtiError;
/// Typed UTI property entry model.
pub use uti::UtiProperty;
/// Reads typed UTM data from a reader.
pub use utm::read_utm;
/// Reads typed UTM data from bytes.
pub use utm::read_utm_from_bytes;
/// Writes typed UTM data to a writer.
pub use utm::write_utm;
/// Writes typed UTM data to bytes.
pub use utm::write_utm_to_vec;
/// Typed UTM model.
pub use utm::Utm;
/// Errors produced while reading/writing typed UTM data.
pub use utm::UtmError;
/// Typed UTM inventory entry model.
pub use utm::UtmInventoryItem;
/// Reads typed UTP data from a reader.
pub use utp::read_utp;
/// Reads typed UTP data from bytes.
pub use utp::read_utp_from_bytes;
/// Writes typed UTP data to a writer.
pub use utp::write_utp;
/// Writes typed UTP data to bytes.
pub use utp::write_utp_to_vec;
/// Typed UTP model.
pub use utp::Utp;
/// Errors produced while reading/writing typed UTP data.
pub use utp::UtpError;
/// Typed UTP inventory entry model.
pub use utp::UtpInventoryItem;
/// Reads typed UTS data from a reader.
pub use uts::read_uts;
/// Reads typed UTS data from bytes.
pub use uts::read_uts_from_bytes;
/// Writes typed UTS data to a writer.
pub use uts::write_uts;
/// Writes typed UTS data to bytes.
pub use uts::write_uts_to_vec;
/// Typed UTS model.
pub use uts::Uts;
/// Errors produced while reading/writing typed UTS data.
pub use uts::UtsError;
/// Typed UTS sound entry model.
pub use uts::UtsSound;
/// Reads typed UTT data from a reader.
pub use utt::read_utt;
/// Reads typed UTT data from bytes.
pub use utt::read_utt_from_bytes;
/// Writes typed UTT data to a writer.
pub use utt::write_utt;
/// Writes typed UTT data to bytes.
pub use utt::write_utt_to_vec;
/// Typed UTT model.
pub use utt::Utt;
/// Errors produced while reading/writing typed UTT data.
pub use utt::UttError;
/// Reads typed UTW data from a reader.
pub use utw::read_utw;
/// Reads typed UTW data from bytes.
pub use utw::read_utw_from_bytes;
/// Writes typed UTW data to a writer.
pub use utw::write_utw;
/// Writes typed UTW data to bytes.
pub use utw::write_utw_to_vec;
/// Typed UTW model.
pub use utw::Utw;
/// Errors produced while reading/writing typed UTW data.
pub use utw::UtwError;
