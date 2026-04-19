# rakata-lint Architecture

## Purpose

Validate KotOR GFF resource files against engine-derived field schemas. The goal is to catch crash-causing errors, silent truncations, and dead data in mods before they hit the engine.

All validation rules originate from Ghidra audits of `swkotor.exe` (K1 GOG build), documented per-format in the main documentation under `docs/src/formats/gff/`.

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
    └── type_rules::lint_xxx(root)      ← contextual behavioral rules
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
└── rules/            Per-type contextual lint rules
    ├── mod.rs
    ├── are.rs        ARE rules
    ├── utc.rs        UTC rules
    ├── utd.rs        UTD rules
    ├── uti.rs        UTI rules
    ├── utp.rs        UTP rules
    ├── utt.rs        UTT rules
    └── utw.rs        UTW rules
```

## Diagnostic Rule IDs

Generic schema rules use the `SCHEMA-` prefix:
- `SCHEMA-001` — Type mismatch (field exists but wrong GFF type)
- `SCHEMA-002` — Missing required field
- `SCHEMA-003` — Unrecognized field (not read by K1 engine)

Per-type behavioral rules use the type prefix (e.g., `UTW-001`, `UTC-003`). These are added as the behavioral rule functions are implemented.

## Roadmap

### Schema Validation (Complete)
- Static field schemas for all 13 GFF generic types
- Generic validator: type check + required field + unrecognized field
- Tests against fixture files

### Range & Reference Validation (Current)
- Value range checks (e.g., Appearance ≤ 255, Gender ≤ 4, GoodEvil ≤ 100)
- 2DA index validation (BaseItem, TrapType, Race, GenericType)
- ResRef resolution checks (scripts, audio, templates)

### Cross-Resource Consistency (Future)
- Linked tag resolution (transition triggers → area tags)
- Inventory item validation (UTC equipment → UTI existence)
- Conversation tree integrity

## Dependencies

- `rakata-formats` — `Gff`, `GffStruct`, `GffField`, `GffValue` types
- `thiserror` — error types
- `tracing` — optional instrumentation (feature-gated)

## Evidence Source

Every field in every schema traces directly to a Ghidra decompilation of `swkotor.exe`. The mapping is documented in the main project documentation under `docs/src/formats/gff/`.
