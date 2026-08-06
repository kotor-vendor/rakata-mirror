# LYT (Layout File)

LYT files are ASCII configuration arrays that define the spatial 3D placement and orientation of independent room models to construct a complete area map.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.lyt` |
| **Magic Signature** | None |
| **Type** | Plain Text Layout |
| **Rust Reference** | [View `rakata_formats::Lyt` in Rustdocs](/rakata/api/rakata_formats/lyt/) |

### File Structure

Four count-led sections between a `beginlayout` and `donelayout` pair. Each section declares how many entries follow, and the entries are whitespace-separated fields on their own lines. Counted throughout, with no terminator on any run: see [counted, terminated, or neither](../index.md#counted-terminated-or-neither) for why guessing the wrong one is not a graceful failure.

```text
beginlayout
  roomcount <N>
    <room_model> <x> <y> <z>
  trackcount <N>
    <track_model> <x> <y> <z>
  obstaclecount <N>
    <obstacle_model> <x> <y> <z>
  doorhookcount <N>
    <room_name> <door_name> <reserved> <x> <y> <z> <qx> <qy> <qz> <qw>
donelayout
```

| Section | Fields per entry | Meaning |
|---|---|---|
| `roomcount` | model, then `x y z` | A room model and where to place it |
| `trackcount` | model, then `x y z` | Swoop track geometry |
| `obstaclecount` | model, then `x y z` | Swoop obstacle geometry |
| `doorhookcount` | room, door, reserved, `x y z`, then `qx qy qz qw` | Where a door attaches, with a quaternion orientation rather than a bare position |

The doorhook `reserved` field sits third, between the two names and the position, and it is an integer written as `0`. That is its value in every doorhook of every `.lyt` a retail install ships, so a writer emits `0`. It cannot be omitted: the fields are positional and whitespace-separated, so dropping it shifts `x` into its place and the whole entry reads wrong.

The section order is **not** a convention -- the engine's parser walks them sequentially and a file presenting them out of order will not load. Text is Windows-1252.

> [!NOTE]
> **Rakata reads more loosely than the engine does**
> The engine skips everything before `beginlayout`, which is what makes the ubiquitous `#MAXLAYOUT ASCII` preamble harmless. Our parser goes further and ignores any line it does not recognise as a known count section, wherever it appears, so files carrying comments or dependency metadata between sections still parse. That is deliberate tolerance on the read side; anything written back out is canonical.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for Layout configurations mapped from `swkotor.exe`.

*Read from `CLYT::LoadLayout` at `0x005de900` in `swkotor.exe`. **Provenance: derived, not attested.** The rows below have not been separately re-derived, so they sit on the [reverse-engineering queue](../index.md#provenance).*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Newline Bounds** | The parser heavily expects explicit `\r\n` (CRLF) endings. Scanning extracts target strings utilizing `_sscanf("%[^\r\n]", ...)` patterns and frequently relies on blind `+2` byte pointer leaps to manually clear the terminators. |
| **Preamble Skipping** | All file lines existing prior to the `beginlayout` execution marker (such as the ubiquitous `#MAXLAYOUT ASCII` header) are deliberately skipped and ignored. |
| **Sequential Parsing** | The structure mandates a rigid sequential ingestion. Data collections must explicitly appear geographically in the exact order: `roomcount` → `trackcount` → `obstaclecount` → `doorhookcount` → `donelayout`. |

> [!WARNING]
> **Boundary Oversight**
> While the engine systematically verifies `donelayout` boundaries separating the primary collections, the underlying parse loop functionally neglects to verify the final `donelayout` signature upon closing the `doorhooks` segment.

---
