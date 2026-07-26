# NFO Format (Save Metadata Block)

**Description**: The savenfo (`savenfo.res`) file is a save's load-menu metadata block (type `NFO `). It sits loose in the [save folder](index.md) so the load screen can show a name, area, play time, and portraits for every slot without opening `SAVEGAME.sav`, an archive that grows with every module you visit. The engine builds it field by field at save time.

### At a Glance
| Property | Value |
|---|---|
| **Filename** | `savenfo.res` |
| **Magic Signature** | `NFO ` / `V3.2` |
| **Type** | Save Metadata Block |
| **Rust Reference** | Handled by `rakata-save` (mid-refactor). |

### Data Model Structure

A flat GFF of scalar fields, no lists (autosaves add one nested struct). The **Save type** column marks which write path emits each field: `both`, `manual` (manual saves and quicksaves), or `autosave`.

| Field | Type | Meaning | Save type |
|---|---|---|---|
| `SAVEGAMENAME` | CExoString | Display name of the save. | manual |
| `AREANAME` | CExoString | Localized display name of the current area. | both |
| `LASTMODULE` | CExoString | Resref of the module the engine restores first. | both |
| `TIMEPLAYED` | DWORD | Running play time, in seconds. | both |
| `CHEATUSED` | BYTE | Cheat flag; mirrors the party table's cheat state. | both |
| `GAMEPLAYHINT` | BYTE | Loading-screen hint state. | both |
| `STORYHINT` | BYTE | Loading-screen hint state. | both |
| `LIVE1` .. `LIVE6` | CExoString | Downloadable-content slot names (six); empty on a vanilla PC install. | manual |
| `LIVECONTENT` | BYTE | Bitmask of which of the six `LIVE%d` slots are installed; `0` when none. | manual |
| `PORTRAIT0` .. `PORTRAITN` | CResRef | One portrait resref per active party member. | both |
| `PCAUTOSAVE` | BYTE | Always `1`; its presence marks the file as an autosave. | autosave |
| `REBOOTAUTOSAVE` | BYTE | Read by the load menu's slot parser, but no write site exists anywhere in this build; see the note below. | none (dead on PC) |
| `SCREENSHOT` | CExoString | Loading-screen resref (`load_<module>`) used as the slot preview, in place of a `Screen.tga`. | autosave |
| `AUTOSAVEPARAMS` | Struct | Pending move-to-module state (movie/sound cues, world-time, arrival waypoint, status summary). | autosave |

### Engine Audits & Decompilation

*(Documented from Ghidra decompilation of `swkotor.exe` (K1 GOG build). Manual-save writer: `CServerExoAppInternal::StallEventSaveGame` at `0x004b3110`. The autosave variant is written by `CServerExoAppInternal::DoPCAutosave` at `0x004b8300`.)*

> [!NOTE]
> **savenfo quirks.**
> - `CHEATUSED` is not tracked here independently. The engine writes the same cheat flag the party table serializes, so the menu shows the right state without opening the party table.
> - `PORTRAIT0`, `PORTRAIT1`, ... is a **numbered field series**, not a GFF list: one field per active member, suffixed by index.
> - **Downloadable ("live") content always leaves a footprint.** The manual/quicksave path writes all six `LIVE1`-`LIVE6` name fields plus the `LIVECONTENT` bitmask unconditionally, whether or not content is installed. This is the Xbox Live download mechanism (`LIVE%d` aliases resolving to `RIMSXBOX\live%d` RIMs). A vanilla PC install has nothing aliased in, so a real quicksave carries all six `LIVE%d` as empty strings and `LIVECONTENT = 0` (verified against a K1 GOG save). The Yavin Station DLC on PC is not delivered through this path.
> - `REBOOTAUTOSAVE` is read unconditionally by the slot parser and folded into the same bit-field as `PCAUTOSAVE`, but no code path in this build ever writes it -- `DoPCAutosave` only sets `PCAUTOSAVE`. The read path is live regardless: the save-list preview code checks this bit together with `PCAUTOSAVE` when it decides where a slot's screenshot comes from, so `REBOOTAUTOSAVE` just stays permanently `0`. See the [Save Game Deep Dive](../../internals/save_deep_dive.md#save-types-manual-quicksave-and-autosave) for what the field likely inherits from.
> - This is the one file read straight from the slot for the load menu, and `LASTMODULE` is what selects the first module to restore.

> [!IMPORTANT]
> **Two write paths, two field sets.** `savenfo` comes from `StallEventSaveGame` (manual saves and quicksaves) or `DoPCAutosave` (autosaves); the **Save type** column above marks which fields each produces. `PCAUTOSAVE` is the reliable discriminator. Autosaves also differ at the folder level (a loose `pifo.ifo`, no `Screen.tga`); the [Save Game Deep Dive](../../internals/save_deep_dive.md#save-types-manual-quicksave-and-autosave) covers why.

### Implemented Linter Rules (Rakata-Lint)

None yet. Documented here ahead of any dedicated `rakata-lint` rules.
