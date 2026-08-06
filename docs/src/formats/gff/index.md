# GFF (Generic File Format)

The Generic File Format (GFF) is BioWare's core binary serialization format, functioning like a binary JSON object or XML tree. It holds arbitrarily nested structures, typed fields, and lists, powering UI layouts, character sheets, dialogues, and area descriptions.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.gff`, `.utc`, `.uti`, `.utp`, `.ute`, `.utd`, `.dlg`, `.are`, `.ifo`, etc. |
| **Magic Signature** | Target type (e.g. `UTC `) / `V3.2` |
| **Type** | Generic Hierarchical Data |
| **Rust Reference** | [View `rakata_formats::Gff` in Rustdocs](/rakata/api/rakata_formats/gff/) |

### File Layout

A 56-byte header holding an offset-and-count pair for each of six sections, and the sections themselves. The write order below is fixed and every section is located by its own header entry, so a reader never has to assume adjacency. (The audit further down counts seven contiguous sections, which is the same file: it counts the header as the first.)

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
| `0x00` | `struct_id` | `i32` | **Not a free tag.** Several formats read it as a discriminator. See below. |
| `0x04` | `data_or_offset` | `u32` | Overloaded. See below. |
| `0x08` | `field_count` | `u32` | How many fields this struct has. |

> [!WARNING]
> **`struct_id` carries real meaning in several formats, and a writer that invents one breaks the file silently**
> The container itself does nothing with the value. Per-format readers do, and they read it instead of a field, so there is no label to search for and nothing reports a wrong value.
>
> Two attested cases. A [UTC](utc.md)'s `Equip_ItemList` element carries **the equipment slot as its struct id**, as a single bit: across every creature in `chitin.key` and the module RIM archives the ids that occur are `1`, `2`, `8`, `16`, `32`, `128`, `256`, `512`, `1024`, `16384`, `32768`, `65536` and `131072`, and nothing else. A [GIT](git.md) object list uses **one fixed id per list**, which is how an element knows what kind of object it is.
>
> So a writer copying a struct from one place to another must carry its id, and a writer creating one must know which value the format expects. Emitting `-1` everywhere produces a file that parses and loses every equipped item.
>
> `-1` genuinely means nothing **where a format does not use the field**, which is most structs and every one this page describes generically.

#### Which record is the root

**Struct record `0`.** Nothing in the header says so, which is the gap: a reader holding the struct array and the field array has no stated place to begin.

Measured rather than assumed, and by the property that defines a root rather than by position: across every UTC and GIT in `chitin.key` and the module RIM archives, **no struct field and no list element ever points at index `0`**. Every other record is reachable from it and it is reachable from nothing.

#### Field record (12 bytes)

| Offset | Field | Type |
|---|---|---|
| `0x00` | `field_type` | `u32` |
| `0x04` | `label_index` | `u32` |
| `0x08` | `data_or_offset` | `u32` |

`label_index` indexes the label section, which is a flat array of 16-byte NUL-padded names. Labels are shared, so two fields with the same name in different structs point at one entry.

#### Field type codes

Eighteen codes, and the first ten are the ordinary scalars. The **Storage** column is the part a reader has to get right: it says whether `data_or_offset` holds the value itself or points somewhere, and where.

| Code | Type | Storage |
|---|---|---|
| `0` | `BYTE` | Value, in the low byte |
| `1` | `CHAR` | Value, signed, in the low byte |
| `2` | `WORD` | Value, in the low two bytes |
| `3` | `SHORT` | Value, signed, in the low two bytes |
| `4` | `DWORD` | Value |
| `5` | `INT` | Value, signed |
| `6` | `DWORD64` | Offset into field data; 8 bytes |
| `7` | `INT64` | Offset into field data; 8 bytes, signed |
| `8` | `FLOAT` | Value, reinterpreted as `f32` |
| `9` | `DOUBLE` | Offset into field data; 8 bytes |
| `10` | `CExoString` | Offset into field data |
| `11` | `CResRef` | Offset into field data |
| `12` | `CExoLocString` | Offset into field data |
| `13` | `VOID` | Offset into field data |
| `14` | `Struct` | **A struct-array index, not an offset** |
| `15` | `List` | Byte offset into the list indices array |
| `16` | `Vector4` | Offset into field data; four `f32` |
| `17` | `Vector3` | Offset into field data; three `f32` |
| `18` | `StrRef` | **Encoding not established.** Defined by the format and present in none of the four archive families surveyed below, so nothing attests how it stores its value. See the note under the table. |

The four-byte scalars sit in `data_or_offset` directly rather than being pointed at. Anything wider than four bytes is in the field-data blob, including `DWORD64`, `INT64` and `DOUBLE`, which is easy to miss because their siblings are immediate.

