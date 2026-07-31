# Contributing Guide

Welcome to the Rakata workspace! This guide outlines how we build, how we test, and the core rules for keeping our code clean, compliant, and maintainable.

## License Policy

*   **License**: All workspace crates use `GPL-3.0-or-later`.
*   **Third-Party Components**: New dependencies must be compatible (MIT, Apache-2.0, BSD). Add them to `THIRD_PARTY_NOTICES.md` before merge.

## Clean Room Implementation

To ensure everything we build is 100% our own original work and we aren't accidentally borrowing from other community tools (if you're curious about why we're so strict about this, check out [`docs/src/legal.md`](legal.md)):

1.  **Reference Policy**: Treat existing tools (like PyKotor) as behavioral references, not copy sources.
2.  **No Copy-Paste**: Do not copy source code blocks, large comments, or docstrings from third-party sources into Rust files.
3.  **Re-Derivation**: Derive implementation logic from format documentation, observed behavior (hex dumps), and black-box fixture analysis.
4.  **Reverse Engineering**:
    *   Behavior verification via disassembly tools (e.g., Ghidra) is allowed for interoperability analysis.
    *   Do not copy decompiled code into source files.
    *   Record findings as paraphrased behavior notes natively within the relevant format specification under [`docs/src/formats/`](formats/index.md).

### What belongs in the Engine Audits

