# UTW Format (Waypoint Blueprint)

**Description**: The Waypoint (`.utw`) blueprint defines static reference coordinates within an area map. Unlike functional triggers or physical placeables, waypoints act exclusively as invisible logic markers. They provide coordinate anchors for creature patrol routes, spawn locations, camera focal points, or visible map pins in the player's UI.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.utw` |
| **Magic Signature** | `UTW ` / `V3.2` |
| **Type** | Waypoint Blueprint |
| **Rust Reference** | [View `rakata_generics::Utw` in Rustdocs](/rakata/api/rakata_generics/utw/) |

### Data Model Structure

Rakata maps a Waypoint into the `rakata_generics::Utw` struct. The struct's Rustdocs document every field's binary schema and GFF mapping; the table below is the high-level anatomy.

| Category | Covers | Representative fields |
|---|---|---|
| **Core Identity** | The waypoint's name and the tag that scripts target | `Tag`, `LocalizedName` |
| **Spatial Geometry** | The map coordinates and facing that creatures or cameras reference | `XPosition`, `XOrientation` |
| **Map Navigation Notes** | Whether the waypoint draws a pin on the player's mini-map, and the pin's text | `HasMapNote`, `MapNote` |

`rakata-lint` validates these fields against the engine constraints documented below.


### Engine Audits & Decompilation

The following documents the engine's exact load sequence and field requirements for `.utw` files mapped from `swkotor.exe`. 

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CSWSWaypoint::LoadWaypoint` at `0x005c7f30`.)*

#### Structural Load Phasing

| Function | Size | Behavior |
|---|---|---|
| `LoadWaypoint` | 682 B | The main constructor. It loads the waypoint's identity, map geometry, and checks for mini-map pins. |
| `LoadFromTemplate` | 134 B | A fallback used when dynamically spawning a waypoint from a script. |

#### Core Structural Findings

| Engine Rule | Runtime Behavior |
|---|---|
| **Map Note Two-Gate Pattern** | If `HasMapNote` is `0` or missing, the engine skips reading the map note entirely. If it is `1`, it reads the strings but uses a second gate: if the `MapNote` string itself is missing, the entire map pin block is discarded silently. |
| **Orientation Normalization** | The engine computes the squared magnitude of the orientation vectors. If it is not exactly `1.0`, it automatically calls `Vector::Normalize()` to fix the math. Non-unit vectors are tolerated but corrected instantly at load. |
| **Position Override** | When a waypoint is loaded from a `.git` area layout via `LoadWaypoints`, the engine re-reads the X and Y coordinates directly from the `.git` file, completely overriding the `.utw`. It also forcefully calculates the Z height based on the terrain collision mesh via `ComputeHeight`. |
| **Dynamic Identification** | Waypoints never pull an `ObjectId` from their own `.utw` file. It is always forcibly assigned by the `.git` list element (defaulting to `0x7f000000`). |
| **No Template Path for Placed Waypoints** | The area's `UseTemplates` flag -- which switches triggers, stores, and sounds between a save-snapshot read and a template-blueprint read -- is accepted by `LoadWaypoints` but never inspected. Every waypoint placed in a `.git` layout is always a full inline read of the waypoint struct. `LoadFromTemplate` only matters for a waypoint a script spawns dynamically at runtime, not for one placed in an area. |

#### Legacy & Ignored Data

| Finding Type | Explanation |
|---|---|
| **Superseded Legacy Fields** | Older asset revisions pad the file with fields like `TemplateResRef`, `Appearance`, `PaletteID`, `Comment`, `LinkedTo`, and `Description`. The KOTOR engine completely ignores these. |


---

### Implemented Linter Rules (Rakata-Lint)

These diagnostics are implemented under `rakata_lint::rules::utw`.

1. **UTW-001 (Map Note Double-Gating):** Warns when `MapNote` or `MapNoteEnabled` are populated but `HasMapNote=false`; this data is silently discarded by the engine.
2. **UTW-002 (Orientation Warnings):** Informs when the orientation vector magnitude is not within ~0.001 of 1.0; the engine forcibly normalizes at load.

#### Pending

- **Tag Enforcement:** Flags empty `Tag` values since waypoints are primarily targeted by name from scripts.

---