> [!WARNING]
> **Code `18` cannot be decoded from this manual, and saying so is the answer**
> Every other code above has a storage rule because a file demonstrated it. Code `18` occurs in none of the four archive families, so nothing here establishes whether it stores its value immediately like the other four-byte scalars or points into the field-data blob.
>
> That is a different situation from `INT64` and `DOUBLE`, which also occur nowhere in the static archives but do have storage rules, established from the codes around them and from saves. `18` has neither.
>
> **A reader that meets one should surface it rather than guess.** Choosing the wrong branch of "immediate or offset" reads a plausible number out of the wrong region, which is the same failure the `Struct` note describes and just as quiet.

##### The complex encodings

Each is written at the offset `data_or_offset` gives, counted from `field_data_offset`.

| Type | Layout at that offset |
|---|---|
| `CExoString` | `u32` byte length, then exactly that many bytes. Not NUL-terminated. |
| `CResRef` | **`u8`** byte length, then that many bytes. The length is one byte, not four, and the value is capped at 16. |
| `CExoLocString` | `u32` total size of everything after this word, then `u32` StrRef, then `u32` substring count, then that many substrings. Each substring is a `u32` language-and-gender id, a `u32` length, and that many bytes. See below for what the id holds. |
| `VOID` | `u32` byte length, then that many raw bytes. |
| `Vector3` | Three `f32`: `x`, `y`, `z`. |
| `Vector4` | Four `f32`: `w`, `x`, `y`, `z`. Scalar first. |

> [!NOTE]
> **The language-and-gender id, and how little of it vanilla exercises**
> The conventional encoding is `language * 2 + gender`, with `0` for masculine, so an English feminine substring is `1`. That is general knowledge about the format rather than something this binary was seen doing: *(provenance: **paraphrase**)*.
>
> What the files establish is narrower and worth knowing before you rely on the formula. **Every substring in `chitin.key` and the module RIM archives carries id `0`**, without exception, across the handful of localised strings that carry inline text at all. So vanilla exercises exactly one value, and the multiplier and the gender bit are both unattested here.
>
> The language codes themselves, and the one the engine special-cases, are on the [TLK page](../text/tlk.md), which documents them as a separate concept with its own codepage mapping.

> [!IMPORTANT]
> **A `Struct` field holds an index, not an offset**
> Code `14` puts a direct index into the struct array in `data_or_offset`. Every other pointer-like field in the format holds a byte offset, so this one reads as an inconsistency and is easy to implement as an offset by analogy with its neighbours.
>
> The two readings do not fail loudly against each other. Struct records are 12 bytes, so index `n` and byte offset `12n` are both plausible numbers landing inside the same section, and a reader using the wrong one produces a file that parses into the wrong tree rather than one that errors.

`List` is the other indirection. `data_or_offset` is a byte offset into the list indices array, where a `u32` count is followed by that many struct-array indices, one per element.

> [!IMPORTANT]
> **An empty list is representable, and it is not the same thing as an absent field**
> The distinction matters more than it looks: four format pages turn on it, and [UTC](utc.md) records a case where absent and present-but-empty behave identically on a fresh template and **diverge** on an object that already holds values.
>
> An empty list is a field record like any other, with type `15`, whose `data_or_offset` points at a `u32` zero. The count word is the whole entry; no struct indices follow it. Measured across every GFF in `chitin.key` and the module RIM archives, empty lists are ordinary rather than exceptional, and **offset `0` is legal and used** — several thousand distinct offsets occur, `0` among them, so a reader must not treat a zero offset as a missing field.
>
> So the three states are distinguishable in the file: the label is absent, or it is present with a count of zero, or it is present with elements. A writer that drops a list rather than emitting a zero count has changed the file's meaning wherever a page says those two differ.

A `CExoLocString` in `chitin.key` is almost always a bare StrRef pointing into the TLK, with no inline text at all: only a handful carry any, and each of those carries exactly one substring, with language-and-gender id `0`.

That is a fact about `chitin.key` and nothing else. Module RIMs and saves were not in it, and a save is where player-entered text would have to live, so whether either exercises the substring loop is unchecked rather than settled. Implement the loop and test it against something other than the base archives.

##### How these were established

The codes and their encodings are not inherited from another project's header file. They were derived from the bytes and then checked structurally: **decoding every field with the encodings above, the field-data blob tiles exactly in every GFF in a retail `chitin.key`**, with no gap, no overlap, and the last span ending precisely on `field_data_count`.

That check is worth understanding because of what it rules out. A wrong length rule for any one of the variable-length types leaves a hole or an overrun somewhere in the blob, and a wrong reading of `Struct` or `List` puts an index outside its array. Getting a whole corpus to tile with no slack means the lengths are right, not merely consistent with our reader, and the check is reproducible against any retail install.

