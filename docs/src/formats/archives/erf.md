# ERF (Encapsulated Resource File)

ERFs are the heavy lifters for standard game modules (`.mod`) and save game architectures (`.sav`). Unlike BIFs, which rely entirely on an external KEY file to resolve their resource identities, ERFs are completely self-contained entities that carry their own internal file tables, localized descriptions, and asset payloads.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.erf`, `.mod`, `.hak`, `.sav` |
| **Magic Signatures** | `ERF `, `MOD `, `HAK `, `SAV ` (version `V1.0`) |
| **Type** | Self-Contained Archive |
| **Rust Reference** | [View `rakata_formats::Erf` in Rustdocs](/rakata/api/rakata_formats/erf/) |

## Data Model Structure

ERF files share the same structural responsibility as `RIM` files: both act as self-contained module wrappers. Rakata hides that difference at the *module* level rather than the archive level.

- **Reading one archive:** `rakata_formats::erf::ErfIndex` parses the header and entry tables once and reads entry bytes on demand, so opening a large archive costs table parsing rather than its full size. `RimIndex` is the RIM equivalent. They stay separate types because their tables genuinely differ.
- **Reading a module:** `rakata_extract::CompositeModule` is what makes the container invisible. It merges a module's `.rim`, `_s.rim`, `_dlg.erf` and `.mod` parts behind one lookup, so callers ask for a resource by name and type and never name the archive it came from.

## Engine Audits & Decompilation

The following information documents the KOTOR engine's exact load sequence and field requirements for genuine `.erf` capsule variants. All behavior was mapped natively from `swkotor.exe` during clean-room reverse engineering.

#### Capsule Header Initialization (`CExoEncapsulatedFile::LoadHeader`)
*Mapped from `0x0040e1f0`.*

| Action | Engine Behavior |
|---|---|
| **Signature Check** | Explicitly validates the header against exactly matching `ERF `, `MOD `, or `HAK ` signatures, paired with the mandatory `V1.0` version string. |
| **Unchecked Saves** | The engine completely lacks a validation branch for `.sav` files. If a file is loaded as a Save Game (param flag 1), the engine falls through the validation tree and explicitly mandates the file use the `MOD ` magic string natively. An ERF file with `SAV ` magic will physically crash or reject here! |
| **Header Truncation** | The loader explicitly pulls the entire 160-byte header into scope (`CExoFile::Read(..., 0xa0)`), but only evaluates offsets `0x00` through `0x1C`. Offset `0x18` (Key List) and anything beyond `0x1C` is entirely ignored during initialization. |

> [!TIP]
> **The 116-Byte "Dead Zone"**
> The giant block of bytes stretching from physical offsets `0x2C` down to `0xA0` inside the 160-byte header is formally loaded into the engine's active memory stack... and then completely discarded immediately. It is totally inert data containing old Bioware build metadata.
