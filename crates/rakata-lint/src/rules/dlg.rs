use crate::diagnostic::{path, LintDiagnostic, Severity};
use rakata_generics::Dlg;

/// Where one link index sits relative to the list it targets.
enum LinkBound {
    /// Addresses a real element.
    InRange,
    /// Exactly one past the last element.
    AtEnd,
    /// Further out than that.
    PastEnd,
}

/// Classifies one link index against the length of the list it points into.
///
/// The split exists because the engine's own check is `count < index`, a
/// strict comparison, so an index equal to the count passes the very test
/// that exists to keep it out. Nothing catches it downstream either: a reply
/// is reached by pointer arithmetic off the base of a block holding exactly
/// `count` elements, with no bounds test of its own.
///
/// **So [`LinkBound::AtEnd`] is a value the engine cannot reject.** Most
/// range rules in this crate restate a bound the loader also enforces, and
/// are a convenience. This one restates a bound the loader gets wrong by one,
/// which is the whole reason it is worth having. Do not fold it back into
/// [`LinkBound::PastEnd`] on the grounds that both are out of range.
///
/// Documented on `docs/src/formats/gff/dlg.md` under the corrupted-link
/// constraints warning.
fn classify_link(index: u32, target_len: usize) -> LinkBound {
    // An index too wide for the platform's usize is past the end of any list
    // that could exist on it.
    let Ok(index) = usize::try_from(index) else {
        return LinkBound::PastEnd;
    };
    match index.cmp(&target_len) {
        std::cmp::Ordering::Less => LinkBound::InRange,
        std::cmp::Ordering::Equal => LinkBound::AtEnd,
        std::cmp::Ordering::Greater => LinkBound::PastEnd,
    }
}

/// Phase 1 lint rules for `.dlg` (dialogue) files.
pub fn lint(dlg: &Dlg) -> Vec<LintDiagnostic> {
    let mut diagnostics = Vec::new();

    // DLG-001: Camera Angle Compliance. CameraID is forced to -1 unless CameraAngle is 6.
    let mut camera_compliance = false;
    for node in dlg.entries.iter().chain(dlg.replies.iter()) {
        if node.camera_id != -1 && node.camera_angle != 6 {
            camera_compliance = true;
            break;
        }
    }
    if camera_compliance {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-001",
            fields: vec![path("EntryList"), path("ReplyList")],
            severity: Severity::Warning,
            message: "CameraID is populated while CameraAngle is not 6; the engine will ignore the CameraID".into(),
        });
    }

    // DLG-002: Conversation Type Mismatch. ComputerType is ignored unless ConversationType is 1.
    if dlg.computer_type != 0 && dlg.conversation_type != 1 {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-002",
            fields: vec![path("ComputerType"), path("ConversationType")],
            severity: Severity::Warning,
            message: "ComputerType is populated but ConversationType is not 1; this is dead data"
                .into(),
        });
    }

    // DLG-003: Ghost Delay Flags. Node delay is 0xFFFFFFFF, sound and vo_resref are blank, and fallback delay is 0.
    let mut ghost_delay = false;
    for node in dlg.entries.iter() {
        if node.delay == u32::MAX
            && node.sound.is_empty()
            && node.vo_resref.is_empty()
            && dlg.delay_entry == 0
        {
            ghost_delay = true;
            break;
        }
    }
    for node in dlg.replies.iter() {
        if node.delay == u32::MAX
            && node.sound.is_empty()
            && node.vo_resref.is_empty()
            && dlg.delay_reply == 0
        {
            ghost_delay = true;
            break;
        }
    }
    if ghost_delay {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-003",
            fields: vec![path("EntryList"), path("ReplyList")],
            severity: Severity::Warning,
            message: "Entry delay is maxed (0xFFFFFFFF) but sound execution fails and parent delay is 0, causing instantaneous termination".into(),
        });
    }

    // DLG-004 and DLG-007: link indices, against the list each one targets.
    //
    // Each index is bounded by the length of the list it points into rather
    // than the one it lives in: StartingList and a reply's EntriesList both
    // target the entry list, while an entry's RepliesList targets the reply
    // list.
    //
    // Two findings rather than one, because the two values fail in opposite
    // ways and an author needs to be told which they have. Past the end, the
    // file does not open at all. Exactly at the end, it opens and hurts you
    // later. Reporting both under one id would make the message wrong for
    // whichever case it did not describe, which is what it used to be.
    let entries_len = dlg.entries.len();
    let replies_len = dlg.replies.len();

    let mut past_end = false;
    let mut at_end = false;
    let bounds = dlg
        .starting_list
        .iter()
        .map(|link| classify_link(link.index, entries_len))
        .chain(dlg.entries.iter().flat_map(|node| {
            node.links
                .iter()
                .map(|link| classify_link(link.index, replies_len))
        }))
        .chain(dlg.replies.iter().flat_map(|node| {
            node.links
                .iter()
                .map(|link| classify_link(link.index, entries_len))
        }));
    for bound in bounds {
        match bound {
            LinkBound::InRange => {}
            LinkBound::AtEnd => at_end = true,
            LinkBound::PastEnd => past_end = true,
        }
    }

    if past_end {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-004",
            fields: vec![path("EntryList"), path("ReplyList"), path("StartingList")],
            severity: Severity::Error,
            message: "Node link index is past the end of the list it targets, which will trigger a fatal engine load failure".into(),
        });
    }

    if at_end {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-007",
            fields: vec![path("EntryList"), path("ReplyList"), path("StartingList")],
            severity: Severity::Error,
            message: "Node link index equals the length of the list it targets; the engine's own bounds test admits this one value, so the file loads and the link reads one element past the end of the array during the conversation".into(),
        });
    }

    // DLG-005: Context Zeroing. FadeType is 0, but FadeDelay, FadeLength or FadeColor are set.
    let context_zeroing = dlg.entries.iter().chain(dlg.replies.iter()).any(|node| {
        node.fade_type == 0
            && (node.fade_delay > 0.0
                || node.fade_length > 0.0
                || node.fade_color != [0.0, 0.0, 0.0])
    });
    if context_zeroing {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-005",
            fields: vec![path("EntryList"), path("ReplyList")],
            severity: Severity::Warning,
            message: "Fade delay/length/color is configured but FadeType is 0, causing the engine to discard the timings".into(),
        });
    }

    diagnostics
}

