<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `WaypointList[].Appearance` | BYTE | never reads it: a waypoint has no rendered model to select, and no waypoint load path reads the field | **NOT EXAMINED**; we substitute `0` |
| `WaypointList[].Description` | CExoLocString | never reads it: a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread | **NOT EXAMINED**; we substitute `empty` |
| `WaypointList[].LinkedTo` | CExoString | never reads it: a waypoint has no transition capability, so there is nothing for a destination tag to name | **NOT EXAMINED**; we substitute `""` |
| `WaypointList[].TemplateResRef` | CResRef | never reads it: no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].Active` | BYTE | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].AreaListMaxSize` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].AreaPoints` | FLOAT | reads it | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].CurrentSpawns` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].CustomScriptId` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Difficulty` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].DifficultyIndex` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Exhausted` | BYTE | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Faction` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].HeartbeatDay` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].HeartbeatTime` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].LastEntered` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].LastLeft` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].LastSpawnDay` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].LastSpawnTime` | DWORD | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].LocalizedName` | CExoLocString | reads it | **NOT EXAMINED**; we substitute `empty` |
| `Encounter List[].MaxCreatures` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].NumberSpawned` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].OnEntered` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].OnExhausted` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].OnExit` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].OnHeartbeat` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].OnUserDefined` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].PlayerOnly` | BYTE | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].RecCreatures` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Reset` | BYTE | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].ResetTime` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Respawns` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].SpawnOption` | INT | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].SpawnPoolActive` | FLOAT | reads it | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].Started` | BYTE | reads it | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Tag` | CExoString | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].AreaList` | List | reads it | **NOT EXAMINED**; we substitute `container` |
| `Encounter List[].CreatureList` | List | reads it | **NOT EXAMINED**; we substitute `container` |
| `Encounter List[].SpawnList` | List | reads it | **NOT EXAMINED**; we substitute `container` |
| `Encounter List[].SpawnList[].SpawnResRef` | CResRef | reads it | **NOT EXAMINED**; we substitute `""` |
| `Encounter List[].SpawnList[].SpawnCR` | FLOAT | reads it | **NOT EXAMINED**; we substitute `0.0` |
| `AreaEffectList[].OnHeartbeat` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant; we substitute `""` |
| `AreaEffectList[].OnUserDefined` | CResRef | writes it, never reads it back: no path populates it, fresh creation included, so it is dead in this build regardless of load versus save | not one constant; we substitute `""` |
| `AreaEffectList[].OnObjEnter` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant; we substitute `""` |
| `AreaEffectList[].OnObjExit` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant; we substitute `""` |
| `AreaProperties.StealthXPMax` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant; we substitute `0` |
| `AreaProperties.StealthXPCurrent` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant; we substitute `0` |
| `AreaProperties.StealthXPLoss` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant; we substitute `0` |
| `AreaProperties.StealthXPEnabled` | BYTE | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant; we substitute `0` |
| `AreaProperties.TransPending` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant; we substitute `0` |
| `AreaProperties.TransPendNextID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant; we substitute `0` |
| `AreaProperties.TransPendCurrID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant; we substitute `0` |
| `AreaProperties.SunFogColor` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant; we substitute `0` |
| `AreaProperties.EnvAudio` | INT | never reads it: the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label | **NOT EXAMINED**; we substitute `0` |
| `Creature List` | List | reads it | not one constant; we substitute `container` |
| `Door List[].Appearance` | DWORD | reads it | keeps `0` |
| `Door List[].Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].Appearance` | DWORD | reads it | stamps `0` |
| `SoundList[].Commandable` | BYTE | writes it, never reads it back: CSWSObject::LoadObjectState is what reads this label and LoadSounds is the only area-level dispatcher that never calls it, so neither branch of a sound's load reaches the read; the save writer emits it on every saved sound regardless | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED**; we substitute `""` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `AreaMap` | Struct | **NOT EXAMINED**; the field holds the absence |
| `AreaMap.AreaMapResX` | INT | **NOT EXAMINED**; we substitute `0` |
| `AreaMap.AreaMapResY` | INT | **NOT EXAMINED**; we substitute `0` |
| `AreaMap.AreaMapDataSize` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `AreaMap.AreaMapData` | VOID | **NOT EXAMINED**; we substitute ```` |
| `CurrentWeather` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `WeatherStarted` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `WaypointList` | List | not one constant; we substitute `container` |
| `WaypointList[].Tag` | CExoString | stamps `""` |
| `WaypointList[].LocalizedName` | CExoLocString | stamps `empty` |
| `WaypointList[].Commandable` | BYTE | **NOT EXAMINED**; the field holds the absence |
| `WaypointList[].XOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `WaypointList[].YOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `WaypointList[].ZOrientation` | FLOAT | not one constant; the field holds the absence |
| `WaypointList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `WaypointList[].XPosition` | FLOAT | stamps `0.0` |
| `WaypointList[].YPosition` | FLOAT | stamps `0.0` |
| `WaypointList[].ZPosition` | FLOAT | stamps `0.0` |
| `WaypointList[].HasMapNote` | BYTE | keeps `0` |
| `WaypointList[].MapNote` | CExoLocString | keeps `empty` |
| `WaypointList[].MapNoteEnabled` | BYTE | stamps `0` |
| `Encounter List` | List | not one constant; we substitute `container` |
| `Encounter List[].Geometry` | List | not one constant; we substitute `container` |
| `Encounter List[].Geometry[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].Geometry[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].Geometry[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].SpawnPointList` | List | not one constant; we substitute `container` |
| `Encounter List[].SpawnPointList[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].SpawnPointList[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].SpawnPointList[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].SpawnPointList[].Orientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Encounter List[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Encounter List[].TemplateResRef` | CResRef | **NOT EXAMINED**; the field holds the absence |
| `Encounter List[].XPosition` | FLOAT | keeps `0.0` |
| `Encounter List[].YPosition` | FLOAT | keeps `0.0` |
| `Encounter List[].ZPosition` | FLOAT | keeps `0.0` |
| `Encounter List[].AreaListSize` | INT | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Encounter List[].ActionList` | List | **NOT EXAMINED**; we substitute `container` |
| `Encounter List[].VarTable` | List | **NOT EXAMINED**; we substitute `container` |
| `Encounter List[].SWVarTable` | Struct | **NOT EXAMINED**; we substitute `container` |
| `AreaEffectList` | List | not one constant; we substitute `container` |
| `AreaEffectList[].Tag` | CExoString | stamps `""` |
| `AreaEffectList[].AreaEffectId` | INT | stamps `0` |
| `AreaEffectList[].SpellId` | DWORD | stamps `0` |
| `AreaEffectList[].SpellSaveDC` | INT | stamps `0` |
| `AreaEffectList[].SpellLevel` | INT | stamps `0` |
| `AreaEffectList[].MetaMagicType` | BYTE | stamps `0` |
| `AreaEffectList[].CreatorId` | DWORD | stamps `0` |
| `AreaEffectList[].LinkedToObject` | DWORD | stamps `0` |
| `AreaEffectList[].LastEntered` | DWORD | stamps `0` |
| `AreaEffectList[].LastLeft` | DWORD | stamps `0` |
| `AreaEffectList[].Duration` | DWORD | stamps `0` |
| `AreaEffectList[].DurationType` | BYTE | stamps `0` |
| `AreaEffectList[].LastHrtbtDay` | DWORD | stamps `0` |
| `AreaEffectList[].LastHrtbtTime` | DWORD | stamps `0` |
| `AreaEffectList[].ObjectId` | DWORD | stamps `2130706432` |
| `AreaEffectList[].OrientationX` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].OrientationY` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].OrientationZ` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].PositionX` | FLOAT | stamps `0.0` |
| `AreaEffectList[].PositionY` | FLOAT | stamps `0.0` |
| `AreaEffectList[].PositionZ` | FLOAT | stamps `0.0` |
| `AreaEffectList[].Shape` | BYTE | stamps `0` |
| `AreaEffectList[].Radius` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].Length` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].Shape` | BYTE | stamps `0` |
| `AreaEffectList[].Radius` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].Length` | FLOAT | not one constant; we substitute `0.0` |
| `AreaEffectList[].Width` | FLOAT | not one constant; we substitute `0.0` |
| `AreaProperties` | Struct | **NOT EXAMINED**; the field holds the absence |
| `AreaProperties.Unescapable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `AreaProperties.MusicDelay` | INT | keeps `5000` |
| `AreaProperties.MusicDay` | INT | keeps `2` |
| `AreaProperties.MusicNight` | INT | keeps `3` |
| `AreaProperties.MusicBattle` | INT | keeps `1` |
| `AreaProperties.AmbientSndDay` | INT | keeps `1` |
| `AreaProperties.AmbientSndNight` | INT | keeps `2` |
| `AreaProperties.AmbientSndDayVol` | INT | keeps `0` |
| `AreaProperties.AmbientSndNitVol` | INT | keeps `0` |
| `CameraList` | List | not one constant; we substitute `container` |
| `CameraList[].CameraID` | INT | stamps `-1` |
| `CameraList[].Position` | Vector3 | stamps `(0.0, 0.0, 0.0)` |
| `CameraList[].Orientation` | Vector4 | stamps `(1.0, 0.0, 0.0, 0.0)` |
| `CameraList[].Pitch` | FLOAT | stamps `0.0` |
| `CameraList[].Height` | FLOAT | stamps `0.0` |
| `CameraList[].FieldOfView` | FLOAT | stamps `55.0` |
| `CameraList[].MicRange` | FLOAT | stamps `0.0` |
| `Creature List[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `Creature List[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ObjectId` | DWORD | stamps `2130706432` |
| `Creature List[].AIState` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Age` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].AmbientAnimState` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Animation` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Appearance_Head` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Appearance_Type` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].AreaId` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ArmorClass` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].BodyBag` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Cha` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ChallengeRating` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ClassList` | List | **NOT EXAMINED**; we substitute `container` |
| `Creature List[].ClassList[].Class` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ClassList[].ClassLevel` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ClassList[].KnownList0` | List | not one constant; we substitute `container` |
| `Creature List[].ClassList[].KnownList0[].Spell` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ClassList[].SpellsPerDayList` | List | not one constant; we substitute `container` |
| `Creature List[].ClassList[].SpellsPerDayList[].NumSpellsLeft` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Color_Hair` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Color_Skin` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Color_Tattoo1` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Color_Tattoo2` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Con` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Conversation` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].CreatnScrptFird` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].CreatureSize` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].CurrentForce` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].CurrentHitPoints` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].DeadSelectable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Deity` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Creature List[].DetectMode` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Dex` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Disarmable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].DuplicatingHead` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Equip_ItemList` | List | **NOT EXAMINED**; we substitute `container` |
| `Creature List[].Equip_ItemList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].Equip_ItemList[].BodyVariation` | BYTE | not one constant; the field holds the absence |
| `Creature List[].Equip_ItemList[].TextureVar` | BYTE | not one constant; the field holds the absence |
| `Creature List[].Equip_ItemList[].Infinite` | BYTE | not one constant; the field holds the absence |
| `Creature List[].Equip_ItemList[].AddCost` | DWORD | keeps `0` |
| `Creature List[].Equip_ItemList[].BaseItem` | INT | keeps `30` |
| `Creature List[].Equip_ItemList[].Charges` | BYTE | stamps `50` |
| `Creature List[].Equip_ItemList[].Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Equip_ItemList[].DELETING` | BYTE | keeps `0` |
| `Creature List[].Equip_ItemList[].DescIdentified` | CExoLocString | keeps `empty` |
| `Creature List[].Equip_ItemList[].Description` | CExoLocString | keeps `empty` |
| `Creature List[].Equip_ItemList[].Dropable` | BYTE | stamps `0` |
| `Creature List[].Equip_ItemList[].Identified` | BYTE | stamps `1` |
| `Creature List[].Equip_ItemList[].LocalizedName` | CExoLocString | keeps `empty` |
| `Creature List[].Equip_ItemList[].MaxCharges` | BYTE | not one constant; we substitute `0` |
| `Creature List[].Equip_ItemList[].ModelVariation` | BYTE | not one constant; we substitute `0` |
| `Creature List[].Equip_ItemList[].NewItem` | BYTE | keeps `0` |
| `Creature List[].Equip_ItemList[].NonEquippable` | BYTE | keeps `0` |
| `Creature List[].Equip_ItemList[].Pickpocketable` | BYTE | stamps `0` |
| `Creature List[].Equip_ItemList[].Plot` | BYTE | keeps `0` |
| `Creature List[].Equip_ItemList[].PropertiesList` | List | not one constant; we substitute `container` |
| `Creature List[].Equip_ItemList[].PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `Creature List[].Equip_ItemList[].PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `Creature List[].Equip_ItemList[].PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `Creature List[].Equip_ItemList[].PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `Creature List[].Equip_ItemList[].StackSize` | WORD | keeps `1` |
| `Creature List[].Equip_ItemList[].Stolen` | BYTE | keeps `0` |
| `Creature List[].Equip_ItemList[].Tag` | CExoString | keeps `""` |
| `Creature List[].Equip_ItemList[].Upgrades` | DWORD | keeps `0` |
| `Creature List[].Equip_ItemList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Creature List[].Equip_ItemList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].Equip_ItemList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].Equip_ItemList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].Equip_ItemList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].Equip_ItemList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].Equip_ItemList[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `Creature List[].Experience` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].FactionID` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].FeatList` | List | not one constant; we substitute `container` |
| `Creature List[].FeatList[].Feat` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].FirstName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Creature List[].ForcePoints` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].FortSaveThrow` | CHAR | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Gender` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Gold` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].GoodEvil` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].HitPoints` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Int` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Interruptable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].IsDestroyable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].IsPC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].IsRaiseable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ItemList` | List | **NOT EXAMINED**; we substitute `container` |
| `Creature List[].ItemList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ItemList[].BodyVariation` | BYTE | not one constant; the field holds the absence |
| `Creature List[].ItemList[].TextureVar` | BYTE | not one constant; the field holds the absence |
| `Creature List[].ItemList[].Infinite` | BYTE | not one constant; the field holds the absence |
| `Creature List[].ItemList[].AddCost` | DWORD | keeps `0` |
| `Creature List[].ItemList[].BaseItem` | INT | keeps `30` |
| `Creature List[].ItemList[].Charges` | BYTE | stamps `50` |
| `Creature List[].ItemList[].Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ItemList[].DELETING` | BYTE | keeps `0` |
| `Creature List[].ItemList[].DescIdentified` | CExoLocString | keeps `empty` |
| `Creature List[].ItemList[].Description` | CExoLocString | keeps `empty` |
| `Creature List[].ItemList[].Dropable` | BYTE | stamps `0` |
| `Creature List[].ItemList[].Identified` | BYTE | stamps `1` |
| `Creature List[].ItemList[].LocalizedName` | CExoLocString | keeps `empty` |
| `Creature List[].ItemList[].MaxCharges` | BYTE | not one constant; we substitute `0` |
| `Creature List[].ItemList[].ModelVariation` | BYTE | not one constant; we substitute `0` |
| `Creature List[].ItemList[].NewItem` | BYTE | keeps `0` |
| `Creature List[].ItemList[].NonEquippable` | BYTE | keeps `0` |
| `Creature List[].ItemList[].Pickpocketable` | BYTE | stamps `0` |
| `Creature List[].ItemList[].Plot` | BYTE | keeps `0` |
| `Creature List[].ItemList[].PropertiesList` | List | not one constant; we substitute `container` |
| `Creature List[].ItemList[].PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Creature List[].ItemList[].PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `Creature List[].ItemList[].PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `Creature List[].ItemList[].PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `Creature List[].ItemList[].PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `Creature List[].ItemList[].StackSize` | WORD | keeps `1` |
| `Creature List[].ItemList[].Stolen` | BYTE | keeps `0` |
| `Creature List[].ItemList[].Tag` | CExoString | keeps `""` |
| `Creature List[].ItemList[].Upgrades` | DWORD | keeps `0` |
| `Creature List[].ItemList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Creature List[].ItemList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ItemList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ItemList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ItemList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ItemList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Creature List[].ItemList[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `Creature List[].JoiningXP` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].LastName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Creature List[].Listening` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].MClassLevUpIn` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].MaxForcePoints` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].MaxHitPoints` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Min1HP` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].MovementRate` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].NaturalAC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].NotReorienting` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].PM_IsDisguised` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].PartyInteract` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Phenotype` | INT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Plot` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].PortraitId` | WORD | stamps `65535` |
| `Creature List[].PregameCurrent` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Race` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].RefSaveThrow` | CHAR | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].ScriptAttacked` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptDamaged` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptDeath` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptDialogue` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptDisturbed` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptEndDialogu` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptEndRound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptHeartbeat` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptOnBlocked` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptOnNotice` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptRested` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptSpawn` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptSpellAt` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].ScriptUserDefine` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].SkillList` | List | **NOT EXAMINED**; we substitute `container` |
| `Creature List[].SkillList[].Rank` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].SkillPoints` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].SoundSetFile` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].StartingPackage` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].StealthMode` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Str` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Subrace` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].SubraceIndex` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Tag` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Creature List[].Tail` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].UseBackupHead` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].WillSaveThrow` | CHAR | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Wings` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].Wis` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].fortbonus` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].refbonus` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Creature List[].willbonus` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `List` | List | not one constant; we substitute `container` |
| `List[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `List[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `List[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `List[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `List[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `List[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `List[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `List[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `List[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `List[].BodyVariation` | BYTE | not one constant; the field holds the absence |
| `List[].TextureVar` | BYTE | not one constant; the field holds the absence |
| `List[].Infinite` | BYTE | not one constant; the field holds the absence |
| `List[].AddCost` | DWORD | keeps `0` |
| `List[].BaseItem` | INT | keeps `30` |
| `List[].Charges` | BYTE | stamps `50` |
| `List[].Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `List[].DELETING` | BYTE | keeps `0` |
| `List[].DescIdentified` | CExoLocString | keeps `empty` |
| `List[].Description` | CExoLocString | keeps `empty` |
| `List[].Dropable` | BYTE | stamps `0` |
| `List[].Identified` | BYTE | stamps `1` |
| `List[].LocalizedName` | CExoLocString | keeps `empty` |
| `List[].MaxCharges` | BYTE | not one constant; we substitute `0` |
| `List[].ModelVariation` | BYTE | not one constant; we substitute `0` |
| `List[].NewItem` | BYTE | keeps `0` |
| `List[].NonEquippable` | BYTE | keeps `0` |
| `List[].Pickpocketable` | BYTE | stamps `0` |
| `List[].Plot` | BYTE | keeps `0` |
| `List[].PropertiesList` | List | not one constant; we substitute `container` |
| `List[].PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `List[].PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `List[].PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `List[].PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `List[].PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `List[].StackSize` | WORD | keeps `1` |
| `List[].Stolen` | BYTE | keeps `0` |
| `List[].Tag` | CExoString | keeps `""` |
| `List[].Upgrades` | DWORD | keeps `0` |
| `Door List` | List | not one constant; we substitute `container` |
| `Door List[].LinkedTo` | CExoString | not one constant; we substitute `""` |
| `Door List[].LinkedToFlags` | BYTE | not one constant; we substitute `0` |
| `Door List[].LinkedToModule` | CResRef | not one constant; we substitute `""` |
| `Door List[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Door List[].TransitionDestin` | CExoLocString | keeps `empty` |
| `Door List[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Door List[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Bearing` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].TrapDetectable` | BYTE | keeps `1` |
| `Door List[].TrapDisarmable` | BYTE | keeps `1` |
| `Door List[].TrapOneShot` | BYTE | keeps `1` |
| `Door List[].TrapType` | BYTE | keeps `255` |
| `Door List[].TrapDetectDC` | BYTE | keeps `0` |
| `Door List[].DisarmDC` | BYTE | keeps `0` |
| `Door List[].TrapFlag` | BYTE | keeps `0` |
| `Door List[].OnClosed` | CResRef | keeps `"default"` |
| `Door List[].OnDamaged` | CResRef | keeps `"default"` |
| `Door List[].OnDeath` | CResRef | keeps `"default"` |
| `Door List[].OnDisarm` | CResRef | keeps `"default"` |
| `Door List[].OnHeartbeat` | CResRef | keeps `"default"` |
| `Door List[].OnLock` | CResRef | keeps `"default"` |
| `Door List[].OnMeleeAttacked` | CResRef | keeps `"default"` |
| `Door List[].OnOpen` | CResRef | keeps `"default"` |
| `Door List[].OnSpellCastAt` | CResRef | keeps `"default"` |
| `Door List[].OnTrapTriggered` | CResRef | keeps `"default"` |
| `Door List[].OnUnlock` | CResRef | keeps `"default"` |
| `Door List[].OnUserDefined` | CResRef | keeps `"default"` |
| `Door List[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Conversation` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Door List[].CurrentHP` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Door List[].Faction` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Door List[].GenericType` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].HP` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Hardness` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].LoadScreenID` | WORD | **NOT EXAMINED**; we substitute `0` |
| `Door List[].LocName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Door List[].Min1HP` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].OnClick` | CResRef | keeps `"default"` |
| `Door List[].OnDialog` | CResRef | keeps `"default"` |
| `Door List[].OnFailToOpen` | CResRef | keeps `"default"` |
| `Door List[].OpenState` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Plot` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].SecretDoorDC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Static` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Bearing` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Door List[].Fort` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Ref` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Will` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Locked` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Lockable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].KeyRequired` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].KeyName` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Door List[].AutoRemoveKey` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].OpenLockDC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].CloseLockDC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Door List[].Portrait` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Door List[].PortraitId` | WORD | stamps `65535` |
| `Placeable List` | List | not one constant; we substitute `container` |
| `Placeable List[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Placeable List[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Bearing` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList` | List | not one constant; we substitute `container` |
| `Placeable List[].ItemList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].ItemList[].BodyVariation` | BYTE | not one constant; the field holds the absence |
| `Placeable List[].ItemList[].TextureVar` | BYTE | not one constant; the field holds the absence |
| `Placeable List[].ItemList[].Infinite` | BYTE | not one constant; the field holds the absence |
| `Placeable List[].ItemList[].AddCost` | DWORD | keeps `0` |
| `Placeable List[].ItemList[].BaseItem` | INT | keeps `30` |
| `Placeable List[].ItemList[].Charges` | BYTE | stamps `50` |
| `Placeable List[].ItemList[].Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].ItemList[].DELETING` | BYTE | keeps `0` |
| `Placeable List[].ItemList[].DescIdentified` | CExoLocString | keeps `empty` |
| `Placeable List[].ItemList[].Description` | CExoLocString | keeps `empty` |
| `Placeable List[].ItemList[].Dropable` | BYTE | stamps `0` |
| `Placeable List[].ItemList[].Identified` | BYTE | stamps `1` |
| `Placeable List[].ItemList[].LocalizedName` | CExoLocString | keeps `empty` |
| `Placeable List[].ItemList[].MaxCharges` | BYTE | not one constant; we substitute `0` |
| `Placeable List[].ItemList[].ModelVariation` | BYTE | not one constant; we substitute `0` |
| `Placeable List[].ItemList[].NewItem` | BYTE | keeps `0` |
| `Placeable List[].ItemList[].NonEquippable` | BYTE | keeps `0` |
| `Placeable List[].ItemList[].Pickpocketable` | BYTE | stamps `0` |
| `Placeable List[].ItemList[].Plot` | BYTE | keeps `0` |
| `Placeable List[].ItemList[].PropertiesList` | List | not one constant; we substitute `container` |
| `Placeable List[].ItemList[].PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `Placeable List[].ItemList[].PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `Placeable List[].ItemList[].PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `Placeable List[].ItemList[].PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `Placeable List[].ItemList[].PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `Placeable List[].ItemList[].StackSize` | WORD | keeps `1` |
| `Placeable List[].ItemList[].Stolen` | BYTE | keeps `0` |
| `Placeable List[].ItemList[].Tag` | CExoString | keeps `""` |
| `Placeable List[].ItemList[].Upgrades` | DWORD | keeps `0` |
| `Placeable List[].ItemList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `Placeable List[].ItemList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].ItemList[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `Placeable List[].TrapDetectable` | BYTE | stamps `0` |
| `Placeable List[].TrapDisarmable` | BYTE | stamps `0` |
| `Placeable List[].TrapOneShot` | BYTE | stamps `0` |
| `Placeable List[].TrapType` | BYTE | keeps `255` |
| `Placeable List[].TrapDetectDC` | BYTE | stamps `0` |
| `Placeable List[].DisarmDC` | BYTE | stamps `0` |
| `Placeable List[].TrapFlag` | BYTE | stamps `0` |
| `Placeable List[].OnClosed` | CResRef | stamps `""` |
| `Placeable List[].OnDamaged` | CResRef | stamps `""` |
| `Placeable List[].OnDeath` | CResRef | stamps `""` |
| `Placeable List[].OnDisarm` | CResRef | stamps `""` |
| `Placeable List[].OnHeartbeat` | CResRef | stamps `""` |
| `Placeable List[].OnLock` | CResRef | stamps `""` |
| `Placeable List[].OnMeleeAttacked` | CResRef | stamps `""` |
| `Placeable List[].OnOpen` | CResRef | stamps `""` |
| `Placeable List[].OnSpellCastAt` | CResRef | stamps `""` |
| `Placeable List[].OnTrapTriggered` | CResRef | stamps `""` |
| `Placeable List[].OnUnlock` | CResRef | stamps `""` |
| `Placeable List[].OnUserDefined` | CResRef | stamps `""` |
| `Placeable List[].Animation` | INT | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].BodyBag` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Conversation` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].CurrentHP` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Placeable List[].DieWhenEmpty` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Faction` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].GroundPile` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].HP` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Hardness` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].HasInventory` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].IsBodyBag` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].IsBodyBagVisible` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].IsCorpse` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].LightState` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].LocName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `Placeable List[].Min1HP` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].OnDialog` | CResRef | stamps `""` |
| `Placeable List[].OnEndDialogue` | CResRef | stamps `""` |
| `Placeable List[].OnInvDisturbed` | CResRef | stamps `""` |
| `Placeable List[].OnUsed` | CResRef | stamps `""` |
| `Placeable List[].Open` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].PartyInteract` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Plot` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Static` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Tag` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].Useable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].X` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Y` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Z` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Bearing` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `Placeable List[].Fort` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Ref` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Will` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Locked` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Lockable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].KeyRequired` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].KeyName` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Placeable List[].AutoRemoveKey` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].OpenLockDC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].CloseLockDC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Placeable List[].Portrait` | CResRef | stamps `""` |
| `Placeable List[].PortraitId` | WORD | stamps `65535` |
| `SoundList` | List | not one constant; we substitute `container` |
| `SoundList[].GeneratedType` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `SoundList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `SoundList[].Active` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].Continuous` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].FixedVariance` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].Hours` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].Interval` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].IntervalVrtn` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].Looping` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].MaxDistance` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].MinDistance` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].PitchVariation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].Positional` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].Random` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].RandomPosition` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].RandomRangeX` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].RandomRangeY` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `SoundList[].Sounds` | List | **NOT EXAMINED**; we substitute `container` |
| `SoundList[].Sounds[].Sound` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `SoundList[].Tag` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `SoundList[].Times` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].Volume` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SoundList[].VolumeVrtn` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TriggerList` | List | not one constant; we substitute `container` |
| `TriggerList[].LinkedTo` | CExoString | not one constant; we substitute `""` |
| `TriggerList[].LinkedToFlags` | BYTE | not one constant; we substitute `0` |
| `TriggerList[].LinkedToModule` | CResRef | not one constant; we substitute `""` |
| `TriggerList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `TriggerList[].TransitionDestin` | CExoLocString | keeps `empty` |
| `TriggerList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].ZOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].Geometry` | List | not one constant; we substitute `container` |
| `TriggerList[].Geometry[].PointX` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].Geometry[].PointY` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].Geometry[].PointZ` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `TriggerList[].TrapDetectable` | BYTE | stamps `0` |
| `TriggerList[].TrapDisarmable` | BYTE | stamps `0` |
| `TriggerList[].TrapOneShot` | BYTE | keeps `1` |
| `TriggerList[].TrapType` | BYTE | keeps `255` |
| `TriggerList[].Geometry` | List | not one constant; we substitute `container` |
| `TriggerList[].Geometry[].PointX` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].Geometry[].PointY` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].Geometry[].PointZ` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].AutoRemoveKey` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].CreatorId` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Cursor` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Faction` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].HighlightHeight` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `TriggerList[].KeyName` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `TriggerList[].LoadScreenID` | WORD | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].LocalizedName` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `TriggerList[].OnClick` | CResRef | keeps `"default"` |
| `TriggerList[].OnDisarm` | CResRef | keeps `"default"` |
| `TriggerList[].OnTrapTriggered` | CResRef | keeps `"default"` |
| `TriggerList[].ScriptHeartbeat` | CResRef | keeps `"default"` |
| `TriggerList[].ScriptOnEnter` | CResRef | keeps `"default"` |
| `TriggerList[].ScriptOnExit` | CResRef | keeps `"default"` |
| `TriggerList[].ScriptUserDefine` | CResRef | keeps `"default"` |
| `TriggerList[].SetByPlayerParty` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Type` | INT | **NOT EXAMINED**; we substitute `0` |
| `TriggerList[].Portrait` | CResRef | stamps `""` |
| `TriggerList[].PortraitId` | WORD | stamps `65535` |
| `StoreList` | List | not one constant; we substitute `container` |
| `StoreList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `StoreList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `StoreList[].ResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `StoreList[].BuySellFlag` | BYTE | keeps `3` |
| `StoreList[].Commandable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `StoreList[].ItemList` | List | not one constant; we substitute `container` |
| `StoreList[].ItemList[].TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `StoreList[].ItemList[].BodyVariation` | BYTE | not one constant; the field holds the absence |
| `StoreList[].ItemList[].TextureVar` | BYTE | not one constant; the field holds the absence |
| `StoreList[].ItemList[].Infinite` | BYTE | not one constant; the field holds the absence |
| `StoreList[].ItemList[].AddCost` | DWORD | keeps `0` |
| `StoreList[].ItemList[].BaseItem` | INT | keeps `30` |
| `StoreList[].ItemList[].Charges` | BYTE | stamps `50` |
| `StoreList[].ItemList[].Cost` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `StoreList[].ItemList[].DELETING` | BYTE | keeps `0` |
| `StoreList[].ItemList[].DescIdentified` | CExoLocString | keeps `empty` |
| `StoreList[].ItemList[].Description` | CExoLocString | keeps `empty` |
| `StoreList[].ItemList[].Dropable` | BYTE | stamps `0` |
| `StoreList[].ItemList[].Identified` | BYTE | stamps `1` |
| `StoreList[].ItemList[].LocalizedName` | CExoLocString | keeps `empty` |
| `StoreList[].ItemList[].MaxCharges` | BYTE | not one constant; we substitute `0` |
| `StoreList[].ItemList[].ModelVariation` | BYTE | not one constant; we substitute `0` |
| `StoreList[].ItemList[].NewItem` | BYTE | keeps `0` |
| `StoreList[].ItemList[].NonEquippable` | BYTE | keeps `0` |
| `StoreList[].ItemList[].Pickpocketable` | BYTE | stamps `0` |
| `StoreList[].ItemList[].Plot` | BYTE | keeps `0` |
| `StoreList[].ItemList[].PropertiesList` | List | not one constant; we substitute `container` |
| `StoreList[].ItemList[].PropertiesList[].CostTable` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].CostValue` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].Param1` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].Param1Value` **(required)** | BYTE | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].PropertyName` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].Subtype` **(required)** | WORD | whatever the memory held; we substitute `0` |
| `StoreList[].ItemList[].PropertiesList[].ChanceAppear` **(required)** | BYTE | whatever the memory held; we substitute `100` |
| `StoreList[].ItemList[].PropertiesList[].Useable` | BYTE | not one constant; the field holds the absence |
| `StoreList[].ItemList[].PropertiesList[].UsesPerDay` | BYTE | stamps `0` |
| `StoreList[].ItemList[].PropertiesList[].UpgradeType` | BYTE | stamps `0`; we keep the absence instead |
| `StoreList[].ItemList[].StackSize` | WORD | keeps `1` |
| `StoreList[].ItemList[].Stolen` | BYTE | keeps `0` |
| `StoreList[].ItemList[].Tag` | CExoString | keeps `""` |
| `StoreList[].ItemList[].Upgrades` | DWORD | keeps `0` |
| `StoreList[].ItemList[].ObjectId` | DWORD | stamps `2130706432`; we keep the absence instead |
| `StoreList[].ItemList[].XPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ItemList[].YPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ItemList[].ZPosition` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ItemList[].XOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ItemList[].YOrientation` | FLOAT | **NOT EXAMINED**; we substitute `0.0` |
| `StoreList[].ItemList[].ZOrientation` | FLOAT | **NOT EXAMINED**; the field holds the absence |
| `StoreList[].LocName` | CExoLocString | stamps `empty` |
| `StoreList[].MarkDown` | INT | stamps `0` |
| `StoreList[].MarkUp` | INT | stamps `0` |
| `StoreList[].OnOpenStore` | CResRef | stamps `""` |
| `StoreList[].Tag` | CExoString | stamps `""` |
| `UseTemplates` | BYTE | stamps `0` |
| `VarTable` | List | **NOT EXAMINED**; we substitute `container` |

