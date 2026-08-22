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
| `Active` | BYTE | keeps `1` |
| `Continuous` | BYTE | keeps `0` |
| `Looping` | BYTE | keeps `0` |
| `Positional` | BYTE | keeps `1` |
| `RandomPosition` | BYTE | keeps `0` |
| `Random` | BYTE | keeps `0` |
| `Elevation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `MaxDistance` | FLOAT | keeps `20.0` |
| `MinDistance` | FLOAT | keeps `10.0` |
| `RandomRangeX` | FLOAT | keeps `0.0` |
| `RandomRangeY` | FLOAT | keeps `0.0` |
| `Interval` | DWORD | keeps `0` |
| `IntervalVrtn` | DWORD | keeps `0` |
| `PitchVariation` | FLOAT | keeps `0.0` |
| `Priority` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Volume` | BYTE | keeps `127` |
| `VolumeVrtn` | BYTE | keeps `0` |
| `Hours` | DWORD | keeps `0` |
| `Times` | BYTE | keeps `3` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `FixedVariance` | FLOAT | keeps `1.0` |
| `GeneratedType` | DWORD | keeps `0` |
| `Sounds` | List | **NOT EXAMINED**; we substitute `container` |
| `Sounds[].Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `XPosition` | FLOAT | stamps `0.0` |
| `YPosition` | FLOAT | stamps `0.0` |
| `ZPosition` | FLOAT | stamps `0.0` |

