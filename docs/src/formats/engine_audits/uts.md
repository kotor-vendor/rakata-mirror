# UTS — Sound Object (2026-02-21)

**Functions**: `CSWSSoundObject::Load` (`0x005c9040`), `Save` (`0x005c86d0`), `LoadFromTemplate` (`0x005c94e0`), `CSWSArea::LoadSounds` (`0x00505560`)

#### Engine Fields (24 scalar + Sounds list)

| Field | GFF Type | Default |
|-------|----------|---------|
| Tag | CExoString | current |
| Active, Positional, Looping | BYTE | current |
| Volume, VolumeVrtn, Times | BYTE | current |
| PitchVariation | FLOAT | current |
| Hours | DWORD | current |
| GeneratedType | DWORD (→ byte truncation) | current |
| Interval, IntervalVrtn | DWORD | current |
| MinDistance, MaxDistance | FLOAT | current |
| Continuous, Random | BYTE | current |
| FixedVariance | FLOAT | current |
| RandomPosition | BYTE | current |
| RandomRangeX, RandomRangeY | FLOAT | current |
| XPosition, YPosition, ZPosition | FLOAT | `0.0` |

**Sounds list**: Each element reads `Sound` (CResRef); only added if field actually existed (success flag check).

#### Behavioral Findings

- **Defaults**: Uses constructor-initialized member values, not hardcoded literals (unlike UTW).
- **GeneratedType truncation**: Read as DWORD, stored as `*(char*)&generated_type` — only low byte meaningful. Save writes back as `(uint)(byte)`.
- **All fields unconditional** (no gating patterns like UTW's map notes).
- **Area-level LoadSounds**: Template path reads `TemplateResRef` + `GeneratedType` + X/Y/Z from GIT.

#### Rust Model Assessment

**Mostly superset-correct, 1 gap.** `FixedVariance` (FLOAT) is engine-read but not typed — passes through via `source_root`. `GeneratedType` is GIT-context, also passes through.

**Not read by engine**: `TemplateResRef`, `LocName`, `Comment`, `Elevation`, `Priority`, `PaletteID`.

#### Linter Rules

1. `FixedVariance` should be validated as FLOAT
2. `Volume` BYTE range 0–127
3. `Sounds` list should have ≥1 entry for functional emitter
4. Each `Sound` ResRef should resolve to valid audio resource
5. `GeneratedType` DWORD only uses low byte — values >255 silently truncated

---

