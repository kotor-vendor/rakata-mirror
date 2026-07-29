#!/usr/bin/env bash
#
# Runs `cargo test` with a name filter and fails if the filter matched nothing.
#
# `cargo test somefilter` prints "test result: ok" and exits 0 when the filter
# matches no tests at all. That is the correct thing for cargo to do and a trap
# for anyone using a filtered run as evidence:
#
#     test result: ok. 0 passed; 0 failed; 0 ignored; 372 filtered out
#
# Read quickly, that is a pass. It means the test never ran. The failure mode
# bites hardest during falsification, where the whole point is to introduce a
# defect and watch a specific test fail: a typo in the filter reports success
# and the guard goes unverified.
#
# This has now happened three times in this repo, each time caught only by
# noticing the "filtered out" count by eye. Hence a check rather than a habit.
#
# Usage:
#   scripts/test-filter.sh <filter> [extra cargo test args...]
#   scripts/test-filter.sh mini_game_struct_roundtrips -p rakata-generics
#
# Exit codes: cargo's own on a real failure, 2 when the filter matched nothing.

set -uo pipefail

if [ $# -lt 1 ]; then
    echo "usage: $0 <filter> [cargo test args...]" >&2
    exit 64
fi

filter="$1"
shift

output=$(cargo test "$@" --all-features "$filter" 2>&1)
status=$?
printf '%s\n' "$output"

# Every harness prints one "test result:" line. Sum what actually ran across
# all of them; "filtered out" is deliberately not counted, since that is the
# number that makes an empty run look like a pass.
ran=$(printf '%s\n' "$output" | awk '
    /^test result:/ {
        for (i = 1; i <= NF; i++) {
            if ($(i + 1) ~ /^(passed|failed|ignored);?$/) {
                total += $i
            }
        }
    }
    END { print total + 0 }
')

if [ "$ran" -eq 0 ]; then
    echo >&2
    echo "error: filter '$filter' matched no tests, so nothing was verified." >&2
    echo "       cargo reported success because there was nothing to fail." >&2
    exit 2
fi

exit $status
