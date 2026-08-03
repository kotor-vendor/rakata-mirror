# TXI (Texture Extensions)

TXI files (or TPC appended arrays) are highly forgiving plain-text metadata blocks applied adjacent to graphical files to enforce custom mipmap, bumpmap, or animation shaders.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.txi` |
| **Magic Signature** | None |
| **Type** | ASCII Configuration Strings |
| **Rust Reference** | [View `rakata_formats::Txi` in Rustdocs](/rakata/api/rakata_formats/txi/) |

### File Structure

One directive per line: a command token, then whatever arguments it takes. There is no header, no terminator, and no required ordering.

```text
<command> <args...>
<command> <args...>
upperleftcoords <count>
  <u> <v> <w>
  ...
lowerrightcoords <count>
  <u> <v> <w>
  ...
```

Two commands break the one-line rule. `upperleftcoords` and `lowerrightcoords` declare a count and are followed by that many coordinate triples on their own lines, which is the only place the format has structure beyond a flat list.

Empty lines are ignored, and command matching is case-insensitive. Text is Windows-1252. Rakata offers two write modes: a policy-normalised one that **lowercases the command token**, and a source-preserving one that keeps whatever casing the input used, for round-tripping someone else's file without editorialising it. Neither mode consults a list of known commands, because there is no such list -- the reader is deliberately a tolerant key-and-arguments parser, matching the engine, which as the audit below records bypasses anything it does not recognise without complaint.

### The recognised vocabulary

Three layers run for every line, in order. A directive matching none of them is silently discarded.

**Texture directives**, matched directly:

| Purpose | Directives |
|---|---|
| Sizing and sampling | `defaultwidth`, `defaultheight`, `downsamplemax`, `downsamplemin`, `mipmap`, `filter`, `maptexelstopixels`, `clamp`, `filerange` |
| Colour and alpha | `gamma`, `alphamean`, `useglobalalpha`, `envmapalpha`, `specularcolor` (three floats) |
| Bump mapping | `isbumpmap` (an **int**, not a bool), `isdiffusebumpmap`, `isspecularbumpmap`, `bumpmapscaling`, `bumpintensity`, `diffusebumpintensity`, `specularbumpintensity` |
| Environment and animation | `cube`, `isenvironmentmapped`, `numx`, `numy`, `temporary` |
| Procedural | `proceduretype` |

**Font directives**, delegated on every line regardless of what already matched: `numchars`, `fontheight`, `baselineheight`, `texturewidth`, `spacingR`, `spacingB`, plus the two coordinate lists.

**Procedural-controller directives**, delegated only once a `proceduretype` line has appeared earlier in the same file. `proceduretype` takes one of eight values -- `water`, `life`, `perlin`, `arturo`, `wave`, `cycle`, `random`, `ringtexdistort` -- each constructing a different controller and destroying any previous one. Which further directives are accepted depends on which controller is active.

> [!IMPORTANT]
> **The coordinate lists have a second terminator nothing documented**
> `upperleftcoords` and `lowerrightcoords` normally take a count and then that many triples. If the token after the command **fails to parse as an integer**, the parser instead reads lines until it meets one whose first word is `endlist`. So a file can legitimately use either form, and a reader that only implements the counted one will consume the rest of the file as coordinates when it meets the other.

> [!TIP]
> **An unknown directive is not an error anywhere in the chain**
> The engine bypasses commands it does not recognise without logging or failing the texture load, as the audit below records. That makes TXI unusually safe to extend and unusually easy to get silently wrong -- a typo'd command name behaves exactly like a command that does nothing, with no diagnostic on either side. The boolean-parsing note further down is the sharpest case of this.

### Data Model Structure

`rakata-formats` inherently pairs TXI payload access alongside its target texture. When querying through `GameVfs`, textures are natively returned as a combined `TextureWithTxiResult` object. This architecture guarantees that the raw graphic bytes and their exact applied TXI rule block are inextricably tracked as a coupled pair throughout the virtual environment.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for TXI text configurations mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CAurTextureBasic::ParseField` at `0x00422390`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Invalid Commands** | **Function:** `CAurTextureBasic::ParseField` (`0x00422390`)<br>Unknown or unsupported TXI commands are safely bypassed. If the parsed string evaluation fails to match an explicit configuration branch, the subroutine immediately exits without throwing any logger alarms or terminating texture load. |
| **Case Agnosticism** | **Function:** `CAurTextureBasic::ParseField` (`0x00422390`)<br>Field matching acts strictly case-insensitive (e.g. `cMgTxi == cmgtxi`). |
| **Line Normalization** | **Function:** `CAurTextureBasic::ParseField` (`0x00422390`)<br>The native internal engine scanner searches exclusively for `LF` (`\n`) bounds. However, if the read targets an active disk file, the underlying standard C `fgets` call automatically handles `CRLF` normalization before handing strings to the regex evaluator. |
| **Boolean Parsing** | **Function:** `Parse_bool` (`0x00463680`)<br>The native `Parse_bool` validation explicitly performs lowercase scans evaluating against exact variants of `"true"`, `"false"`, `"1"`, or `"0"`. |

> [!NOTE]
> **Boolean Parsing Nuance**
> Modding documentation often warns against specific formats or keywords (like `decal`). Decompilation reveals the universal behavior applied to *all* boolean flags:
> - **Missing Space:** Keys merged with their arguments (e.g. `"decal1"`, `"mipmap0"`) silently abort. The `firstword()` extractor pulls the merged string, completely failing the target evaluation list.
> - **Separated Numbers:** Space-separated numbers (e.g. `"decal 1"`) are completely structurally valid. `firstword()` pulls `"decal"` and hands `" 1"` off to `Parse_bool()`. An `sscanf` strips the whitespace and evaluates `"1"` to `true`.
> - **Argument-less Flags:** Passing just a flag (`"decal"`) triggers the branch, but `Parse_bool` physically finds no argument. It fails to match `"true"`, `"false"`, `"1"`, or `"0"`, silently safely leaving the boolean integer *unchanged* from its previous memory allocation.
