# rakata-lint

Engine-derived validation for K1 GFF resources.

## Scope

Catches crash-causing errors, silent truncations, and dead data in mods before they hit the engine. Every rule traces back to a Ghidra audit of `swkotor.exe`, paraphrased into the per-format documentation under `docs/src/formats/gff/`.

## Entry Points

- **`lint(&Gff) -> Vec<LintDiagnostic>`**: Schema + intra-resource rules. No external resource access; pure check on the parsed GFF.
- **`lint_with_context(&Gff, &mut LintContext) -> Vec<LintDiagnostic>`**: Adds range / 2DA / resref-existence rules. The `LintContext` borrows a `Resolver` and owns a `TwoDaCache` for table lookups.

Diagnostics never short-circuit -- the rules collect everything they find and return one vector.

## Rule Phases

| Phase | What it covers | Status |
|---|---|---|
| Schema | Type checks, required fields, unrecognized fields | Complete |
| Phase 1 | Intra-resource sanity (engine-derived value rules, dead-data detection, context-aware field rules) | Complete |
| Phase 2 | Range checks against 2DA row counts, ResRef existence, portrait bounds | Complete (modulo UTI-007, blocked on `rakata-generics::decoded`) |
| Phase 3 | Cross-resource consistency (LinkedTo -> waypoint, inventory -> UTI templates, StrRef -> TLK, etc.) | Planned |

## Diagnostic Rule IDs

- **`SCHEMA-*`**: Generic schema rules (type mismatch, missing required, unrecognized).
- **`<TYPE>-NNN`**: Per-format behavioral rules (e.g. `UTC-008`, `UTI-006`, `UTP-003`). Numbered within their format's rule set.
- **`LINT-CTX-*`**: Diagnostics about the lint context itself (e.g. a 2DA failed to parse and the rule was skipped).

## Severity Levels

- **Error**: Engine would crash or corrupt state (e.g. invalid `Race` index, duplicate class IDs).
- **Warning**: Engine silently truncates, clamps, or ignores (e.g. `Appearance > 255`, missing referenced resref).
- **Info**: Dead data, toolset-only fields, forced defaults (e.g. `GroundPile` always 1).

## Deeper Reading

See [ARCHITECTURE.md](ARCHITECTURE.md) for the schema-vs-behavioral rule split, dependency graph, and the data flow from raw GFF bytes to a diagnostic list.
