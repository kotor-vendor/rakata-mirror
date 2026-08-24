# rakata-lint Architecture

## Purpose

Validate KotOR GFF resource files against engine-derived field schemas. The goal is to catch crash-causing errors, silent truncations, and dead data in mods before they hit the engine.

All validation rules originate from Ghidra audits of `swkotor.exe` (K1 GOG build), documented per-format in the main documentation under `docs/src/formats/gff/`.

## Design Principles

1. **Operates on the layer that minimizes duplicated engine knowledge** — schema validation and intra-resource sanity checks walk raw `Gff`/`GffStruct` from `rakata-formats` because they're specifically validating fields the typed views drop (toolset-only fields, dead data, unmodeled bytes). Range / 2DA / cross-resource rules operate on typed generics (`Uti`, `Utc`, ...) from `rakata-generics` because the typed view already extracts the dispatch and resolution work those rules would otherwise re-implement.

2. **Schema-driven core** — each GFF type has a static schema (an array of `Field` entries) defining every label the K1 engine reads and what it does with each. A generic validator walks the GFF against the schema, resolving a split list's arm from its selector the way the reader does. This keeps type checking and required-field logic centralized and declarative.

3. **Behavioral rules layer** — per-type behavioral rules (value range checks, cross-field consistency, 2DA lookups) layer on top of the schema validator. These are hand-coded functions, not declarative data, because the logic is too varied to express in a schema.

4. **Collects all diagnostics** — never early-exits on the first issue. Returns a `Vec<LintDiagnostic>` so the user sees everything at once.

5. **Three severity levels**:
   - **Error** — engine would crash or corrupt state (e.g., invalid Race index, duplicate class IDs)
   - **Warning** — engine silently truncates, clamps, or ignores (e.g., Appearance > 255, Gender > 4)
   - **Info** — dead data, toolset-only fields, forced defaults (e.g., GroundPile always 1)

6. **Reads the user's install, not a vanilla baseline** — every rule answers against the 2DAs and overrides the user actually loaded, the same way the engine does. The engine itself does not distinguish vanilla rows from mod-added rows, and neither does the linter. Specifically:
   - Range checks bound against the loaded `TwoDa::rows.len()` from `TwoDaCache`, never against a hardcoded vanilla row count.
   - ResRef existence checks go through `GameVfs`, which honours every override source the caller provides. A rule asking "does this resref resolve?" gets the answer for the user's actual install.
   - No rule hardcodes a vanilla resref naming pattern, a vanilla enum value set beyond what the engine binary itself enforces, or a vanilla row label.
   - When a 2DA is missing or fails to parse, the rule emits a `LINT-CTX-*` diagnostic and skips, rather than silently passing or falsely flagging.

   This is what makes the crate usable for pre-flight linting of mod packages without per-mod changes.

7. **A diagnostic has to distinguish** — a rule that fires on essentially every valid file carries no information, whatever its severity. `Info` limits the damage, not the emptiness.

   The finding being true is not the test. `Repos_PosX`/`Repos_Posy` genuinely are ignored by a shop UI the engine builds when it opens, and the vanilla toolset also wrote them on 1,290 of 1,327 inventory entries across 37 of 38 shipped stores. A per-file diagnostic there says "this store is normal" and nothing else.

   Contrast the `GroundPile` example under severity above, which fires on a placeable that says `false` against an engine that forces `true`. Same category of finding, opposite fire rate, and the fire rate is what decides whether the rule is worth reading.

   **So measure the fire rate against the corpus before a rule ships**, and treat a rule that fires on nearly everything as a fact about the format rather than a fact about the file. Facts about the format belong on the format's page, which is where a reader goes once, instead of in a diagnostic that repeats per file.

## Data Flow

```
Raw GFF bytes
    |
    v
rakata-formats::read_gff_from_bytes()
    |
    v
Gff { file_type, root: GffStruct }
    |
    v
rakata-lint::lint(&gff)
    |-- match file_type -> select schema
    |-- validate_schema(root, schema)   <- type checks, required fields, unrecognized
    `-- type_rules::lint_xxx(root)      <- Phase 1 intra-resource rules
    |
    v
