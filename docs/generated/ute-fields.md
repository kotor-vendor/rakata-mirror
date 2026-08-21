<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | the page does not say; we substitute `""` \[1\] |
| `LocalizedName` | CExoLocString | keeps `empty` \[2\] |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Active` | BYTE | keeps `1` \[3\] |
| `Reset` | BYTE | keeps `0` \[2\] |
| `ResetTime` | INT | keeps `60` \[2\] |
| `Respawns` | INT | keeps `0` \[2\] |
| `SpawnOption` | INT | keeps `0` \[2\] |
| `MaxCreatures` | INT | keeps `8` \[2\] |
| `RecCreatures` | INT | keeps `2` \[2\] |
| `PlayerOnly` | BYTE | keeps `0` \[2\] |
| `Faction` | DWORD | keeps `1` \[2\] |
| `DifficultyIndex` | INT | the page does not say; we substitute `0` \[4\] |
| `Difficulty` | INT | the page does not say; we substitute `0` \[4\] |
| `XPosition` | FLOAT | keeps `0.0` \[5\] |
| `YPosition` | FLOAT | keeps `0.0` \[5\] |
| `ZPosition` | FLOAT | keeps `0.0` \[5\] |
| `OnEntered` | CResRef | keeps `""` \[6\] |
| `OnExit` | CResRef | keeps `""` \[6\] |
| `OnHeartbeat` | CResRef | keeps `""` \[6\] |
| `OnExhausted` | CResRef | keeps `""` \[6\] |
| `OnUserDefined` | CResRef | keeps `""` \[6\] |
| `NumberSpawned` | INT | keeps `0` \[7\] |
| `HeartbeatDay` | DWORD | keeps `0` \[7\] |
| `HeartbeatTime` | DWORD | keeps `0` \[7\] |
| `LastSpawnDay` | DWORD | keeps `0` \[7\] |
| `LastSpawnTime` | DWORD | keeps `0` \[7\] |
| `LastEntered` | DWORD | keeps `2130706432` \[8\] |
| `LastLeft` | DWORD | keeps `2130706432` \[8\] |
| `Started` | BYTE | keeps `0` \[9\] |
| `Exhausted` | BYTE | keeps `0` \[9\] |
| `CurrentSpawns` | INT | keeps `0` \[7\] |
| `CustomScriptId` | INT | whatever the memory held; we substitute `0` \[10\] |
| `AreaListMaxSize` | INT | keeps `16` \[7\] |
| `SpawnPoolActive` | FLOAT | keeps `0.0` \[11\] |
| `AreaPoints` | FLOAT | whatever the memory held; we substitute `0.0` \[10\] |
| `CreatureList` | List | not one constant \[12\] |
| `CreatureList.ResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `CreatureList.CR` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `CreatureList.SingleSpawn` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Geometry` | List | not one constant \[13\] |
| `Geometry.X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry.Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry.Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList` | List | not one constant \[12\] |
| `SpawnPointList.X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList.Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList.Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList.Orientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `AreaList` | List | not one constant \[12\] |
| `AreaList.AreaObject` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SpawnList` | List | not one constant \[12\] |
| `SpawnList.SpawnResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `SpawnList.SpawnCR` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [ute.md](ute.md#absent-field-defaults): Tag is not among the fields the constructor table names, and the page's carry-over statement covers the scalars it tabulates rather than this one
2. [ute.md](ute.md): every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held
3. [ute.md](ute.md): every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Active is the one boolean on this struct that constructs to nonzero
4. [ute.md](ute.md#absent-field-defaults): shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one
5. [ute.md](ute.md): each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it
6. [ute.md](ute.md): the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref
7. [ute.md](ute.md): the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on
8. [ute.md](ute.md): LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0
9. [ute.md](ute.md): every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false
10. [ute.md](ute.md): the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value
11. [ute.md](ute.md): SpawnPoolActive is a float, confirmed against both the struct layout and the ReadFieldFLOAT call, not the integer its neighbours suggest
12. [ute.md](ute.md): each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter
13. [ute.md](ute.md): the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built
