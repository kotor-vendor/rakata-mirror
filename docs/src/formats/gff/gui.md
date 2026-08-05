# GUI Format (Panel Layout)

**Description**: A `.gui` file describes one screen of the game's interface: a panel rectangle and a flat list of controls with their tags, positions, borders, text and colours. The in-game HUD, the equipment screen, the main menu and the message boxes each have one.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.gui` |
| **Magic Signature** | `GUI ` / `V3.2` |
| **Type** | Interface panel layout |
| **Rust Reference** | No typed view. Read as a generic [GFF](index.md) tree via `rakata_formats::Gff`. |

**Population**: 84 in `data/gui.bif`, indexed by `chitin.key`, and 7 in `patch.erf`. Five of the seven shadow resrefs that also exist in `gui.bif` (`abilities`, `character`, `equip`, `inventory`, `mainmenu`) and two appear nowhere else (`mipc212x10`, `tooltip12x10`). The type occurs in no module RIM, no `lips` archive and no texture pack.

## A `.gui` restyles a panel the binary already knows about. It cannot describe a new one.

This is the fact the rest of the page depends on, and the format's name works against it. There is no generic GUI loader that reads a control list and builds an interface from it.

What the shared panel loader does is narrow: it reads the panel's extent, colour, border and alpha, stores the `CONTROLS` list **unparsed**, and instantiates nothing from it. Every actual screen in the game is a hand-written C++ class with its controls declared as typed members at compile time. Each of those classes asks for the controls it wants **one at a time, by literal tag string**, and the lookup scans the stored list for an element whose `TAG` matches, then hands that element to the member's own loader.

So the file supplies values to a structure the executable already fixed:

- **Add a control with a new tag and nothing will ask for it.** There is no C++ member waiting to receive it, and no code path enumerates the list looking for work. The element is read into memory, never matched, and never drawn.
- **Change a control's tag and the panel loses it.** The class asks by the old string, finds nothing, and carries on with an uninitialised member.
- **You cannot change a control's kind from the file.** A control's type is whichever member the panel class declared. The file does not get a vote.
- **What you can do is real and substantial**: move and resize controls, restyle borders and fills, change fonts, colours, text and alignment, repoint images. That is what modded interface packs actually do, and it works precisely because it never touches the structure.

> [!IMPORTANT]
> **There is no single read set for this format, so prevalence figures are an upper bound**
> Which labels get read depends on which panel class opens the file, and each class asks for its own controls by name. A label present in a file that its panel class never requests is untouched **for that file**, while the same label matters in a different file opened by a different class.
>
> Every corpus figure on this page therefore says what exists on disk, never what the engine consumes. The one place liveness is stated as a fact is the panel-level table below, which the shared loader reads for every `.gui` regardless of class.

### What the shared panel loader reads

These are read for every file, before any panel class gets involved.

| Label | GFF type | Behaviour |
|---|---|---|
| `EXTENT` | Struct | Read as a whole |
| `EXTENT/LEFT`, `TOP`, `WIDTH`, `HEIGHT` | INT | Default `0` each, stored verbatim as absolute pixel counts. No scaling or normalisation happens at the read. |
| `COLOR` | Vector3 | |
| `BORDER` | Struct | With a `BACKGROUND` fallback if absent |
| `ALPHA` | FLOAT | `1.0` throughout the corpus |
| `CONTROLS` | List | Stored raw for later tag lookup. Nothing is instantiated from it here. |

Fifteen paths are carried by all 91 files: `BORDER` with its `CORNER`, `EDGE`, `FILL`, `DIMENSION` and `FILLSTYLE`; `CONTROLS`; `CONTROLTYPE`; `EXTENT` with its four members; `Obj_Locked`; and `TAG`.

### `CONTROLTYPE` decides nothing except in a listbox item template

Given the architecture above, the field has one job and it is a narrow one. The only place it is read and dispatched on is the `PROTOITEM` sub-struct, the template a listbox stamps out for its repeated rows, where the file genuinely does choose a type because there is no compile-time member to fix it:

| Value | Produces |
|---|---|
| `4` | Label |
| `5` | Label with highlight |
| `6` | Button |
| `7` | Toggle button |
| `8` | Slider |

**Anything else produces nothing at all, silently.** `0` through `3` and `9` upward fall through to a default case that creates no control, raises no error and leaves the prototype as it was. A listbox with a bad `PROTOITEM` type is an empty listbox, not a broken one.

Elsewhere the value is inert. A `SCROLLBAR` sub-struct is loaded into a member whose type is already fixed, so nothing branches on the value there, which is consistent with what the files show: `9` occurs at `CONTROLS[]/SCROLLBAR/CONTROLTYPE` and at no other path in any file.

Across the corpus the attested values are `2` at the panel root, `4` through `8`, `10` and `11` in the control list, `4` through `7` on `PROTOITEM`, and `9` on `SCROLLBAR`. `0`, `1` and `3` occur nowhere.

### Field results

**`ALIGNMENT` is a two-axis bitfield, not an enumeration.** Every value in the corpus -- `9`, `10`, `12`, `17`, `18`, `20`, `34` -- decomposes into exactly one horizontal bit from `{1, 2, 4}` combined with exactly one vertical bit from `{8, 16, 32}`, and the binary separately defines horizontal-only and vertical-only alignment setters. The load site forwards the value whole, so *(provenance: **inferred**)* the split is read from the value space and the setters rather than traced through a consumer. Defaults differ by control: images default to `0x12`, text to `9`.

