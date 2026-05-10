//! Per-format rule modules.
//!
//! Each GFF generic format has a paired rule module: `<type>.rs` for
//! Phase 1 intra-resource rules and `<type>_range.rs` for Phase 2
//! range / 2DA / resref-existence rules. The `range` module hosts
//! shared helpers used by every Phase 2 module.

pub mod are;
pub mod are_range;
pub mod dlg;
pub mod dlg_range;
pub mod git;
pub mod git_range;
pub mod ifo;
pub mod ifo_range;
pub(crate) mod range;
pub mod utc;
pub mod utc_range;
pub mod utd;
pub mod utd_range;
pub mod ute;
pub mod ute_range;
pub mod uti;
pub mod uti_range;
pub mod utm;
pub mod utm_range;
pub mod utp;
pub mod utp_range;
pub mod uts;
pub mod uts_range;
pub mod utt;
pub mod utt_range;
pub mod utw;
