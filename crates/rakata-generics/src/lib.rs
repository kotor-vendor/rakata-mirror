//! Higher-level typed wrappers around GFF-backed game resources.
//!
//! This crate is scaffolded and will host strongly typed structures such as
//! `ARE`, `UTC`, and related conversion helpers.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod gff_helpers;

/// Current implementation status for this crate.
pub const PORT_STATUS: &str = "are-utc-uti-utp-utd-utm-uts-utt-utw-bootstrap";

/// Typed ARE (`.are`) model and conversion helpers.
pub mod are;
/// DLG (`.dlg`) schema-only stub — full typed model deferred.
pub mod dlg;
/// GIT (`.git`) schema-only stub — full typed model deferred.
pub mod git;
/// IFO (`.ifo`) schema-only stub — full typed model deferred.
pub mod ifo;
/// Shared typed components reused across generic wrappers.
pub mod shared;
/// Typed UTC (`.utc`) model and conversion helpers.
pub mod utc;
/// Typed UTD (`.utd`) model and conversion helpers.
pub mod utd;
/// UTE (`.ute`) schema-only stub — full typed model deferred.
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
/// Typed nested map model for ARE resources.
pub use are::AreMap;
/// Typed nested room model for ARE resources.
pub use are::AreRoom;
/// Stub DLG type — schema only.
pub use dlg::Dlg;
/// Stub GIT type — schema only.
pub use git::Git;
/// Stub IFO type — schema only.
pub use ifo::Ifo;
/// Shared script hook bundle for door/placeable trap-related scripts.
pub use shared::CommonTrapScripts;
/// Shared inventory grid/repository position.
pub use shared::InventoryGridPosition;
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
/// Stub UTE type — schema only.
pub use ute::Ute;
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