**`ROTATESTYLE` is a four-way enum that only applies when `ROTATE` is absent.** If the struct carries a `ROTATE` float, the literal angle wins and `ROTATESTYLE` is never read at all. When it is read: `0`, `1`, `2` and `3` give 0, 90, 180 and 270 degrees, and anything else leaves the rotation at whatever `ROTATE` defaulted to. The corpus holds `0` everywhere it occurs, so the enum is attested from the code rather than the data.

**`FLIPSTYLE` is bitfield-shaped by construction.** It is masked into a dedicated four-bit slot of the image's flag word at load time, which is true regardless of what retail happens to write, and retail writes `0`.

**`DRAWSTYLE`** is read and forwarded whole with no masking at the read site, and is `0` in every file, so nothing here distinguishes an enum from a bitfield.

**`Obj_ParentID` is real parent-child wiring.** The base control loader reads it as an `INT` defaulting to `-1`, and where it is not `-1` it resolves another control in the same panel by numeric `ID` and attaches the two as parent and child. The `-1` is an equality sentinel in the [usual sense](../sentinels.md), tested by signed comparison. It occurs in 83 of the 91 files.

> [!IMPORTANT]
> **`Obj_Locked`, `Obj_Parent` and `Obj_Layer` are toolset bookkeeping, on the strong evidence rather than the weak one**
> A whole-binary search finds `Obj_ParentID` and none of the other three. The engine's GFF readers take a field name as a literal string, so a label that appears nowhere in the executable cannot be handed to a reader on any path. This is the strong form described under [the standard of evidence](../../internals/unread_fields.md#the-standard-of-evidence): not "no reader was found" but "no reader can exist".
>
> `Obj_Locked` is on every one of the 91 files, which is worth saying because universality invites the opposite conclusion. It is what the toolset writes every time and what the engine has no name for.

### What the files look like

197 distinct label paths across the 91 files, and the shape is regular.

**Controls nest by named slot, never by list.** A panel holds one flat `CONTROLS` list and no control holds a nested one. Two of the named sub-structs are themselves control-shaped, carrying their own `CONTROLTYPE`, `EXTENT`, `BORDER` and `TAG`: `PROTOITEM` and `SCROLLBAR`. The others -- `TEXT`, `HILIGHT`, `MOVETO`, `PROGRESS`, `THUMB`, and `PROTOITEM`'s own `SELECTED` and `HILIGHTSELECTED` -- carry no `CONTROLTYPE`.

**Every `CONTROLS` element in every file has GFF `struct_id` 0**, so the struct id carries no type information here. Contrast [GIT](git.md), where it discriminates object kinds.

Value sets small enough to be enumerations rather than ranges: `FILLSTYLE` is `0`, `1`, `2`; `BORDER/DIMENSION` is `0`, `1`, `2`, `4`, `6`, `16`, `32`; `PULSING` is `0`, `1`, `2`; `Obj_Locked` is `0` or `1`; and `TEXT/FONT` is one of four resrefs (`dialogfont10x10`, `dialogfont16x16`, `fnt_console`, `fnt_d16x16`). Panel-level `COLOR` takes `(-1, -1, -1)` in some files, which has the shape of a sentinel and is recorded here as a value.

One file carries an empty `CONTROLS` list, which is why every `CONTROLS[]/...` path sits at 90 of 91 or lower.

### Engine Audits & Decompilation

*Read from `CSWGuiPanel::StartLoadFromLayout` at `0x0040a680` in `swkotor.exe`, with the control lookup and the listbox dispatch traced separately. **Provenance: traced**, except `ALIGNMENT`'s bitfield split, which is marked inferred above. Corpus figures are **measured** over the population named at the top.*

| Pipeline Event | Engine Behaviour |
|---|---|
| **Panel load** | Reads extent, colour, border or background, and alpha, then stores the `CONTROLS` list without walking it. |
| **Control lookup** | `CSWGuiControl::Load` (`0x00418840`) scans the stored list for an element whose `TAG` matches a requested string and hands it to the caller's own loader. The requested string is a literal in the panel class. |
| **Per-panel classes** | Every screen class in the client reaches the control initialiser, each with its own hardcoded set of tags and its own pre-typed members. This is why there is no shared read set. |
| **Listbox item template** | `CSWGuiListBox::LoadProtoItem` (`0x0041d3e0`) is the sole `CONTROLTYPE` dispatch, with the default case creating nothing. |
| **Scrollbar** | `CSWGuiListBox::Load` (`0x0041d5b0`) loads the scrollbar into an already-typed member, so no dispatch occurs on that path. |
| **Extent** | `CSWGuiExtent::Load` (`0x00409dc0`) stores four plain integers. Whether a later render stage rescales them for the active resolution is outside what was traced here; the stored value is a literal pixel count rather than a fraction. |
| **Image fields** | `CSWGuiImage::Load` (`0x00416196`) is where `DRAWSTYLE`, `FLIPSTYLE`, `ROTATESTYLE` and the `ROTATE` precedence live. |

### Implemented Linter Rules (Rakata-Lint)

None yet. No rule currently reads this format.

---