The same check tiles every GFF in the save corpus too, and the six sections tile from byte 56 to end of file in every GFF of both. That matters because saves carry type codes `chitin.key` does not, so the encodings are confirmed against archives that exercise more of the code space rather than against one archive alone.

##### Which codes actually appear, and where

A reader that meets only one kind of archive will conclude the format is smaller than it is, so this is reported per archive rather than per category. Four populations have been opened: the GFFs in `chitin.key`, the module RIM archives under `modules/` and `rims/`, the static ERF archives (`lips/` plus `patch.erf`), and a save corpus.

| Code | `chitin.key` | Module RIMs | Static ERFs | Saves |
|---|:-:|:-:|:-:|:-:|
| `0` `2` `3` `4` `5` `8` `10` `11` `12` `14` `15` `17` | ● | ● | partial | ● |
| `13` `VOID` | — | ● | — | ● |
| `16` `Vector4` | — | ● | — | ● |
| `1` `CHAR`, `6` `DWORD64` | — | — | — | ● |
| `7` `INT64`, `9` `DOUBLE` | — | — | — | — |

`VOID` and `Vector4` are **not save-only**. Both are absent from `chitin.key` and present in module RIMs, so a reader working from the base BIFs alone will not meet them and a reader working from any module will.

Every `Vector4` in either population is a GIT `Orientation`, which corroborates rather than complicates the audit below: GIT's camera list really is the format's only `Vector4` call site, and the field is written by the toolset into static GITs as well as by the engine into saved ones. `VOID` in a module RIM is likewise narrow; in saves it carries the packed value arrays in `GLOBALVARS.res` and a flag block in `PARTYTABLE.res`.

`CHAR` and `DWORD64` are the codes that really are save-only: absent from `chitin.key`, from every module RIM and from the static ERFs, and abundant in saves. `INT64` and `DOUBLE` appear in none of the four, which is an absence with a named scope rather than a reason to think the codes are unreal -- a reader must still handle them.

> [!NOTE]
> **Why `Vector4`'s component order can be read off the files**
> The `w, x, y, z` order is documented from the engine below, and saved GITs confirm it independently. Across every `Vector4` in the save fixtures the second and third slots are zero and the first and fourth vary, and all of them are unit-length. A camera that only turns on the spot has a non-zero scalar and one non-zero axis term, which under `w, x, y, z` is exactly the first and fourth slots. Under an `x, y, z, w` reading the non-zero pair would have to be the third and fourth instead.
>
> The identity value settles it from the other side. One camera carries `(1, 0, 0, 0)`, the identity under `w, x, y, z`; under the alternative that same value is a half-turn about `x`, which is not an orientation a resting camera holds.

##### Text encoding

GFF stores text as bytes and declares no encoding anywhere in the file, so a reader cannot learn it from the container. There is no lookup in the engine either: it hands the bytes to the process's ANSI codepage, which is Windows-1252 on a western install. The [TLK page](../text/tlk.md) documents the one place the engine special-cases a language and what follows from that.

In practice the text in `chitin.key` is almost entirely ASCII. The only byte outside that range anywhere in its strings and resrefs is the plus-or-minus sign, in the Pazaak card names. Treating GFF text as single-byte and decoding it as Windows-1252 reproduces that archive exactly, and nothing in it requires a multi-byte sequence. Module RIMs and saves were not scanned for this, and player-entered text lives in the latter.

#### The overloaded word

`data_or_offset` is the mechanic the whole format turns on, and it means different things depending on context rather than carrying a discriminator of its own:

- **On a field** whose type fits in four bytes, it *is* the value. For anything larger -- strings, resrefs, doubles, structs, lists -- it is an offset into the field data blob or into the index arrays.
- **On a struct** with exactly one field, it is that field's index directly. With any other count it is a byte offset into the field indices array, where `field_count` consecutive indices live.

**A struct with `field_count == 0` has no defined meaning for the word**, and no vanilla file provides one: not a single zero-field struct occurs in any GFF in `chitin.key` or the module RIM archives. The rule above still applies literally, so the word is an offset into the field indices array naming zero consecutive indices, and nothing dereferences it. **A reader must not follow it**, and a writer creating one has no vanilla precedent to match. [UTI](uti.md) describes what the engine does with an empty entry in a `PropertiesList`, which is a code path a hand-authored file can reach even though no shipped file does.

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

Each blueprint page documents how the K1 GOG executable (`swkotor.exe`) maps that layout into memory through its `Load*FromGFF` functions, which is what `rakata-lint` validates against.

**How far to trust any given claim is a per-page question, and each page answers it.** Every Engine Audits section names the function it was read from and its [provenance level](../index.md#provenance), and those levels differ: some rows are traced instruction by instruction, some are measured against real files, and most are derived from one decompilation pass that nothing has separately re-checked.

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
