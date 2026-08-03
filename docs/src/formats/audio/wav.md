# WAV (Waveform Audio)

While standard RIFF WAV files are supported, KOTOR utilizes a multi-tiered routing structure to evaluate audio buffers dynamically based on whether the file encapsulates voice-overs (VO), ambient sound effects (SFX), or unmodified bytes.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.wav` |
| **Magic Signature** | `RIFF` |
| **Type** | Streamed / Buffered Audio |
| **Rust Reference** | [View `rakata_formats::Wav` in Rustdocs](/rakata/api/rakata_formats/wav/) |

### File Layout

There is no single layout here. A `.wav` in KotOR is one of three different things wearing the same extension, and which one you have is decided entirely by what the first few bytes look like.

| Variant | Discriminator | Payload starts at |
|---|---|---|
| **Standard RIFF/WAVE** | Begins with `RIFF`, and the declared RIFF size accounts for the whole file | `0x00` -- the file *is* the payload |
| **SFX wrapper** | Begins with the fixed prefix `FF F3 60 C4`, no `RIFF` at `0x00` | `0x1D6` (470), where a normal RIFF/WAVE begins |
| **MP3-in-WAV wrapper** | Begins with `RIFF`, but `riff_size + 8` falls short of the file length | `riff_size + 8`, where raw MP3 data begins |

The two wrapped forms are discriminated differently and it is worth being precise about which is which. The SFX form is caught by its magic, since there is no `RIFF` at the start at all. The MP3 form *does* start with `RIFF` and passes a naive check -- what gives it away is **arithmetic, not a signature**: `riff_size + 8` lands short of the file's end, and the payload starts exactly there. A reader that trusts the `RIFF` tag and stops will hand the wrapper to a decoder and call the actual audio padding.

Every shipping example declares a `riff_size` of 50, putting the payload at byte 58, and it is tempting to treat 58 as the rule. It is not: the engine computes the offset rather than assuming it, so a wrapper of any other size resolves correctly for the engine and wrongly for a reader that hardcoded the observed value.

> [!NOTE]
> **The 470-byte SFX prefix is opaque to us**
> We match `FF F3 60 C4` as a fixed signature and skip 470 bytes to reach the RIFF payload. What the intervening bytes hold has not been traced, and nothing here should be read as a claim that they are inert -- only that the engine's own path skips them the same way.

> [!NOTE]
> **Scope of the Rust implementation**
> `rakata-formats` handles the container tier only: identifying which of the three wrappers a file uses, and getting to the payload inside it. Sample decoding is not its job, which mirrors the engine, where the executable routes to Miles Sound System and performs almost no chunk parsing of its own.

### Engine Audits & Decompilation

The following documents the engine's exact load sequence for audio formats mapped from `swkotor.exe`.

*(Decompilation logic for this section was audited and verified via native Ghidra pipeline against `swkotor.exe`, explicitly pulling from `CExoSoundInternal::LoadSoundProvider` at `0x005d9140`.)*

| Pipeline Event | Ghidra Provenance & Engine Behavior |
|---|---|
| **Standard Audio (`WAV`)** | If the payload begins with the exact `"RIFF"` 4-byte signature and evaluates dynamically as a non-MP3 track, the parser initiates at offset `0` and transmits the contiguous buffer to the Miles Sound System without execution modification. |
| **Ambient Audio (`SFX`)** | When evaluated as an SFX structure, the `"RIFF"` signature is deliberately absent from offset `0`. The engine interprets a custom proprietary configuration prefix that displaces the standard `"RIFF"` block exactly 470 bytes into the payload buffer (`+0x01d6`). The execution structure calculates `size = file_size - 0x1d6` and strictly extracts the resulting sub-segment. |
| **Voice Audio (`VO`)** | For streaming voice-over tracks, the `.wav` wrapper successfully begins with a `"RIFF"` tag. However, structural logic asserting `riff_size + 8 < file_size` effectively succeeds. The memory engine immediately seeks to byte offset `riff_size + 8` and subsequently pipes the remaining data exclusively as a literal `.mp3` stream. |
| **Delegation Hand-off** | The main executable natively acts as a dispatch router, executing almost zero internal chunk structural parsing routines. Total specialization for deep RIFF chunk deserialization is deferred unconditionally to the external Miles Sound System layer. |

---