The entire Rakata format specifications manual (`docs/src/formats/`) serves as the **engine audit layer** between reverse engineering and implementation. All Rust code is written strictly from these engine audits (specifically the `Engine Audits & Decompilation` sections embedded in each format's blueprint), not from raw decompilation output.

*   **Record**: Field names, data types, default values, error conditions, and observable behavioral rules (e.g., "field X is clamped to range 0--100", "list is sorted ascending by field Y").
*   **Do not record**: Step-by-step algorithmic sequences, control flow structure, or implementation details that go beyond what is needed for interoperability. The test is: *could someone implement correct behavior from this note without it dictating a specific code structure?*

### Format Work vs Engine Reimplementation

Right now, this workspace is exclusively focused on format parsing, linting, and modding tools - reading, writing, and validating the game's actual data files. We are fundamentally just mapping out how the original game structures its data so we can build cool tools around it.

Building an actual game engine replacement (with gameplay logic, AI, and rendering pipelines) is a completely different beast for another day. But that's exactly why these format blueprints are so critical: if someone wants to build an engine later, they can just use our shared engine audits to understand the data, rather than having to dig through raw decompiled binaries themselves!

## Code Style & Linting

### Pre-commit Hooks

We use [pre-commit](https://pre-commit.com/) to keep the codebase consistently formatted without anyone having to manually police it. After cloning the repository, it's highly recommended to set up the hooks:

```sh
pre-commit install
pre-commit install --hook-type pre-push
```

This registers two quick automated stages:

- **pre-commit**: Formats your code via `cargo fmt --all` (auto-fixing it for you) and runs `cargo clippy` across all targets.
- **pre-push**: Runs `cargo test --workspace --all-features` to ensure tests are green before you push.

Try to avoid skipping hooks using `--no-verify`. If a hook catches something, it's usually just a helpful clippy suggestion or a quick formatting tweak!

### Manual Checks

If you don't like automated hooks and prefer running things manually from the workspace root before committing, you absolutely can:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets --all-features
cargo test --workspace --all-features
```

*Note: Passing `--all-features` to clippy and test is important so it catches optional code paths like `serde` and `tracing`! We just ask that `fmt` and `clippy` run cleanly before you open a Pull Request.*

### Idiomatic Rust

To keep the codebase consistently safe, lean, and fast, we heavily rely on a few core Rust principles:

*   **Safe Numeric Casts**: To prevent silent truncation bugs, we enforce `#![warn(clippy::as_conversions)]`. Avoid the raw `as` keyword; lean on `From`, `TryFrom`, or `.into()`. If an unsafe cast is truly unavoidable (like an `f32` down to an `i32`), use a scoped `#[allow(clippy::as_conversions)]` and drop an inline comment explaining why it's safe.
*   **No Primitive Obsession**: We heavily utilize strongly-typed wrappers (like `ResRef`) rather than passing raw `[u8; 16]` or `String` primitives around.
*   **Strict Error Handling**: We explicitly forbid `.unwrap()` and `.unwrap_unchecked()` in library code. Everything must propagate cleanly via `Result` using typed error enums (managed via `thiserror`).
*   **Composition over Hierarchy**: We prefer lean, flat structs and trait combinators over deep, messy object-oriented class hierarchies.
*   **Honest Projections in Typed Views**: Typed views over GFF in `rakata-generics` (`Utc`, `Uti`, `Are`, `Git`, `Dlg`, `Ifo`, `Utd`, `Ute`, `Utm`, `Utp`, `Uts`, `Utt`, `Utw`) model only the fields they enumerate. `from_gff` silently drops unmodelled fields and `to_gff` writes only the modelled ones. Do not add an `extra_fields` accumulator on the struct; callers that need byte-exact preservation work with the raw `Gff` tree directly. See [Typed Views and Raw GFF](architecture.md#typed-views-and-raw-gff) for the rationale.
*   **Project-Then-Resolve Decoded Views**: Decoded views (`UtiResolved`, `UtcResolved`, etc.) split into a scope-free projection (`format.project(...)`) and a per-scope resolution (`projection.resolve(&mut cache)`). `Uti::resolve(&mut cache)` is the single-scope shortcut. All queries on a resolved view are `&self` borrow-free reads against eager-resolved cached state; the view does not retain the cache borrow. To query under a different scope, resolve the same projection again against a different context. See [Decoded Views: Projection and Resolution](architecture.md#decoded-views-projection-and-resolution) for the rationale.
*   **Iterators over Loops**: We prefer functional iterator chains (`map`, `filter`, `fold`) over maintaining manual mutable state in `for` loops.
*   **Zero-cost Features**: Optional functionality (like `serde` serialization or `tracing` telemetry) must introduce absolutely zero overhead when disabled.
*   **Safe by Default**: We use `#![forbid(unsafe_code)]` across all core parser crates to enforce strict memory safety boundaries.

## Testing & Quality

Our testing approach is a **Gray Box** strategy: we use our hard-earned white-box knowledge of the game engine (via Ghidra audits) to build extremely strictly-validated black-box test cases for our parsers. We want to test against how the real game engine behaves, not against artificial mocks.

When adding a brand new format, please make sure your PR includes:

*   **Fixture-Backed Tests**: Full roundtrip coverage using synthetic test files (stored in `fixtures/`). We never commit real game assets; run `cargo test --test gen_fixtures -- --ignored` to safely generate them! Byte-exact roundtrip assertions are the gold standard for any format where the engine consumes bytes exactly as written.
*   **Mutation Tests**: A quick pass to verify the parser safely rejects malformed or corrupted inputs without panicking (usually wired up via `corruption_matrix.rs`).
*   **Module Documentation**: A clean rustdoc block showing the basic format layout.

### Ask what a passing test proved

A test that passes has not necessarily checked anything. Before you trust one, ask what it compared and against what. Three failure modes come up often enough in this codebase to be worth naming, and each one produces a pass that looks exactly like a real one.

#### The test repeats the code's mistake

If you write a test from the same understanding that produced the implementation, it confirms the two agree. It does not confirm either is right.

The minigame types read their enemy and obstacle lists off the wrong parent. The reader had it wrong, the module diagram in `are.rs` had it wrong, and the round-trip test had it wrong, because one person wrote all three from one reading of the format. Three sources agreeing was a single mistake stored three times, and every enemy and obstacle in the game parsed as absent for as long as the type existed.

Real game files were the only source that could disagree, because they are the only one nobody on this project wrote.

#### The test never reaches what it checks

The test runs, reports success, and never touches its subject. To catch this, make the test prove it got somewhere rather than prove it found nothing wrong. Count what it examined and assert that count is not zero.

These all shipped:

*   `cargo test <filter>` prints `test result: ok` when the filter matches no tests at all. Use `scripts/test-filter.sh`, which fails when a filter matches nothing.
*   A value comparison walked one side's fields and skipped any label the other side lacked. Renaming a field on both sides passed.
*   Schema checks recurse only where an entry declares child fields, so anything below an entry that declares none was never visited. Three separate checks did this independently, which is why `gff_schema::walk` now descends by default and stopping at the top level is what you ask for.
*   A test for diagnostic grouping hit a type-mismatch rule first and returned before it reached the grouping.
*   A check written to catch skipped levels built its input with `Default::default()`, whose lists are empty, so it stopped above every level it existed to cover.
*   A coverage check on `Git` built its input from the schema, which filled `UseTemplates` with an arbitrary non-zero value. That flag selects between two forms of the file, so every run took the same branch and the seven `Saved*` types were never called.

That last one deserves care, because unlike the others it leaves no trace: nothing is missing, nothing is empty, and the walk completes normally. It goes one way at a fork, and the other way is invisible.

Three of these share a cause worth stating on its own. **A generated fixture exercises only what its generator produced.** Child fields it does not build, lists it leaves empty, and branches it does not select are all outside the test's reach, and none of them look like gaps from inside the test.

#### The test acquires a blind spot it did not start with

The first mode describes a test that was wrong from the start. This one describes a test that was independent and stopped being so, because each disagreement was settled in the code's favour.

`FieldSchema::absent` records what the game engine holds for a field a file omits, and it is populated from the audit pages under `docs/src/formats/`. A check compares each reader's fallback against it. That check is worth more than a round-trip precisely because its two sides come from different places and can therefore disagree.

`Utd`'s `Invulnerable` fell back to the file's `Plot` value. The schema entry was changed to match, on the reasoning that the reader looked right. It was not: the engine reads `Invulnerable` before it reads `Plot`, so its fallback sees the constructor's zero and never the file's value, which is what the page says. Every disagreement settled that way turns one more entry into a copy of the reader, and the check quietly becomes a comparison between the code and itself.

When a check built on documentation disagrees with the code, the documentation decides, unless you can say from the documentation why it is wrong.

#### Break it on purpose before you rely on it

Reintroduce the defect, run the test, and confirm the assertion you expected is the one that fails. Four of the six cases above were caught this way and by nothing else. A test you have never seen fail has not yet earned anything.

When a check depends on two things, break each one separately. A grouping keyed on both a field's path and its reason had to fail differently for each half; that is what made the key defensible rather than merely plausible.

None of this argues for writing more tests. It argues for knowing what the ones you have looked at.

### The Reserved Field Rule

Game engines are weird, and sometimes they leave mysterious "padding" or "reserved" sections in their binary formats. Every struct field that corresponds to a reserved region must be:

*   Stored strictly as a named array (e.g., `reserved: [u8; N]`) in the format struct.
*   Read directly from the source bytes verbatim.
*   Written back verbatim during a roundtrip.

If a writer zeroes out or silently drops a reserved field you parsed, we consider that a "lossless bug" -- even if the engine doesn't explicitly seem to use those bytes. If you're constructing a *brand new file* from scratch, you can safely write zeroes for reserved regions, but the struct must be capable of storing exactly what it read off disk.

## Release Process

*(**TODO**: We haven't cut an official production release yet! Right now we are aggressively building out the [`rakata-lint`](../../crates/rakata-lint/) engine rules and expanding our format coverage. Once we officially stabilize `v0.3.0` to crates.io, we'll formalize our exact release checklist, dependency license refreshes, and CI pipelines here.)*
