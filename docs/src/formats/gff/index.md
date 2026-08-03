# GFF (Generic File Format)

The Generic File Format (GFF) is BioWare's core binary serialization format, functioning like a binary JSON object or XML tree. It holds arbitrarily nested structures, typed fields, and lists, powering UI layouts, character sheets, dialogues, and area descriptions.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.gff`, `.utc`, `.uti`, `.utp`, `.ute`, `.utd`, `.dlg`, `.are`, `.ifo`, etc. |
| **Magic Signature** | Target type (e.g. `UTC `) / `V3.2` |
| **Type** | Generic Hierarchical Data |
| **Rust Reference** | [View `rakata_formats::Gff` in Rustdocs](/rakata/api/rakata_formats/gff/) |

### Data Model Structure

The `rakata-formats` crate maps the GFF struct/field/list indexing graph into an in-memory model (`rakata_formats::Gff`).
- **Typed values:** GFF fields carry discrete types (`BYTE`, `SHORT`, `VOID`, `STRUCT`, `LIST`, ...). `rakata_formats::GffValue` mirrors them one-to-one, so callers never touch raw byte layouts or indirect index arrays.
- **Label deduplication:** GFF caps field labels at 16 characters and deduplicates them in a contiguous `LabelTable`. The writer reproduces this layout exactly, so serialized binaries are deterministic and byte-compatible with what the engine emits.

### File Layout

A 56-byte header holding an offset-and-count pair for each of six sections, and the sections themselves. The write order below is fixed and every section is located by its own header entry, so a reader never has to assume adjacency.

#### Header (56 bytes)

| Offset | Field | Offset | Field |
|---|---|---|---|
| `0x00` | `file_type` (fourcc) | `0x04` | `version` (fourcc, always `V3.2`) |
| `0x08` | `struct_offset` | `0x0C` | `struct_count` |
| `0x10` | `field_offset` | `0x14` | `field_count` |
| `0x18` | `label_offset` | `0x1C` | `label_count` |
| `0x20` | `field_data_offset` | `0x24` | `field_data_count` |
| `0x28` | `field_indices_offset` | `0x2C` | `field_indices_count` |
| `0x30` | `list_indices_offset` | `0x34` | `list_indices_count` |

The last three counts are **byte lengths, not element counts**, unlike the first three. Field data is a heterogeneous blob and both index arrays are `u32` runs whose element boundaries only make sense once you know which struct or field is pointing into them.

#### Struct record (12 bytes)

| Offset | Field | Type | Notes |
|---|---|---|---|
| `0x00` | `struct_id` | `i32` | Caller-assigned tag. `-1` is common and carries no meaning to the loader. |
| `0x04` | `data_or_offset` | `u32` | Overloaded. See below. |
| `0x08` | `field_count` | `u32` | How many fields this struct has. |

#### Field record (12 bytes)

| Offset | Field | Type |
|---|---|---|
| `0x00` | `field_type` | `u32` |
| `0x04` | `label_index` | `u32` |
| `0x08` | `data_or_offset` | `u32` |

#### The overloaded word

`data_or_offset` is the mechanic the whole format turns on, and it means different things depending on context rather than carrying a discriminator of its own:

- **On a field** whose type fits in four bytes, it *is* the value. For anything larger -- strings, resrefs, doubles, structs, lists -- it is an offset into the field data blob or into the index arrays.
- **On a struct** with exactly one field, it is that field's index directly. With any other count it is a byte offset into the field indices array, where `field_count` consecutive indices live.

So the same `u32` is variously an immediate value, an offset into one of three different regions, or an index. What it is at any point follows from the field's type and the struct's field count, never from anything stored beside it. A reader that guesses wrong here does not fail loudly; it reads a plausible number out of the wrong region.

### Engine Audits & Decompilation
**Binary:** `swkotor.exe`

#### Serialization Architecture (`WriteGFFFile`)
*Derived from `0x00413030` / `0x004113d0`.*

The engine allocates the output buffer entirely in-memory and serializes exactly 7 contiguous sections in an absolutely strict order. No inter-section padding or reserved alignment bytes are inserted anywhere natively. Each section's byte-offset is dynamically snapshotted into the 56-byte header, operating as the canonical write path utilized for save games and area extraction.

| Phasing Order | Section Component | Memory Footprint / Quirk |
|---|---|---|
| **Phase 1** | **Root Header** | Exactly `56` bytes (`0x38`). |
| **Phase 2** | **Struct Array** | `12B × struct_count` |
| **Phase 3** | **Field Array** | `12B × field_count` |
| **Phase 4** | **Label Array** | `16B × label_count` |
| **Phase 5** | **Field Data Blob** | Arbitrary bounds constraint. |
| **Phase 6** | **Field Indices** | Dynamic array bounds. |
| **Phase 7** | **List Indices** | Dynamic array bounds. |

> [!WARNING]
> Because BioWare enforces fixed 16-byte elements inside the Label arrays, any label that exceeds 16 characters is strictly truncated by the engine array bounds.

> [!NOTE]
> **The GFF version is always `V3.2`.** The header's version field is written by `CResGFF::CreateGFFFile` (`0x00411260`) from a single global value, and the version string a caller passes in is ignored. So the on-disk version never varies, even where the calling code asks for something else (several save-game writers request `V2.0`, but it never reaches disk). Read the `V3.2` you observe; the version is not a per-resource signal.

