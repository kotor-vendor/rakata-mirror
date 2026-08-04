# VIS (Visibility Graph)

VIS is an ASCII graph structure used extensively by the rendering engine to calculate occlusion culling. It plots mathematical relationships defining which room meshes are visible from any given observer room.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.vis` |
| **Magic Signature** | None |
| **Type** | Room Graph |
| **Rust Reference** | [View `rakata_formats::Vis` in Rustdocs](/rakata/api/rakata_formats/vis/) |

### Data Model Structure

The `rakata-formats` crate parses raw VIS text blocks into a strongly typed `Vis` structure. Rather than storing flat arrays of strings, `Vis` models room visibility as an adjacency list using `BTreeMap<String, BTreeSet<String>>`. This structural choice guarantees deterministic lookups while automatically mimicking the engine's internal deduplication algorithms.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for Visibility graphs mapped from `swkotor.exe`.

*Read from `Scene::LoadVisibility` at `0x004568d0` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Text Loading** | **Function:** `Scene::LoadVisibility` (`0x004568d0`)<br>The `.vis` file is executed purely as raw text. The engine continuously extracts observer and child string pairs by looping `AurResGetNextLine()` over the file buffer. |
| **Silent Forgiveness** | **Function:** `Scene::LoadVisibility` (`0x004568d0`)<br>If the parser extracts a room reference (either observer or child) that does not exist in the active area layout (which it verifies via a `FindRoom` call), the visibility entry is quietly dropped without crashing or generating logs. |
| **Bidirectional Application** | **Function:** `Scene::SetVisibility`<br>Calling `SetVisibility(room_a, room_b, 1)` inherently maps both visualization paths. The function inserts `room_b` into `room_a`'s visibility list, and immediately mirrors by adding `room_a` to `room_b`'s list while executing native deduplication. |
| **Write Generation** | **Function:** `Scene::SaveVisibility`<br>When generating a `.vis` file natively, the engine relies on an `_sscanf` block structure mapping to `"%s%d"` and uniformly pads a dual-space indent onto all child elements beneath observer headers. |

---