#[cfg(test)]
mod tests {
    use super::*;

    use rakata_generics::dlg::{DlgLink, DlgNode};

    /// A default `Dlg` trips other rules, so every assertion here picks its
    /// rule out by id rather than counting diagnostics.
    fn ids(dlg: &Dlg) -> Vec<&'static str> {
        lint(dlg).into_iter().map(|d| d.rule_id).collect()
    }

    fn link(index: u32) -> DlgLink {
        DlgLink {
            index,
            ..DlgLink::default()
        }
    }

    /// A conversation with `entries` entry nodes and `replies` reply nodes,
    /// carrying no links of its own.
    fn conversation(entries: usize, replies: usize) -> Dlg {
        Dlg {
            entries: vec![DlgNode::default(); entries],
            replies: vec![DlgNode::default(); replies],
            ..Dlg::default()
        }
    }

    #[test]
    fn an_index_equal_to_the_count_is_the_one_the_engine_lets_through() {
        let mut dlg = conversation(2, 0);
        dlg.starting_list = vec![link(2)];

        let ids = ids(&dlg);
        assert!(ids.contains(&"DLG-007"), "{ids:?}");
        assert!(
            !ids.contains(&"DLG-004"),
            "the file loads, so the fatal-load finding must not also fire: {ids:?}"
        );
    }

    #[test]
    fn the_last_real_index_is_clean() {
        // Without this the rule above would pass against one that flagged
        // every index, which would be the same result on every broken file
        // and a different one on every working one.
        let mut dlg = conversation(2, 0);
        dlg.starting_list = vec![link(1)];

        let ids = ids(&dlg);
        assert!(!ids.contains(&"DLG-007"), "{ids:?}");
        assert!(!ids.contains(&"DLG-004"), "{ids:?}");
    }

    #[test]
    fn an_index_past_the_count_is_the_fatal_one_instead() {
        let mut dlg = conversation(2, 0);
        dlg.starting_list = vec![link(3)];

        let ids = ids(&dlg);
        assert!(ids.contains(&"DLG-004"), "{ids:?}");
        assert!(!ids.contains(&"DLG-007"), "{ids:?}");
    }

    #[test]
    fn an_empty_target_list_makes_index_zero_the_admitted_value() {
        // The case the off-by-one is easiest to reason past: with no replies
        // at all, index 0 is both invalid and inside `count < index`.
        let mut dlg = conversation(1, 0);
        dlg.entries[0].links = vec![link(0)];

        let ids = ids(&dlg);
        assert!(ids.contains(&"DLG-007"), "{ids:?}");
        assert!(!ids.contains(&"DLG-004"), "{ids:?}");
    }

    #[test]
    fn each_of_the_three_relationships_is_walked() {
        // Three separate walks over three lists, and each index is bounded by
        // the list it targets rather than the one it sits in. Getting two
        // right proves nothing about the third, so each is exercised alone.
        let mut from_starting = conversation(1, 1);
        from_starting.starting_list = vec![link(1)];
        assert!(ids(&from_starting).contains(&"DLG-007"));

        // An entry's links target the reply list: index 1 against one reply.
        let mut from_entry = conversation(2, 1);
        from_entry.entries[0].links = vec![link(1)];
        assert!(ids(&from_entry).contains(&"DLG-007"));

        // A reply's links target the entry list: index 1 against one entry.
        let mut from_reply = conversation(1, 2);
        from_reply.replies[0].links = vec![link(1)];
        assert!(ids(&from_reply).contains(&"DLG-007"));
    }

    #[test]
    fn a_link_bounded_by_the_wrong_list_would_be_missed() {
        // Discriminator for the three walks above: an entry link at index 1
        // with two replies is fine, and only a rule bounding it against the
        // entry list (length 1) would flag it.
        let mut dlg = conversation(1, 2);
        dlg.entries[0].links = vec![link(1)];

        let ids = ids(&dlg);
        assert!(!ids.contains(&"DLG-007"), "{ids:?}");
        assert!(!ids.contains(&"DLG-004"), "{ids:?}");
    }
}
