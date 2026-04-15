# UTW — Waypoint (2026-02-21)

**Functions**: `CSWSWaypoint::LoadWaypoint` (`0x005c7f30`), `SaveWaypoint` (`0x005c8230`), `LoadFromTemplate` (`0x005c83b0`), `CSWSArea::LoadWaypoints` (`0x00505360`)

#### Engine Fields (11)

| Field | GFF Type | Default |
|-------|----------|---------|
| Tag | CExoString | `""` |
| LocalizedName | CExoLocString | empty |
| XPosition, YPosition, ZPosition | FLOAT | `0.0` |
| XOrientation, YOrientation, ZOrientation | FLOAT | `0.0` |
| HasMapNote | BYTE | `0` |
| MapNoteEnabled | BYTE | `0` |
| MapNote | CExoLocString | empty |

#### Behavioral Findings

- **Map note two-gate pattern**: If `HasMapNote` missing or 0, engine never reads `MapNoteEnabled`/`MapNote`. If `HasMapNote == 1`, reads both, but a second gate checks `MapNote` existence — if absent, entire map note block discarded.
- **Orientation normalization**: Squared magnitude computed; if not exactly `1.0`, `Vector::Normalize` called. Non-unit vectors tolerated.
- **Position override**: `LoadWaypoints` re-reads X/Y/Z from GIT and overrides Z with terrain height via `ComputeHeight`.
- **ObjectId**: Read from GIT list element (default `0x7f000000`), not from UTW template.

#### Rust Model Assessment

**Superset-correct.** All 11 engine-read fields plus 6 toolset-only fields (`TemplateResRef`, `Appearance`, `PaletteID`, `Comment`, `LinkedTo`, `Description`). Position/orientation pass through via `source_root`.

#### Linter Rules

1. `Tag` should be non-empty for script targets
2. `HasMapNote` must be BYTE (wrong GFF type → default 0)
3. Orientation magnitude should be ~1.0 (warn; engine normalizes)
4. `MapNote`/`MapNoteEnabled` without `HasMapNote == 1` → dead data warning

---

