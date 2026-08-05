<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `Active` | BYTE | reads it | keeps `1` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Positional` | BYTE | reads it | keeps `1` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Looping` | BYTE | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Volume` | BYTE | reads it | keeps `127` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `VolumeVrtn` | BYTE | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Times` | BYTE | reads it | keeps `3` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `PitchVariation` | FLOAT | reads it | keeps `0.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Hours` | DWORD | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `GeneratedType` | DWORD | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Interval` | DWORD | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `IntervalVrtn` | DWORD | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `MinDistance` | FLOAT | reads it | keeps `10.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `MaxDistance` | FLOAT | reads it | keeps `20.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Continuous` | BYTE | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `Random` | BYTE | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `FixedVariance` | FLOAT | reads it | keeps `1.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `RandomPosition` | BYTE | reads it | keeps `0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `RandomRangeX` | FLOAT | reads it | keeps `0.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `RandomRangeY` | FLOAT | reads it | keeps `0.0` | uts.md: the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds |
| `XPosition` | FLOAT | reads it | stamps `0.0` | uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value |
| `YPosition` | FLOAT | reads it | stamps `0.0` | uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value |
| `ZPosition` | FLOAT | reads it | stamps `0.0` | uts.md: XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value |
| `Sounds` | List | reads it | **NOT EXAMINED** |  |
| `Sounds.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `LocName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `Elevation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Priority` | BYTE | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
