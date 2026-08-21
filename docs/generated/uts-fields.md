<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `LocName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Active` | BYTE | keeps `1` \[1\] |
| `Continuous` | BYTE | keeps `0` \[1\] |
| `Looping` | BYTE | keeps `0` \[1\] |
| `Positional` | BYTE | keeps `1` \[1\] |
| `RandomPosition` | BYTE | keeps `0` \[1\] |
| `Random` | BYTE | keeps `0` \[1\] |
| `Elevation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `MaxDistance` | FLOAT | keeps `20.0` \[1\] |
| `MinDistance` | FLOAT | keeps `10.0` \[1\] |
| `RandomRangeX` | FLOAT | keeps `0.0` \[1\] |
| `RandomRangeY` | FLOAT | keeps `0.0` \[1\] |
| `Interval` | DWORD | keeps `0` \[1\] |
| `IntervalVrtn` | DWORD | keeps `0` \[1\] |
| `PitchVariation` | FLOAT | keeps `0.0` \[1\] |
| `Priority` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Volume` | BYTE | keeps `127` \[1\] |
| `VolumeVrtn` | BYTE | keeps `0` \[1\] |
| `Hours` | DWORD | keeps `0` \[1\] |
| `Times` | BYTE | keeps `3` \[1\] |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `FixedVariance` | FLOAT | keeps `1.0` \[1\] |
| `GeneratedType` | DWORD | keeps `0` \[1\] |
| `Sounds` | List | **NOT EXAMINED** |
| `Sounds.Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `XPosition` | FLOAT | stamps `0.0` \[2\] |
| `YPosition` | FLOAT | stamps `0.0` \[2\] |
| `ZPosition` | FLOAT | stamps `0.0` \[2\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [uts.md](uts.md): the sound loader has no literal fallbacks; every playback scalar keeps what a freshly constructed sound holds
2. [uts.md](uts.md): XPosition, YPosition and ZPosition are the one trio in Load that falls back to a fixed literal of 0.0 each rather than the constructor's carried-over value
