# Resource System & Resolution

The Odyssey Engine's resource resolution dictates exactly how the game searches for files when it needs to render a texture, load a module, or mount a script -- including the exact precedence logic when multiple mods attempt to overwrite the same asset.

---

## TXI Sidecar Lookup 

Texture Extensions (TXIs) are independent ascii text configurations used to override material instructions for specific graphics.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for `TXI` sidecar files mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `AurResGet` at `0x0044c740`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Global Callback** | When the game needs a TXI file, it always routes through a global helper calling `AurResGet(name, ".txi", ..., true)`. Three different rendering systems use this exact same path to hunt for TXIs: `CAurTextureBasic::Init`, `Gob::EnableRenderBumpedOut`, and `Material::Init`. |
| **Total Independence** | Because `AurResGet` only checks the raw filename and the `.txi` extension, it performs a totally fresh, global search through the game's file systems. It does not know or care where the parent texture actually came from (like a specific BIF archive). |

> [!NOTE]
> Because it is entirely independent from the parent texture handle, `swkotor.exe` supports pulling a TXI from the `/override` folder even if the parent texture was sourced natively from a `KEY/BIF` package. Rakata maintains this independent sidecar lookup model natively via the `rakata_extract::resolver::TextureWithTxiResult` logic to guarantee resolver parity.

---

## Key/BIF Resolution Mapping

The engine has a strict hierarchical override order when hunting for identical overlapping resource identifiers across multiple virtual disk mounts.

### Engine Audits & Decompilation

The following documents the engine's exact resource directory search order mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CExoKeyTable::FindKey` at `0x0040ec50`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **First-Match Exit** | When hunting for a file, the key table loops through standard folders in a hardcoded order. The second it finds a matching file name, `FindKey` returns success and completely ignores any duplicates hiding deeper in other archives. |
| **Duplicate Checking** | During startup, the engine's `AddKey` function actually scans for duplicates. If it finds one, it ignores it, permanently locking in the file that had the higher resolution priority. |

> [!TIP]
> **Resolution Priority:** \
> `resource_directory` (Override folder) → `ERF` (Pass 1) → `RIM` → `ERF` (Pass 2) → `Fixed / Archive`

---

## Module Loading Priorities

Modules orchestrate KOTOR's area hubs. They are layered collections of ERF/RIM files functioning as a localized state.

### Composition Loading Precedence

Because KOTOR modules are often fragmented into multiple discrete archive files (e.g., separating rigid layouts from variable area dialog), it uses the following concrete precedence when constructing a single "virtual" module (the order below lists the highest priority target first). 

**1. `<root>_dlg.erf`** (K2 Dialog overrides) \
**2. `<root>_s.rim`** (Supplemental properties) \
**3. `<root>_a.rim`** (Base Area) if present, ELSE `<root>_adx.rim` (Extended Area) if present, ELSE `<root>.rim` (Main/Vanilla) \
**4. `<root>.mod`** (Single-file Mod archive)

> [!TIP]
> **Rust Integration**
> The `rakata-extract` crate natively replicates this exact priority order through the `CompositeModule` struct. When you pass a directory path to `CompositeModule::load_from_directory`, it automatically scans the folder and merges the `_dlg`, `_s`, `_a` / `_adx`, and base `.mod` files together using the engine's strict precedence hierarchy.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for module assemblies mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CExoResMan::AsyncLoad` at `0x004094a0`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Primary MOD Search** | The game natively attempts to load the highest-level package by explicitly targeting the `MODULES:<root>.mod` path first. |
| **RIM Fallback Chains** | If the `.mod` file doesn't exist, the system catches the failure and immediately shifts to look for the `<root>_s.rim` fallback. |
| **Area Extension Probes** | Throughout the module loading process, the engine actively probes for the `<root>_a.rim` and `<root>_adx.rim` extension files to violently merge in the physical area geometry. |
