# rakata-lint Architecture

## Purpose

Validate KotOR GFF resource files against engine-derived field schemas. The goal is to catch crash-causing errors, silent truncations, and dead data in mods before they hit the engine.

All validation rules originate from Phase 0 Ghidra audits of `swkotor.exe` (K1 GOG build), documented in `docs/notes/evidence_log.md`.

## Design Principles

1. **Operates on raw GFF data** — validates parsed `Gff`/`GffStruct` from `rakata-formats`, not typed generics from `rakata-generics`. This lets the linter see every field in the binary, including unmodeled and toolset-only fields.

2. **Schema-driven core** — each GFF type has a static schema (an array of `FieldSchema` entries) defining every field the K1 engine reads. A generic validator walks the GFF against the schema. This keeps type checking and required-field logic centralized and declarative.

3. **Behavioral rules layer** — per-type behavioral rules (value range checks, cross-field consistency, 2DA lookups) layer on top of the schema validator. These are hand-coded functions, not declarative data, because the logic is too varied to express in a schema.

4. **Collects all diagnostics** — never early-exits on the first issue. Returns a `Vec<LintDiagnostic>` so the user sees everything at once.

5. **Three severity levels**:
   - **Error** — engine would crash or corrupt state (e.g., invalid Race index, duplicate class IDs)
   - **Warning** — engine silently truncates, clamps, or ignores (e.g., Appearance > 255, Gender > 4)
   - **Info** — dead data, toolset-only fields, forced defaults (e.g., GroundPile always 1)

## Data Flow

```
Raw GFF bytes
    │
    ▼
rakata-formats::read_gff_from_bytes()
    │
    ▼
Gff { file_type, root: GffStruct }
    │
    ▼
rakata-lint::lint(&gff)
    ├── match file_type → select schema
    ├── validate_schema(root, schema)   ← type checks, required fields, unrecognized
    └── type_rules::lint_xxx(root)      ← behavioral rules (Phase 2+)
    │
    ▼
Vec<LintDiagnostic>
```

## Module Layout

```
src/
├── lib.rs            Public API: lint(), re-exports
├── diagnostic.rs     LintDiagnostic, Severity
├── schema.rs         FieldSchema, GffType, validate_schema()
└── schemas/          Per-type schema definitions
    ├── mod.rs
    ├── utw.rs        UTW (11 fields — simplest)
    ├── utm.rs        UTM (6 scalar + ItemList)
    ├── uts.rs        UTS (24 scalar + Sounds list)
    ├── utt.rs        UTT (28 scalar + Geometry list)
    ├── uti.rs        UTI (20 scalar + PropertiesList)
    ├── utd.rs        UTD (56 fields)
    ├── utp.rs        UTP (62 fields)
    ├── utc.rs        UTC (most complex — 5 load functions)
    └── are.rs        ARE (61 scalar + lists)
```

## Diagnostic Rule IDs

Generic schema rules use the `SCHEMA-` prefix:
- `SCHEMA-001` — Type mismatch (field exists but wrong GFF type)
- `SCHEMA-002` — Missing required field
- `SCHEMA-003` — Unrecognized field (not read by K1 engine)

Per-type behavioral rules use the type prefix (e.g., `UTW-001`, `UTC-003`). These are added in later phases as the behavioral rule functions are implemented.

## Phase Roadmap

### Phase 1 (current): Schema Validation
- Static field schemas for all 9 GFF generic types
- Generic validator: type check + required field + unrecognized field
- Tests against fixture files

### Phase 2: Range & Reference Validation
- Value range checks (e.g., Appearance ≤ 255, Gender ≤ 4, GoodEvil ≤ 100)
- 2DA index validation (BaseItem, TrapType, Race, GenericType)
- ResRef resolution checks (scripts, audio, templates)

### Phase 3: Cross-Resource Consistency
- Linked tag resolution (transition triggers → area tags)
- Inventory item validation (UTC equipment → UTI existence)
- Conversation tree integrity

## Dependencies

- `rakata-formats` — `Gff`, `GffStruct`, `GffField`, `GffValue` types
- `thiserror` — error types
- `tracing` — optional instrumentation (feature-gated)

## Evidence Source

Every field in every schema traces directly to a Ghidra decompilation of `swkotor.exe`. The mapping is documented in `docs/notes/evidence_log.md` under "GFF Generic Type Audits (Phase 0)".
