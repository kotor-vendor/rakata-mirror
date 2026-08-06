<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Active` | BYTE | **NOT EXAMINED** | keeps `1` | [1] |
| `Positional` | BYTE | **NOT EXAMINED** | keeps `1` | [1] |
| `Looping` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Volume` | BYTE | **NOT EXAMINED** | keeps `127` | [1] |
| `VolumeVrtn` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Times` | BYTE | **NOT EXAMINED** | keeps `3` | [1] |
| `PitchVariation` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [1] |
| `Hours` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `GeneratedType` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `Interval` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `IntervalVrtn` | DWORD | **NOT EXAMINED** | keeps `0` | [1] |
| `MinDistance` | FLOAT | **NOT EXAMINED** | keeps `10.0` | [1] |
| `MaxDistance` | FLOAT | **NOT EXAMINED** | keeps `20.0` | [1] |
| `Continuous` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `Random` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `FixedVariance` | FLOAT | **NOT EXAMINED** | keeps `1.0` | [1] |
| `RandomPosition` | BYTE | **NOT EXAMINED** | keeps `0` | [1] |
| `RandomRangeX` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [1] |
| `RandomRangeY` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [1] |
| `XPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [2] |
| `YPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [2] |
| `ZPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [2] |
| `Sounds` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Sounds.Sound` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `LocName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Elevation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Priority` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds
2. uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value
