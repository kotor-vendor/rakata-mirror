#!/usr/bin/env python3
"""Fill in `absent:` on schema entries, one `FieldSchema` block at a time.

Populating a view's absent-field defaults means editing a few dozen entries
that differ only in a label and a value, which is mechanical enough to script
and repetitive enough that hand-editing invites transcription errors of its
own. This does the edit; deciding what value each entry gets is a reading job
that no script can do.

## The failure this is shaped around

The first version matched from a label to the next `AbsentDefault::Unexamined`
anywhere below it. That works exactly once per file. As soon as a block has
been patched, the label's match runs past its own entry and lands on the next
unpatched one, so a correct-looking value gets written onto the wrong field.
It reported the right number of edits and the schema still compiled, and the
guard that compares readers against these declarations passed, because the
misplaced values happened to agree with the readers they landed next to.

Splitting the file into `FieldSchema` blocks first makes that impossible: a
replacement can only touch the block whose own label matched.

## Check the residual, not the count

`apply` returns the number of edits *and* the labels it never matched. The
count is the useless half. "Patched 52" was true of the broken version too;
"these three labels you asked for were never found" is what exposed it, because
it can be checked against an expectation rather than merely read.

A label lands in the residual when it is already populated, spelled
differently in the schema, or absent from the file. All three are worth seeing.
Anything you passed deliberately and did not get should stop the run.

## Use

    import sys; sys.path.insert(0, "scripts")
    from patch_absent_defaults import apply

    edits, missing = apply("crates/rakata-generics/src/ute.rs", {
        "Difficulty": 'AbsentDefault::Stamped(DefaultValue::Int32(0), "ute.md: ...")',
    })
    assert not missing, missing

Add `DefaultValue` to the file's `gff_schema` import if the values need it, and
run `cargo fmt` afterwards; the replacement does not try to match rustfmt's
line wrapping.
"""

import re

_BLOCK = re.compile(r"FieldSchema \{\n(?:.*?\n)*?\s*\},\n", re.M)
_LABEL = re.compile(r'label: "([^"]+)"')
# Anchored on the `children:` line that always follows, because an
# `AbsentDefault` payload is prose and prose contains anything: the first
# version stopped at a semicolon and silently skipped fourteen entries whose
# citations happened to have one.
_ABSENT = re.compile(r"absent: AbsentDefault::(\w+).*?,\n(?=\s*children:)", re.S)

#: Which existing states an edit is allowed to overwrite.
#:
#: `Unexamined` alone is the safe default: a first pass fills in blanks. A
#: later pass answering a question RE has since traced must also target
#: `Unanswered`, which is what `states` is for. Nothing overwrites a valued
#: entry without being asked, because that is how a correct answer gets
#: replaced by a worse one.
DEFAULT_STATES = ("Unexamined",)


def apply(path, mapping, states=DEFAULT_STATES):
    """Replace `absent:` in each block whose label appears in `mapping`.

    `mapping` maps a GFF label to the full `AbsentDefault::...` expression to
    put there, without the trailing comma.

    `states` names the existing `AbsentDefault` variants an edit may replace,
    defaulting to `Unexamined` alone. Pass `("Unexamined", "Unanswered")` when
    landing answers to questions that were previously terminal.

    Returns `(edits, missing)`, where `missing` is the sorted labels that
    matched no eligible block. A rerun is a no-op rather than a second layer
    of edits, since the state no longer matches.

    **Read `missing` against what you asked for.** Eighteen answers once failed
    to land because they were `Unanswered` while this only targeted
    `Unexamined`; the residual said so and the run reporting it was the one
    that caught it.
    """
    source = open(path).read()
    out, cursor, edits, seen = [], 0, 0, set()

    for match in _BLOCK.finditer(source):
        block = match.group(0)
        label = _LABEL.search(block)
        if label is None:
            continue
        replacement = mapping.get(label.group(1))
        if replacement is None:
            continue
        current = _ABSENT.search(block)
        if current is None or current.group(1) not in states:
            continue

        out.append(source[cursor : match.start()])
        out.append(block[: current.start()] + "absent: " + replacement + ",\n" + block[current.end() :])
        cursor = match.end()
        edits += 1
        seen.add(label.group(1))

    out.append(source[cursor:])
    open(path, "w").write("".join(out))
    return edits, sorted(set(mapping) - seen)
