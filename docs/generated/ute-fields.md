<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | the page does not say; we substitute `""` |
| `LocalizedName` | CExoLocString | keeps `empty` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Active` | BYTE | keeps `1` |
| `Reset` | BYTE | keeps `0` |
| `ResetTime` | INT | keeps `60` |
| `Respawns` | INT | keeps `0` |
| `SpawnOption` | INT | keeps `0` |
| `MaxCreatures` | INT | keeps `8` |
| `RecCreatures` | INT | keeps `2` |
| `PlayerOnly` | BYTE | keeps `0` |
| `Faction` | DWORD | keeps `1` |
| `DifficultyIndex` | INT | the page does not say; we substitute `0` |
| `Difficulty` | INT | the page does not say; we substitute `0` |
| `XPosition` | FLOAT | keeps `0.0` |
| `YPosition` | FLOAT | keeps `0.0` |
| `ZPosition` | FLOAT | keeps `0.0` |
| `OnEntered` | CResRef | keeps `""` |
| `OnExit` | CResRef | keeps `""` |
| `OnHeartbeat` | CResRef | keeps `""` |
| `OnExhausted` | CResRef | keeps `""` |
| `OnUserDefined` | CResRef | keeps `""` |
| `NumberSpawned` | INT | keeps `0` |
| `HeartbeatDay` | DWORD | keeps `0` |
| `HeartbeatTime` | DWORD | keeps `0` |
| `LastSpawnDay` | DWORD | keeps `0` |
| `LastSpawnTime` | DWORD | keeps `0` |
| `LastEntered` | DWORD | keeps `2130706432` |
| `LastLeft` | DWORD | keeps `2130706432` |
| `Started` | BYTE | keeps `0` |
| `Exhausted` | BYTE | keeps `0` |
| `CurrentSpawns` | INT | keeps `0` |
| `CustomScriptId` | INT | whatever the memory held; we substitute `0` |
| `AreaListMaxSize` | INT | keeps `16` |
| `SpawnPoolActive` | FLOAT | keeps `0.0` |
| `AreaPoints` | FLOAT | whatever the memory held; we substitute `0.0` |
| `CreatureList` | List | not one constant; we substitute `container` |
| `CreatureList[].ResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `CreatureList[].CR` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `CreatureList[].SingleSpawn` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Geometry` | List | not one constant; we substitute `container` |
| `Geometry[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Geometry[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList` | List | not one constant; we substitute `container` |
| `SpawnPointList[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SpawnPointList[].Orientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `AreaList` | List | not one constant; we substitute `container` |
| `AreaList[].AreaObject` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SpawnList` | List | not one constant; we substitute `container` |
| `SpawnList[].SpawnResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `SpawnList[].SpawnCR` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |

