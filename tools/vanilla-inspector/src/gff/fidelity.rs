//! `validate bytes`: does a GFF re-serialise to the bytes it was read from?
//!
//! Nothing in the tree establishes this. One fixture round-trips byte-exactly,
//! which shows the writer can reproduce one layout rather than that it
//! reproduces the toolset's.
//!
//! It decides the shape of the editing document. If the writer is faithful
//! across the corpus, a document can hold a parsed tree and serialise on save.
//! If it is not, the document has to keep the bytes it was opened from and
//! hand them back when nothing was mutated, or opening a file and saving it
//! untouched would rewrite it.
//!
//! # Two results, reported apart
//!
//! **Layout.** The bytes differ and the output re-reads to an equal tree.
//! Nothing was lost; the writer made a different but valid arrangement. It
//! has that freedom in several places: the label array is built by
//! deduplicating through a hash map in first-encounter order, so a file whose
//! own array is ordered differently, or which repeats a label, re-serialises
//! differently with every field intact.
//!
//! **Lossy.** The bytes differ and the output re-reads to a different tree, or
//! does not re-read at all. Something was dropped or corrupted.
//!
//! These point opposite ways and are never added together. Layout differences
//! say the document holds its source bytes. A lossy round trip says stop and
//! fix the writer, and one count covering both could not tell a re-layout from
//! silent data loss.
//!
//! # Where the difference falls, not how many
//!
//! A count says to hold the bytes. A location says which writer freedom is in
//! play, and some may be cheap to make faithful later. Each mismatch is
//! bucketed by the block its first differing byte lands in, using the
//! original file's own header offsets: a file differing only in the label
//! block is a different finding from one differing in field data.
//!
//! `validate gff` cannot answer any of this. It compares labels and values and
//! deliberately not bytes, because a typed view is a projection. No typed view
//! appears anywhere in this path.

use std::collections::BTreeMap;
use std::path::Path;

use rakata_core::{ResRef, ResourceType};
use rakata_formats::erf::ErfIndex;
use rakata_formats::gff::{read_gff_from_bytes, write_gff_to_vec};

use crate::common::{make_corpus, open_game};

/// The header's own block order, which is the order the offsets appear in.
const BLOCKS: [&str; 6] = [
    "struct array",
    "field array",
    "label array",
    "field data",
    "field indices",
    "list indices",
];

/// What one file's round trip did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    /// The output matched the input byte for byte.
    Identical,
    /// The bytes differ and the tree survives. Carries the block index the
    /// first differing byte fell in, or `None` for the header itself.
    Layout(Option<usize>),
    /// Not a file's verdict: one block whose declared size disagrees, folded
    /// in beside the file's own outcome so both can be counted.
    Resized(usize),
    /// The bytes differ and the tree does not survive.
    Lossy,
    /// The input would not parse. Neither identical nor different.
    Unparsed,
    /// The tree parsed and would not write back.
    Unwritten,
}

/// One resource type's tally.
#[derive(Debug, Default)]
struct Tally {
    files: usize,
    identical: usize,
    layout: usize,
    lossy: usize,
    unparsed: usize,
    unwritten: usize,
    /// Layout mismatches by the block the first difference falls in, `None`
    /// keyed as the header.
    blocks: BTreeMap<Option<usize>, usize>,
    /// Layout mismatches by every block whose declared size disagrees.
    ///
    /// The first-difference histogram cannot answer which freedoms are in
    /// play: the earliest differing block shifts every offset after it, so it
    /// masks the rest. Sizes come from both headers and are comparable
    /// whatever moved.
    resized: BTreeMap<usize, usize>,
    /// A few names per outcome, so a finding can be reproduced by hand.
    ///
    /// The lowest by name rather than the first seen. The install sweep runs
    /// on several threads, so "first three" differs between two runs of the
    /// same binary, and a report that changes when nothing did cannot be
    /// diffed against an earlier one. Duplicates are kept: three files sharing
    /// a resref is itself worth seeing.
    examples: BTreeMap<&'static str, Vec<String>>,
}

/// How many names each outcome carries in the report.
const EXAMPLES_PER_OUTCOME: usize = 3;

impl Tally {
    fn record(&mut self, resref: &ResRef, outcome: Outcome) {
        if let Outcome::Resized(block) = outcome {
            *self.resized.entry(block).or_default() += 1;
            return;
        }
        self.files += 1;
        let label = match outcome {
            Outcome::Identical => {
                self.identical += 1;
                return;
            }
            Outcome::Layout(block) => {
                self.layout += 1;
                *self.blocks.entry(block).or_default() += 1;
                "layout"
            }
            Outcome::Lossy => {
                self.lossy += 1;
                "lossy"
            }
            Outcome::Unparsed => {
                self.unparsed += 1;
                "unparsed"
            }
            Outcome::Unwritten => {
                self.unwritten += 1;
                "unwritten"
            }
            // Handled above, before the file count.
            Outcome::Resized(_) => unreachable!("a resized block returns early"),
        };
        let names = self.examples.entry(label).or_default();
        let name = resref.to_string();
        let at = names.partition_point(|kept| kept <= &name);
        names.insert(at, name);
        names.truncate(EXAMPLES_PER_OUTCOME);
    }
}

/// The blocks a GFF header declares, as `(name index, start, end)`.
///
/// Read off the file being compared against rather than off our own output,
/// so a mismatch is placed in the layout the toolset wrote.
fn blocks_of(bytes: &[u8]) -> Vec<(usize, usize, usize)> {
    // Six (offset, count) pairs after the eight-byte type and version, each
    // block's length being its count times the entry width. Field data and
    // both index arrays count bytes rather than entries.
    const WIDTHS: [usize; 6] = [12, 12, 16, 1, 1, 1];
    let word = |at: usize| -> Option<usize> {
        let raw = bytes.get(at..at + 4)?;
        usize::try_from(u32::from_le_bytes(raw.try_into().ok()?)).ok()
    };
    (0..6)
        .filter_map(|index| {
            let offset = word(8 + index * 8)?;
            let count = word(8 + index * 8 + 4)?;
            Some((index, offset, offset + count * WIDTHS[index]))
        })
        .collect()
}

/// Which block the first differing byte falls in, or `None` for the header.
fn first_difference_block(original: &[u8], rewritten: &[u8]) -> Option<usize> {
    let at = original
        .iter()
        .zip(rewritten)
        .position(|(a, b)| a != b)
        // Equal as far as the shorter runs, so the difference is the length.
        .unwrap_or_else(|| original.len().min(rewritten.len()));
    blocks_of(original)
        .into_iter()
        .find(|(_, start, end)| at >= *start && at < *end)
        .map(|(index, _, _)| index)
}

/// Round-trips one file's bytes and says what happened.
///
/// Compared against the bytes handed in, never a re-read: a second read gives
/// the resolver another chance to answer differently and would leave a
/// mismatch ambiguous.
fn classify(bytes: &[u8]) -> (Outcome, Vec<usize>) {
    let Ok(parsed) = read_gff_from_bytes(bytes) else {
        return (Outcome::Unparsed, Vec::new());
    };
    let Ok(rewritten) = write_gff_to_vec(&parsed) else {
        return (Outcome::Unwritten, Vec::new());
    };
    if rewritten == bytes {
        return (Outcome::Identical, Vec::new());
    }
    let verdict = match read_gff_from_bytes(&rewritten) {
        Ok(reparsed) if reparsed == parsed => {
            Outcome::Layout(first_difference_block(bytes, &rewritten))
        }
        // Either our own output will not parse, or it parses to something
        // else. Both mean the tree did not survive the trip.
        _ => Outcome::Lossy,
    };
    (verdict, resized_blocks(bytes, &rewritten))
}

/// Every block whose declared size differs between the two headers.
fn resized_blocks(original: &[u8], rewritten: &[u8]) -> Vec<usize> {
    let before = blocks_of(original);
    let after = blocks_of(rewritten);
    before
        .iter()
        .zip(&after)
        .filter(|((_, a_start, a_end), (_, b_start, b_end))| a_end - a_start != b_end - b_start)
        .map(|((index, ..), _)| *index)
        .collect()
}

/// Walks the install, and the save backup when one is given.
pub fn run(game_dir: &Path, saves_dir: Option<&Path>, threads: Option<usize>) {
    let game = open_game(game_dir);
    let corpus = make_corpus(&game, threads);

    let mut tallies: Vec<(ResourceType, Tally)> = Vec::new();
    for kind in ResourceType::GFF_BACKED {
        let tally = corpus
            .for_each(
                *kind,
                Tally::default,
                |resref: &ResRef, data: &[u8]| {
                    let (outcome, resized) = classify(data);
                    Some((*resref, outcome, resized))
                },
                |mut tally: Tally, entry: Option<(ResRef, Outcome, Vec<usize>)>| {
                    if let Some((resref, outcome, resized)) = entry {
                        tally.record(&resref, outcome);
                        for block in resized {
                            tally.record(&resref, Outcome::Resized(block));
                        }
                    }
                    tally
                },
            )
            .unwrap_or_else(|error| {
                eprintln!("Corpus walk failed for {}: {error}", kind.extension());
                std::process::exit(1);
            });
        if tally.files > 0 {
            tallies.push((*kind, tally));
        }
    }

    report("install", &tallies);

    if let Some(dir) = saves_dir {
        // Reported apart from the install and never merged. Saves are where
        // the document path earns its keep, and they are a different corpus
        // with a different provenance.
        let saved = sweep_saves(dir);
        println!();
        report("save backup", &saved);
    }

    let swept: usize = tallies.iter().map(|(_, t)| t.files).sum();
    if swept == 0 {
        eprintln!("Refusing to report: no GFF was read from the install.");
        std::process::exit(1);
    }
}

/// Prints one corpus's result, with the population beside each line.
fn report(corpus: &str, tallies: &[(ResourceType, Tally)]) {
    let total: usize = tallies.iter().map(|(_, t)| t.files).sum();
    println!(
        "=== {corpus}: {total} GFF files across {} types",
        tallies.len()
    );
    if tallies.is_empty() {
        println!("  nothing read, so nothing is claimed either way");
        return;
    }

    println!(
        "\n  {:<6} {:>7} {:>10} {:>7} {:>6} {:>9} {:>10}",
        "type", "files", "identical", "layout", "lossy", "unparsed", "unwritten"
    );
    for (kind, tally) in tallies {
        println!(
            "  {:<6} {:>7} {:>10} {:>7} {:>6} {:>9} {:>10}",
            kind.extension(),
            tally.files,
            tally.identical,
            tally.layout,
            tally.lossy,
            tally.unparsed,
            tally.unwritten
        );
    }

    let sum = |pick: fn(&Tally) -> usize| tallies.iter().map(|(_, t)| pick(t)).sum::<usize>();
    println!(
        "\n  identical {} of {total}, layout {}, lossy {}, unparsed {}, unwritten {}",
        sum(|t| t.identical),
        sum(|t| t.layout),
        sum(|t| t.lossy),
        sum(|t| t.unparsed),
        sum(|t| t.unwritten)
    );

    let mut blocks: BTreeMap<Option<usize>, usize> = BTreeMap::new();
    for (_, tally) in tallies {
        for (block, count) in &tally.blocks {
            *blocks.entry(*block).or_default() += count;
        }
    }
    let mut resized: BTreeMap<usize, usize> = BTreeMap::new();
    for (_, tally) in tallies {
        for (block, count) in &tally.resized {
            *resized.entry(*block).or_default() += count;
        }
    }
    if resized.is_empty() {
        println!("  every block keeps its size; the differences are ordering alone");
    } else {
        println!("\n  blocks whose declared size disagrees, counted per file:");
        for (block, count) in &resized {
            println!("    {:<16} {count}", BLOCKS[*block]);
        }
    }

    if blocks.is_empty() {
        println!("  no layout difference to place");
    } else {
        println!(
            "\n  where a layout difference starts, over {} files:",
            sum(|t| t.layout)
        );
        for (block, count) in &blocks {
            let name = block.map_or("header", |index| BLOCKS[index]);
            println!("    {name:<16} {count}");
        }
    }

    for (kind, tally) in tallies {
        for (label, names) in &tally.examples {
            println!(
                "    e.g. {} {label}: {}",
                kind.extension(),
                names.join(", ")
            );
        }
    }
}

/// Folds every GFF inside `<saves_dir>/*/SAVEGAME.sav`.
///
/// A save holds one nested archive per visited module, so the resources are a
/// level in rather than at the top.
fn sweep_saves(saves_dir: &Path) -> Vec<(ResourceType, Tally)> {
    let mut per_kind: BTreeMap<u16, (ResourceType, Tally)> = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(saves_dir) else {
        return Vec::new();
    };
    for entry in entries.flatten() {
        let Ok(outer) = ErfIndex::open(entry.path().join("SAVEGAME.sav")) else {
            continue;
        };
        // Each module archive is indexed through a window over the outer one,
        // so neither is held whole. Every top-level entry is tried and the
        // flat session resources are the ones that fail to index, which is
        // why nothing here has to know which entry is an archive.
        for position in 0..outer.len() {
            let Some(section) = outer.entry_section(position) else {
                continue;
            };
            let Ok(inner) = ErfIndex::new(section) else {
                continue;
            };
            for (at, resource) in inner.entries().iter().enumerate() {
                let Some(kind) = resource.resource_type.known_type() else {
                    continue;
                };
                if !ResourceType::GFF_BACKED.contains(&kind) {
                    continue;
                }
                let tally = &mut per_kind
                    .entry(kind.type_id())
                    .or_insert_with(|| (kind, Tally::default()))
                    .1;
                // A resource the archive claims and cannot hand over is
                // recorded rather than skipped. A sweep that drops what it
                // could not read reports a corpus it never finished.
                let Ok(bytes) = inner.read_entry(at) else {
                    tally.record(&resource.resref, Outcome::Unparsed);
                    continue;
                };
                let (outcome, resized) = classify(&bytes);
                tally.record(&resource.resref, outcome);
                for block in resized {
                    tally.record(&resource.resref, Outcome::Resized(block));
                }
            }
        }
    }
    per_kind.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A header declaring one entry in each block, laid out back to back.
    fn header(counts: [u32; 6]) -> Vec<u8> {
        const WIDTHS: [u32; 6] = [12, 12, 16, 1, 1, 1];
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"TST V3.2");
        let mut offset = 56u32;
        for (index, count) in counts.iter().enumerate() {
            bytes.extend_from_slice(&offset.to_le_bytes());
            bytes.extend_from_slice(&count.to_le_bytes());
            offset += count * WIDTHS[index];
        }
        bytes.resize(usize::try_from(offset).expect("small"), 0);
        bytes
    }

    /// Every block is reachable, and a byte in one is not attributed to
    /// another. Named per block rather than spot-checked, because the whole
    /// point of the bucketing is telling a label difference from a field-data
    /// one and a test hitting two of six would not.
    #[test]
    fn a_difference_is_placed_in_the_block_it_falls_in() {
        let original = header([1, 1, 1, 4, 4, 4]);
        // Start of each block, given the counts above.
        let starts = [
            (None, 8usize),
            (Some(0), 56),
            (Some(1), 68),
            (Some(2), 80),
            (Some(3), 96),
            (Some(4), 100),
            (Some(5), 104),
        ];
        for (expected, at) in starts {
            let mut rewritten = original.clone();
            rewritten[at] ^= 0xFF;
            assert_eq!(
                first_difference_block(&original, &rewritten),
                expected,
                "a difference at byte {at} belongs to {expected:?}"
            );
        }
    }

    /// A shorter output is a difference at the point it stops.
    ///
    /// Zipping the two would otherwise walk only the shorter one and find
    /// nothing, reporting a truncated write as identical.
    #[test]
    fn a_truncated_output_differs_where_it_ends() {
        let original = header([1, 1, 1, 4, 4, 4]);
        let rewritten = original[..original.len() - 2].to_vec();
        assert_eq!(first_difference_block(&original, &rewritten), Some(5));
    }
}
