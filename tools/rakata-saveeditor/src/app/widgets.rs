//! The shared vocabulary, under the name every panel here already uses.
//!
//! These moved to `rakata-ui` when a second tool started keeping its own copy
//! of them. Re-exported rather than each panel importing the crate, so the call
//! sites stay as they were and there is one place naming where they come from.

pub(super) use rakata_ui::widgets::{
    dirty_marker, find_bar, problem, revert_button, LANDED, NOTE, WRONG,
};
