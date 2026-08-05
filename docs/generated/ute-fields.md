<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | the page does not say | ute.md: Tag is not among the fields the constructor table names, and the page's carry-over statement covers the scalars it tabulates rather than this one |
| `LocalizedName` | CExoLocString | reads it | keeps `empty` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `Active` | BYTE | reads it | keeps `1` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Active is the one boolean on this struct that constructs to nonzero |
| `Reset` | BYTE | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `ResetTime` | INT | reads it | keeps `60` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `Respawns` | INT | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `SpawnOption` | INT | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `MaxCreatures` | INT | reads it | keeps `8` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `RecCreatures` | INT | reads it | keeps `2` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `PlayerOnly` | BYTE | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `Faction` | DWORD | reads it | keeps `1` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held |
| `DifficultyIndex` | INT | reads it | the page does not say | ute.md: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one |
| `Difficulty` | INT | reads it | the page does not say | ute.md: shares the reader's carry-over idiom, so the value is whatever the constructor left; the page names the constructed value for the fields it tabulates and not for this one |
| `XPosition` | FLOAT | reads it | keeps `0.0` | ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it |
| `YPosition` | FLOAT | reads it | keeps `0.0` | ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it |
| `ZPosition` | FLOAT | reads it | keeps `0.0` | ute.md: each coordinate is read against its own current value and the assembled vector is passed through SetPosition again, so an absent position carries over the origin and is then re-stamped onto it |
| `OnEntered` | CResRef | reads it | keeps `""` | ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref |
| `OnExit` | CResRef | reads it | keeps `""` | ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref |
| `OnHeartbeat` | CResRef | reads it | keeps `""` | ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref |
| `OnExhausted` | CResRef | reads it | keeps `""` | ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref |
| `OnUserDefined` | CResRef | reads it | keeps `""` | ute.md: the five script slots are read in order with the identical carry-over mechanism, all from an empty constructed resref |
| `NumberSpawned` | INT | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `HeartbeatDay` | DWORD | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `HeartbeatTime` | DWORD | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `LastSpawnDay` | DWORD | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `LastSpawnTime` | DWORD | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `LastEntered` | DWORD | reads it | keeps `2130706432` | ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0 |
| `LastLeft` | DWORD | reads it | keeps `2130706432` | ute.md: LastEntered and LastLeft are genuine object references despite sitting beside the calendar integers; the constructor writes 0x7F000000 literally, not 0 |
| `Started` | BYTE | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false |
| `Exhausted` | BYTE | reads it | keeps `0` | ute.md: every scalar the encounter reader reads shares one idiom, the read call's own default-if-absent argument being the field's already-constructed value, so an absent field resolves to whatever a freshly constructed CSWSEncounter held; Started and Exhausted both construct to false |
| `CurrentSpawns` | INT | reads it | keeps `0` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `CustomScriptId` | INT | reads it | whatever the memory held | ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value |
| `AreaListMaxSize` | INT | reads it | keeps `16` | ute.md: the constructor table gives this member's value, and all twelve are absent from every one of the 133 vanilla .ute files, so these constructed defaults are what every shipped encounter runs on |
| `SpawnPoolActive` | FLOAT | reads it | keeps `0.0` | ute.md: SpawnPoolActive is a float, confirmed against both the struct layout and the ReadFieldFLOAT call, not the integer its neighbours suggest |
| `AreaPoints` | FLOAT | reads it | whatever the memory held | ute.md: the constructor never assigns this member and the object is allocated unzeroed with no memset, so an absent field carries over whatever heap garbage was there rather than a stable value |
| `Geometry` | List | reads it | not one constant | ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built |
| `Geometry.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Geometry.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `CreatureList` | List | reads it | not one constant | ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter |
| `CreatureList.ResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `CreatureList.CR` | FLOAT | reads it | **NOT EXAMINED** |  |
| `CreatureList.SingleSpawn` | BYTE | reads it | **NOT EXAMINED** |  |
| `SpawnPointList` | List | reads it | not one constant | ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter |
| `SpawnPointList.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SpawnPointList.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SpawnPointList.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SpawnPointList.Orientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `AreaList` | List | reads it | not one constant | ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter |
| `AreaList.AreaObject` | DWORD | reads it | **NOT EXAMINED** |  |
| `SpawnList` | List | reads it | not one constant | ute.md: each list is only reloaded if present and non-empty, so omitting it leaves that list exactly as already built, empty on a fresh encounter |
| `SpawnList.SpawnResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `SpawnList.SpawnCR` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