Vec<LintDiagnostic>
```

`lint_with_context(&gff, &mut LintContext)` layers Phase 2 rules on top. It runs everything `lint()` does, then dispatches per-file-type into the `*_range` rule sets. Those rules parse a typed view via `rakata-generics` (e.g. `Uti::from_gff`) and check it against 2DA tables borrowed from the `LintContext`'s `TwoDaCache`. The context holds the cache for the whole lint pass so repeated 2DA loads across rules and resources amortize.

## Module Layout

```
src/
├── lib.rs            Public API: lint(), lint_with_context(), re-exports
├── diagnostic.rs     LintDiagnostic, Severity
├── schema.rs         validate_schema() against rakata_formats::schema::Field
├── context.rs        LintContext (GameVfs borrow + TwoDaCache for Phase 2+)
└── rules/            Per-type lint rules
    ├── mod.rs
    ├── range.rs      Shared Phase 2 helpers (check_against_2da, ...)
    ├── are.rs / are_range.rs
    ├── dlg.rs / dlg_range.rs
    ├── git.rs / git_range.rs
    ├── ifo.rs / ifo_range.rs
    ├── utc.rs / utc_range.rs
    ├── utd.rs / utd_range.rs
    ├── ute.rs / ute_range.rs
    ├── uti.rs / uti_range.rs
    ├── utm.rs / utm_range.rs
    ├── utp.rs / utp_range.rs
    ├── uts.rs / uts_range.rs
    ├── utt.rs / utt_range.rs
    └── utw.rs        (no separate _range module; nothing range-checkable beyond the schema)
```

Each `<type>.rs` holds the Phase 1 (intra-resource) rules for that GFF type. The matching `<type>_range.rs` holds Phase 2 (range / 2DA / resref) rules, dispatched from `lint_with_context`.

## Diagnostic Rule IDs

Generic schema rules use the `SCHEMA-` prefix:
- `SCHEMA-001` — Type mismatch (field exists but wrong GFF type)
- `SCHEMA-002` — Missing required field
- `SCHEMA-003` — Unrecognized field (not declared in the schema at all)
- `SCHEMA-004` — Value outside a declared numeric constraint
- `SCHEMA-005` — Dead field (declared, and the engine never reads it)

Per-type behavioral rules use the type prefix (e.g., `UTW-001`, `UTI-006`). These are added as the behavioral rule functions are implemented and are numbered within their format's rule set.

Lint-context diagnostics use the `LINT-CTX-` prefix. They surface when the context itself can't satisfy a lookup (e.g., a 2DA failed to parse and the rule was skipped) so the consumer knows a rule didn't run rather than seeing silent absence.

## Roadmap

### Schema (Complete)
- Static field schemas for all 13 GFF generic types
- Generic validator: type check + required field + unrecognized field
- Tests against fixture files

### Phase 1: Intra-Resource Sanity (Complete)
- Engine-derived value rules (forced defaults, sentinel handling, truncation behaviour)
- Dead-data detection (toolset-only fields, fields the engine ignores)
- Context-aware field rules (e.g. UTI's TextureVar only matters when base item's model_type == 1)

### Phase 2: Range / Reference Validation (Complete)
- Value range checks (e.g., Appearance <= 255, Gender <= 4, GoodEvil <= 100)
- 2DA index validation (BaseItem, TrapType, Race, GenericType, PropertyName, Subtype, etc.)
- ResRef resolution checks (scripts, audio, templates)

### Phase 3: Cross-Resource Consistency (Planned)
- Linked tag resolution (transition triggers -> area tags)
- Inventory item validation (UTC equipment -> UTI existence)
- Conversation tree integrity
- StrRef -> TLK presence checks

## Dependencies

- `rakata-core` — primitives (`ResRef`, `ResourceTypeCode`) used across rule types
- `rakata-formats` — `Gff`, `GffStruct`, `GffField`, `GffValue` (raw GFF inspection for schema and Phase 1 rules)
- `rakata-generics` — typed structs (`Uti`, `Utc`, ...) consumed by Phase 2 rules
- `rakata-extract` — `GameVfs` and `TwoDaCache` (held by `LintContext` for Phase 2+ resource lookups)
- `thiserror` — typed error enums
- `tracing` — optional instrumentation (feature-gated)

## Evidence Source

Every field in every schema traces directly to a Ghidra decompilation of `swkotor.exe`. The mapping is documented in the main project documentation under `docs/src/formats/gff/`.
