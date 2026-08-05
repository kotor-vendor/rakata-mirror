<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `Active` | BYTE | reads it | keeps `1` | [1] |
| `Positional` | BYTE | reads it | keeps `1` | [1] |
| `Looping` | BYTE | reads it | keeps `0` | [1] |
| `Volume` | BYTE | reads it | keeps `127` | [1] |
| `VolumeVrtn` | BYTE | reads it | keeps `0` | [1] |
| `Times` | BYTE | reads it | keeps `3` | [1] |
| `PitchVariation` | FLOAT | reads it | keeps `0.0` | [1] |
| `Hours` | DWORD | reads it | keeps `0` | [1] |
| `GeneratedType` | DWORD | reads it | keeps `0` | [1] |
| `Interval` | DWORD | reads it | keeps `0` | [1] |
| `IntervalVrtn` | DWORD | reads it | keeps `0` | [1] |
| `MinDistance` | FLOAT | reads it | keeps `10.0` | [1] |
| `MaxDistance` | FLOAT | reads it | keeps `20.0` | [1] |
| `Continuous` | BYTE | reads it | keeps `0` | [1] |
| `Random` | BYTE | reads it | keeps `0` | [1] |
| `FixedVariance` | FLOAT | reads it | keeps `1.0` | [1] |
| `RandomPosition` | BYTE | reads it | keeps `0` | [1] |
| `RandomRangeX` | FLOAT | reads it | keeps `0.0` | [1] |
| `RandomRangeY` | FLOAT | reads it | keeps `0.0` | [1] |
| `XPosition` | FLOAT | reads it | stamps `0.0` | [2] |
| `YPosition` | FLOAT | reads it | stamps `0.0` | [2] |
| `ZPosition` | FLOAT | reads it | stamps `0.0` | [2] |
| `Sounds` | List | reads it | **NOT EXAMINED** |  |
| `Sounds.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `LocName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `Elevation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Priority` | BYTE | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds
2. uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value