> [!NOTE]
> **Field-label lookup is case-sensitive.** Every `CResGFF::ReadField*` wrapper resolves its label through `CResGFF::GetFieldByLabel` (`0x00411630`), which copies the requested label into a fixed 16-byte buffer with no case-folding and compares it against each field's stored label with an inlined byte-for-byte comparison, not a case-insensitive string function. A label that differs from the one the engine's own code constructs only in capitalization -- `FortBonus` versus the engine's `fortbonus`, for instance -- never matches, full stop; it isn't a fallback path, it's a different, unmatched string. This holds for the whole `ReadField*` family (every scalar and string type), so exact-string field matching in a reader is the behaviorally-correct model of this engine, not a shortcut that happens to work on vanilla data.

> [!IMPORTANT]
> **A `Vector4` field's on-disk component order is `w, x, y, z`.** The type is used for orientation/quaternion data and appears on several format pages, but the order is a fact of the format itself, not of any one field, so it belongs here rather than repeated per-field. `CResGFF::ReadFieldQuaternion` (`0x004121b0`) and `CResGFF::WriteFieldQuaternion` (`0x00412ca0`) both do explicit field-by-field assignment into and out of the 4-float on-disk buffer, not a raw memory blit, so the order is directly legible rather than inferred: disk slot `0` is `w`, slot `1` is `x`, slot `2` is `y`, slot `3` is `z`. This was confirmed at the format's one and only `Vector4`-typed call site, GIT's `CameraList[].Orientation` (`CSWSArea::LoadPlaceableCameras`/`SavePlaceableCameras`), and cross-checked against the engine's own `Quaternion` struct layout (offset `0` = `w`, `4` = `x`, `8` = `y`, `12` = `z`) -- the same struct and the same field order already documented for the MDL model format's `Quaternion` type, reused here rather than reinvented. The identity quaternion's on-disk bytes are therefore `[1.0, 0.0, 0.0, 0.0]` (`w` first), not `[0.0, 0.0, 0.0, 1.0]`.

> [!NOTE]
> **Carry-over versus fresh-literal is a mechanism of the read call itself, not a per-field quirk, and it recurs on every format page in this section.** A GFF scalar read always takes a "default if absent" argument. In the carry-over case, the read call's own default-if-absent argument is the field's already-constructed value on the object, and the result is stored back with no visible branch on presence -- functionally a carry-over, not a fresh literal stamp, even though the assignment itself always executes. In the fresh-literal case, that argument is instead an unrelated literal baked into the call site: an absent field is stamped with that literal regardless of whatever the object already held. The two mechanisms can diverge sharply for a field that looks the same either way (see, for instance, [UTC's `LoadCreature` fields](utc.md#cswscreature-owned-fields-constructed-defaults-and-a-mechanism-break), where several read-default literals genuinely disagree with the constructor's own value). Telling the two apart -- and naming which one a given field uses -- is the single most repeated question these pages answer, which is why it's stated once here rather than redefined per page.

---

### Engine Blueprints: Specialized GFF Containers

While the `gff.md` reference explains the layout of raw GFF nodes, the engine frequently uses GFF as a structural wrapper to serialize completely deterministic entities known as **Blueprints**. These blueprints operate as the strict layouts defining creatures, dialogue trees, placeables, and area parameters. 

Because `rakata-lint` provides deep behavioral validation over these blueprints natively, we have comprehensively audited how the K1 GOG executable (`swkotor.exe`) maps these layouts into active memory via its `Load*FromGFF` functions.

> [!NOTE]
> The typed blueprint structs documented below (`Utc`, `Uti`, `Are`, `Git`, `Dlg`, `Ifo`, `Utd`, `Ute`, `Utm`, `Utp`, `Uts`, `Utt`, `Utw`) are **projections** over raw GFF, not replacements. Each `from_gff` extracts only the documented fields and silently drops anything else; `to_gff` writes only those documented fields. The raw `Gff` tree stays alongside the typed view for callers that need byte-exact fidelity. See [Typed Views and Raw GFF](../../architecture.md#typed-views-and-raw-gff) in the architecture guide for the full rationale and the choose-which-layer guidance.

#### The Blueprint Engine Audits
The audits listed in this section's navigation bar are formal, decompilation-backed blueprints cataloging KOTOR's physical constraints. They document the exact fields, load phrasing, and engine rule evaluations that supersede any generic structural validity. 

*If a field exists in GFF but breaks the engine, our Linter rules will flag it using these documentation audits as the source of truth.*

| Ext | Type | Core Function |
|---|---|---|
| [`.are`](are.md) | Area Static Blueprint | Defines overarching static world properties (weather, day/night limits, physics constraints). |
| [`.dlg`](dlg.md) | Dialogue | Encapsulates the conversation graph, branching logic, and cinematic execution sequences. |
| [`.git`](git.md) | Game Instance Template | The physical object manifest. Orchestrates exact placement, vector orientations, and template spawning. |
| [`.ifo`](ifo.md) | Module Info | Root environment metadata bridging modules together and orchestrating spawn states. |
| [`.utc`](utc.md) | Creature | Instantiates NPCs, stat-blocks, and character body configurations. |
| [`.utd`](utd.md) | Door | Configures transitions, linked bounds, and structural barriers. |
| [`.ute`](ute.md) | Encounter | Orchestrates dynamic boundary triggers and valid enemy spawning constraints. |
| [`.uti`](uti.md) | Item | Unifies structural stats across weapons, armors, and consumables. |
| [`.utm`](utm.md) | Store | Limits merchant arrays and details markup/markdown behaviors. |
| [`.utp`](utp.md) | Placeable | Standardizes interactive storage boxes, unusable statues, and deployable traps. |
| [`.uts`](uts.md) | Sound | Configures local dynamic audio emitters and distance volume calculations. |
| [`.utt`](utt.md) | Trigger | Plots physical interactive polygons tracking spatial events. |
| [`.utw`](utw.md) | Waypoint | Anchors spatial float positions for navigation grids and area transitions. |
