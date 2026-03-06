# Resource System & Resolution

Engine-native evidence for resource resolution behavior.
All evidence from `swkotor.exe` (K1 GOG build) via Ghidra decompilation.

### TXI Sidecar Lookup (2026-02-15)

**Functions**: `CAurTextureBasic::Init` (`0x00422af0`), `Gob::EnableRenderBumpedOut` (`0x00448130`), `Material::Init` (`0x0047b110`), `AurResGet` (`0x0044c740`), `internal_AurResGet` (`0x0044c680`)

TXI sidecar lookup is performed via `AurResGet(name, ".txi", ..., true)` across all three consumer paths (texture init, bump/texture attribute, material init). `AurResGet` forwards `(filename, extension)` into the global `aurGetResource` callback; no selected texture-source handle is passed through the API.

**Rust Impact**: Supports independent sidecar lookup model keyed by resref+type, not archive-instance coupling. Fixed independent-global TXI lookup behavior confirmed for resolver parity.

### Key/BIF Resolution Order (2026-02-15)

**Functions**: `CExoResMan::GetKeyEntryFromTable` (`0x004071a0`), `CExoResMan::GetKeyEntry` (`0x00407230`), `CExoKeyTable::FindKey` (`0x0040ec50`), `CExoKeyTable::AddKey` (`0x0040e990`)

- Key lookup iterates tables in fixed precedence and returns on first `FindKey` match.
- `AddKey` checks for duplicates and logs ignore behavior; existing entry remains authoritative.
- Canonical table-family order: `resource_directory -> erf(pass=1) -> rim -> erf(pass=2) -> fixed`, first match wins.

**Rust Impact**: Supports `override > composite > key/bif` resolver mapping. Duplicate-key ignore semantics confirmed for KEY/BIF parity tests.

### Module Loading (2026-02-15)

**Function**: `CExoResMan::AsyncLoad` (`0x004094a0`)

Module load path checks `MODULES:<root>.mod` (MOD) and falls back to `<root>_s.rim` when MOD is absent; `_a.rim`/`_adx.rim` probes also appear in this flow.

**Rust Impact**: Implemented in `CompositeModule`: `_a.rim` replaces `.rim`, `_adx.rim` is fallback when `_a.rim` is absent, plus `.mod`/`_s.rim` fallback policy.

