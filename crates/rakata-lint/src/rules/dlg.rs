use crate::diagnostic::{at, path, LintDiagnostic, Severity};
use rakata_formats::gff::GffPath;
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
    //
    // One finding carrying every node that offends, rather than one finding
    // per node: it is one thing wrong with the file, and a caller wants to
    // step through where it shows up. The two lists are walked apart because
    // a node's address says which one it came from.
    let mut camera_compliance = Vec::new();
    for (in_entries, nodes) in [(true, &dlg.entries), (false, &dlg.replies)] {
        for (index, node) in nodes.iter().enumerate() {
            if node.camera_id != -1 && node.camera_angle != 6 {
                if in_entries {
                    camera_compliance.push(at("EntryList[].CameraID", &[index]));
                    camera_compliance.push(at("EntryList[].CameraAngle", &[index]));
                } else {
                    camera_compliance.push(at("ReplyList[].CameraID", &[index]));
                    camera_compliance.push(at("ReplyList[].CameraAngle", &[index]));
                }
            }
        }
    }
    if !camera_compliance.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-001",
            fields: camera_compliance,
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
    //
    // The entry and reply halves stay apart because they test different
    // fallbacks, and now also because a node's address says which list it is
    // in.
    let mut ghost_delay = Vec::new();
    for (index, node) in dlg.entries.iter().enumerate() {
        if node.delay == u32::MAX
            && node.sound.is_empty()
            && node.vo_resref.is_empty()
            && dlg.delay_entry == 0
        {
            ghost_delay.push(at("EntryList[].Delay", &[index]));
        }
    }
    for (index, node) in dlg.replies.iter().enumerate() {
        if node.delay == u32::MAX
            && node.sound.is_empty()
            && node.vo_resref.is_empty()
            && dlg.delay_reply == 0
        {
            ghost_delay.push(at("ReplyList[].Delay", &[index]));
        }
    }
    if !ghost_delay.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-003",
            fields: ghost_delay,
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

    // Each link is placed as well as classified, so a finding names the links
    // that fail rather than the lists they are somewhere inside.
    let mut past_end = Vec::new();
    let mut at_end = Vec::new();
    let mut file = |bound: LinkBound, address: GffPath| match bound {
        LinkBound::InRange => {}
        LinkBound::AtEnd => at_end.push(address),
        LinkBound::PastEnd => past_end.push(address),
    };

    for (index, link) in dlg.starting_list.iter().enumerate() {
        file(
            classify_link(link.index, entries_len),
            at("StartingList[].Index", &[index]),
        );
    }
    for (node_index, node) in dlg.entries.iter().enumerate() {
        for (link_index, link) in node.links.iter().enumerate() {
            file(
                classify_link(link.index, replies_len),
                at("EntryList[].RepliesList[].Index", &[node_index, link_index]),
            );
        }
    }
    for (node_index, node) in dlg.replies.iter().enumerate() {
        for (link_index, link) in node.links.iter().enumerate() {
            file(
                classify_link(link.index, entries_len),
                at("ReplyList[].EntriesList[].Index", &[node_index, link_index]),
            );
        }
    }

    if !past_end.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-004",
            fields: past_end,
            severity: Severity::Error,
            message: "Node link index is past the end of the list it targets, which will trigger a fatal engine load failure".into(),
        });
    }

    if !at_end.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-007",
            fields: at_end,
            severity: Severity::Error,
            message: "Node link index equals the length of the list it targets; the engine's own bounds test admits this one value, so the file loads and the link reads one element past the end of the array during the conversation".into(),
        });
    }

    // DLG-005: Context Zeroing. FadeType is 0, but FadeDelay, FadeLength or FadeColor are set.
    let mut context_zeroing = Vec::new();
    for (in_entries, nodes) in [(true, &dlg.entries), (false, &dlg.replies)] {
        for (index, node) in nodes.iter().enumerate() {
            if node.fade_type != 0 {
                continue;
            }
            if node.fade_delay > 0.0 {
                context_zeroing.push(if in_entries {
                    at("EntryList[].FadeDelay", &[index])
                } else {
                    at("ReplyList[].FadeDelay", &[index])
                });
            }
            if node.fade_length > 0.0 {
                context_zeroing.push(if in_entries {
                    at("EntryList[].FadeLength", &[index])
                } else {
                    at("ReplyList[].FadeLength", &[index])
                });
            }
            if node.fade_color != [0.0, 0.0, 0.0] {
                context_zeroing.push(if in_entries {
                    at("EntryList[].FadeColor", &[index])
                } else {
                    at("ReplyList[].FadeColor", &[index])
                });
            }
        }
    }
    if !context_zeroing.is_empty() {
        diagnostics.push(LintDiagnostic {
            rule_id: "DLG-005",
            fields: context_zeroing,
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

    /// Where a finding says it is, as text.
    fn addresses(dlg: &Dlg, rule: &str) -> Vec<String> {
        lint(dlg)
            .into_iter()
            .filter(|d| d.rule_id == rule)
            .flat_map(|d| d.fields)
            .map(|path| path.to_string())
            .collect()
    }

    /// One finding, every offending link's own address, from all three walks
    /// at once. The rule used to name the three lists and leave a reader to
    /// search them.
    #[test]
    fn a_link_finding_names_every_link_that_failed() {
        // Index 3 against a list of two is past the end; index 2 would be the
        // value the engine's own bounds test lets through, which is DLG-007.
        let mut dlg = conversation(2, 2);
        dlg.starting_list = vec![link(0), link(3)];
        dlg.entries[1].links = vec![link(3)];
        dlg.replies[0].links = vec![link(0), link(3)];

        assert_eq!(
            addresses(&dlg, "DLG-004"),
            vec![
                "StartingList[1].Index".to_owned(),
                "EntryList[1].RepliesList[0].Index".to_owned(),
                "ReplyList[0].EntriesList[1].Index".to_owned(),
            ]
        );
        assert_eq!(
            lint(&dlg).iter().filter(|d| d.rule_id == "DLG-004").count(),
            1,
            "three bad links are one finding, not three"
        );
    }

    /// The two node lists are told apart, which naming a bare label could not
    /// do: the same index in each is a different place.
    #[test]
    fn a_node_finding_says_which_list_the_node_is_in() {
        let mut dlg = conversation(2, 2);
        for node in dlg.entries.iter_mut().chain(dlg.replies.iter_mut()) {
            node.camera_id = 4;
            node.camera_angle = 0;
        }
        assert_eq!(
            addresses(&dlg, "DLG-001"),
            vec![
                "EntryList[0].CameraID".to_owned(),
                "EntryList[0].CameraAngle".to_owned(),
                "EntryList[1].CameraID".to_owned(),
                "EntryList[1].CameraAngle".to_owned(),
                "ReplyList[0].CameraID".to_owned(),
                "ReplyList[0].CameraAngle".to_owned(),
                "ReplyList[1].CameraID".to_owned(),
                "ReplyList[1].CameraAngle".to_owned(),
            ]
        );
    }

    /// Only the fade fields that are actually set, rather than all three on
    /// every node that has any of them.
    #[test]
    fn a_fade_finding_names_only_the_values_that_are_set() {
        let mut dlg = conversation(2, 0);
        dlg.entries[0].fade_type = 0;
        dlg.entries[0].fade_length = 1.0;
        dlg.entries[1].fade_type = 0;
        dlg.entries[1].fade_color = [0.5, 0.0, 0.0];

        assert_eq!(
            addresses(&dlg, "DLG-005"),
            vec![
                "EntryList[0].FadeLength".to_owned(),
                "EntryList[1].FadeColor".to_owned(),
            ]
        );
    }
}
