<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | **NOT EXAMINED** | the page does not say | [1] |
| `LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [2] |
| `Active` | BYTE | **NOT EXAMINED** | keeps `1` | [3] |
| `Reset` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `ResetTime` | INT | **NOT EXAMINED** | keeps `60` | [2] |
| `Respawns` | INT | **NOT EXAMINED** | keeps `0` | [2] |
| `SpawnOption` | INT | **NOT EXAMINED** | keeps `0` | [2] |
| `MaxCreatures` | INT | **NOT EXAMINED** | keeps `8` | [2] |
| `RecCreatures` | INT | **NOT EXAMINED** | keeps `2` | [2] |
| `PlayerOnly` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `Faction` | DWORD | **NOT EXAMINED** | keeps `1` | [2] |
| `DifficultyIndex` | INT | **NOT EXAMINED** | the page does not say | [4] |
| `Difficulty` | INT | **NOT EXAMINED** | the page does not say | [4] |
| `XPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [5] |
| `YPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [5] |
| `ZPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [5] |
| `OnEntered` | CResRef | **NOT EXAMINED** | keeps `""` | [6] |
| `OnExit` | CResRef | **NOT EXAMINED** | keeps `""` | [6] |
| `OnHeartbeat` | CResRef | **NOT EXAMINED** | keeps `""` | [6] |
| `OnExhausted` | CResRef | **NOT EXAMINED** | keeps `""` | [6] |
| `OnUserDefined` | CResRef | **NOT EXAMINED** | keeps `""` | [6] |
| `NumberSpawned` | INT | **NOT EXAMINED** | keeps `0` | [7] |
| `HeartbeatDay` | DWORD | **NOT EXAMINED** | keeps `0` | [7] |
| `HeartbeatTime` | DWORD | **NOT EXAMINED** | keeps `0` | [7] |
| `LastSpawnDay` | DWORD | **NOT EXAMINED** | keeps `0` | [7] |
| `LastSpawnTime` | DWORD | **NOT EXAMINED** | keeps `0` | [7] |
| `LastEntered` | DWORD | **NOT EXAMINED** | keeps `2130706432` | [8] |
| `LastLeft` | DWORD | **NOT EXAMINED** | keeps `2130706432` | [8] |
| `Started` | BYTE | **NOT EXAMINED** | keeps `0` | [9] |
| `Exhausted` | BYTE | **NOT EXAMINED** | keeps `0` | [9] |
| `CurrentSpawns` | INT | **NOT EXAMINED** | keeps `0` | [7] |
| `CustomScriptId` | INT | **NOT EXAMINED** | whatever the memory held | [10] |
| `AreaListMaxSize` | INT | **NOT EXAMINED** | keeps `16` | [7] |
| `SpawnPoolActive` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [11] |
| `AreaPoints` | FLOAT | **NOT EXAMINED** | whatever the memory held | [10] |
| `Geometry` | List | **NOT EXAMINED** | not one constant | [12] |
| `Geometry.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Geometry.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Geometry.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `CreatureList` | List | **NOT EXAMINED** | not one constant | [13] |
| `CreatureList.ResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `CreatureList.CR` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `CreatureList.SingleSpawn` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnPointList` | List | **NOT EXAMINED** | not one constant | [13] |
| `SpawnPointList.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnPointList.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnPointList.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnPointList.Orientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaList` | List | **NOT EXAMINED** | not one constant | [13] |
| `AreaList.AreaObject` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnList` | List | **NOT EXAMINED** | not one constant | [13] |
| `SpawnList.SpawnResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SpawnList.SpawnCR` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. ute.md: Tag is not among the fields the constructor table names, and the page's carry-over statement covers the scalars it tabulates rather than this one
2. ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held
3. ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Active is the one boolean on this struct that constructs to nonzero
4. ute.md: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one
5. ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it
6. ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref
7. ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on
8. ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0
9. ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false
10. ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value
11. ute.md: SpawnPoolActive is a float, confirmed against both the struct layout and the ReadFieldFLOAT call, not the integer its neighbours suggest
12. ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built
13. ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter
