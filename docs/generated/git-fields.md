<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Door List.Tag` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `WaypointList.Appearance` | BYTE | never reads it \[2\] | **NOT EXAMINED** |
| `WaypointList.Description` | CExoLocString | never reads it \[3\] | **NOT EXAMINED** |
| `WaypointList.LinkedTo` | CExoString | never reads it \[4\] | **NOT EXAMINED** |
| `WaypointList.TemplateResRef` | CResRef | never reads it \[5\] | **NOT EXAMINED** |
| `TriggerList.Tag` | CExoString | never reads it \[1\] | **NOT EXAMINED** |
| `AreaEffectList.OnHeartbeat` | CResRef | writes it, never reads it back \[6\] | not one constant \[7\] |
| `AreaEffectList.OnUserDefined` | CResRef | writes it, never reads it back \[8\] | not one constant \[7\] |
| `AreaEffectList.OnObjEnter` | CResRef | writes it, never reads it back \[6\] | not one constant \[7\] |
| `AreaEffectList.OnObjExit` | CResRef | writes it, never reads it back \[6\] | not one constant \[7\] |
| `AreaProperties.EnvAudio` | INT | never reads it \[9\] | **NOT EXAMINED** |
| `AreaProperties.StealthXPMax` | DWORD | never reads it \[10\] | not one constant \[11\] |
| `AreaProperties.StealthXPCurrent` | DWORD | never reads it \[10\] | not one constant \[11\] |
| `AreaProperties.StealthXPLoss` | DWORD | never reads it \[10\] | not one constant \[11\] |
| `AreaProperties.StealthXPEnabled` | BYTE | never reads it \[10\] | not one constant \[11\] |
| `AreaProperties.TransPending` | BYTE | never reads it \[12\] | not one constant \[13\] |
| `AreaProperties.TransPendNextID` | BYTE | never reads it \[12\] | not one constant \[13\] |
| `AreaProperties.TransPendCurrID` | BYTE | never reads it \[12\] | not one constant \[13\] |
| `AreaProperties.SunFogColor` | DWORD | never reads it \[10\] | not one constant \[11\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `CurrentWeather` | BYTE | **NOT EXAMINED** |
| `WeatherStarted` | BYTE | **NOT EXAMINED** |
| `UseTemplates` | BYTE | stamps `0` \[14\] |
| `Creature List` | List | not one constant \[15\] |
| `Creature List.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Creature List.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Creature List.XPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.YPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.ZPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.XOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.YOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.AIState` | INT | **NOT EXAMINED** |
| `Creature List.Age` | INT | **NOT EXAMINED** |
| `Creature List.AmbientAnimState` | BYTE | **NOT EXAMINED** |
| `Creature List.Animation` | INT | **NOT EXAMINED** |
| `Creature List.Appearance_Head` | BYTE | **NOT EXAMINED** |
| `Creature List.Appearance_Type` | WORD | **NOT EXAMINED** |
| `Creature List.AreaId` | DWORD | **NOT EXAMINED** |
| `Creature List.ArmorClass` | SHORT | **NOT EXAMINED** |
| `Creature List.BodyBag` | BYTE | **NOT EXAMINED** |
| `Creature List.Cha` | BYTE | **NOT EXAMINED** |
| `Creature List.ChallengeRating` | FLOAT | **NOT EXAMINED** |
| `Creature List.ClassList` | List | **NOT EXAMINED** |
| `Creature List.ClassList.Class` | INT | **NOT EXAMINED** |
| `Creature List.ClassList.ClassLevel` | SHORT | **NOT EXAMINED** |
| `Creature List.ClassList.KnownList0` | List | not one constant \[17\] |
| `Creature List.ClassList.KnownList0.Spell` | WORD | **NOT EXAMINED** |
| `Creature List.ClassList.SpellsPerDayList` | List | not one constant \[18\] |
| `Creature List.ClassList.SpellsPerDayList.NumSpellsLeft` | BYTE | **NOT EXAMINED** |
| `Creature List.Color_Hair` | BYTE | **NOT EXAMINED** |
| `Creature List.Color_Skin` | BYTE | **NOT EXAMINED** |
| `Creature List.Color_Tattoo1` | BYTE | **NOT EXAMINED** |
| `Creature List.Color_Tattoo2` | BYTE | **NOT EXAMINED** |
| `Creature List.Commandable` | BYTE | **NOT EXAMINED** |
| `Creature List.Con` | BYTE | **NOT EXAMINED** |
| `Creature List.Conversation` | CResRef | **NOT EXAMINED** |
| `Creature List.CreatnScrptFird` | BYTE | **NOT EXAMINED** |
| `Creature List.CreatureSize` | INT | **NOT EXAMINED** |
| `Creature List.CurrentForce` | SHORT | **NOT EXAMINED** |
| `Creature List.CurrentHitPoints` | SHORT | **NOT EXAMINED** |
| `Creature List.DeadSelectable` | BYTE | **NOT EXAMINED** |
| `Creature List.Deity` | CExoString | **NOT EXAMINED** |
| `Creature List.Description` | CExoLocString | **NOT EXAMINED** |
| `Creature List.DetectMode` | BYTE | **NOT EXAMINED** |
| `Creature List.Dex` | BYTE | **NOT EXAMINED** |
| `Creature List.Disarmable` | BYTE | **NOT EXAMINED** |
| `Creature List.DuplicatingHead` | BYTE | **NOT EXAMINED** |
| `Creature List.Equip_ItemList` | List | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Creature List.Equip_ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.XPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.YPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.XOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.YOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.AddCost` | DWORD | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.BaseItem` | INT | keeps `30` \[19\] |
| `Creature List.Equip_ItemList.Charges` | BYTE | stamps `50` \[20\] |
| `Creature List.Equip_ItemList.Cost` | DWORD | **NOT EXAMINED** |
| `Creature List.Equip_ItemList.DELETING` | BYTE | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.DescIdentified` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.Equip_ItemList.Description` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.Equip_ItemList.Dropable` | BYTE | stamps `0` \[21\] |
| `Creature List.Equip_ItemList.Identified` | BYTE | stamps `1` \[22\] |
| `Creature List.Equip_ItemList.LocalizedName` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.Equip_ItemList.MaxCharges` | BYTE | not one constant \[23\] |
| `Creature List.Equip_ItemList.ModelVariation` | BYTE | not one constant \[24\] |
| `Creature List.Equip_ItemList.NewItem` | BYTE | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.NonEquippable` | BYTE | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.Pickpocketable` | BYTE | stamps `0` \[21\] |
| `Creature List.Equip_ItemList.Plot` | BYTE | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.PropertiesList` | List | not one constant \[25\] |
| `Creature List.Equip_ItemList.PropertiesList.PropertyName` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.Subtype` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.CostTable` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.CostValue` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.Param1` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.Param1Value` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.ChanceAppear` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.Equip_ItemList.PropertiesList.Useable` | BYTE | not one constant \[27\] |
| `Creature List.Equip_ItemList.PropertiesList.UsesPerDay` | BYTE | stamps `0` \[28\] |
| `Creature List.Equip_ItemList.PropertiesList.UpgradeType` | BYTE | stamps `0` \[28\] |
| `Creature List.Equip_ItemList.StackSize` | WORD | keeps `1` \[19\] |
| `Creature List.Equip_ItemList.Stolen` | BYTE | keeps `0` \[19\] |
| `Creature List.Equip_ItemList.Tag` | CExoString | keeps `""` \[19\] |
| `Creature List.Equip_ItemList.Upgrades` | DWORD | keeps `0` \[19\] |
| `Creature List.Experience` | DWORD | **NOT EXAMINED** |
| `Creature List.FactionID` | WORD | **NOT EXAMINED** |
| `Creature List.FeatList` | List | not one constant \[29\] |
| `Creature List.FeatList.Feat` | WORD | **NOT EXAMINED** |
| `Creature List.FirstName` | CExoLocString | **NOT EXAMINED** |
| `Creature List.ForcePoints` | SHORT | **NOT EXAMINED** |
| `Creature List.FortSaveThrow` | CHAR | **NOT EXAMINED** |
| `Creature List.Gender` | BYTE | **NOT EXAMINED** |
| `Creature List.Gold` | DWORD | **NOT EXAMINED** |
| `Creature List.GoodEvil` | BYTE | **NOT EXAMINED** |
| `Creature List.HitPoints` | SHORT | **NOT EXAMINED** |
| `Creature List.Int` | BYTE | **NOT EXAMINED** |
| `Creature List.Interruptable` | BYTE | **NOT EXAMINED** |
| `Creature List.IsDestroyable` | BYTE | **NOT EXAMINED** |
| `Creature List.IsPC` | BYTE | **NOT EXAMINED** |
| `Creature List.IsRaiseable` | BYTE | **NOT EXAMINED** |
| `Creature List.ItemList` | List | **NOT EXAMINED** |
| `Creature List.ItemList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Creature List.ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Creature List.ItemList.XPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.YPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.XOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.YOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `Creature List.ItemList.AddCost` | DWORD | keeps `0` \[19\] |
| `Creature List.ItemList.BaseItem` | INT | keeps `30` \[19\] |
| `Creature List.ItemList.Charges` | BYTE | stamps `50` \[20\] |
| `Creature List.ItemList.Cost` | DWORD | **NOT EXAMINED** |
| `Creature List.ItemList.DELETING` | BYTE | keeps `0` \[19\] |
| `Creature List.ItemList.DescIdentified` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.ItemList.Description` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.ItemList.Dropable` | BYTE | stamps `0` \[21\] |
| `Creature List.ItemList.Identified` | BYTE | stamps `1` \[22\] |
| `Creature List.ItemList.LocalizedName` | CExoLocString | keeps `empty` \[19\] |
| `Creature List.ItemList.MaxCharges` | BYTE | not one constant \[23\] |
| `Creature List.ItemList.ModelVariation` | BYTE | not one constant \[24\] |
| `Creature List.ItemList.NewItem` | BYTE | keeps `0` \[19\] |
| `Creature List.ItemList.NonEquippable` | BYTE | keeps `0` \[19\] |
| `Creature List.ItemList.Pickpocketable` | BYTE | stamps `0` \[21\] |
| `Creature List.ItemList.Plot` | BYTE | keeps `0` \[19\] |
| `Creature List.ItemList.PropertiesList` | List | not one constant \[25\] |
| `Creature List.ItemList.PropertiesList.PropertyName` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.Subtype` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.CostTable` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.CostValue` **(required)** | WORD | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.Param1` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.Param1Value` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.ChanceAppear` **(required)** | BYTE | whatever the memory held \[26\] |
| `Creature List.ItemList.PropertiesList.Useable` | BYTE | not one constant \[27\] |
| `Creature List.ItemList.PropertiesList.UsesPerDay` | BYTE | stamps `0` \[28\] |
| `Creature List.ItemList.PropertiesList.UpgradeType` | BYTE | stamps `0` \[28\] |
| `Creature List.ItemList.StackSize` | WORD | keeps `1` \[19\] |
| `Creature List.ItemList.Stolen` | BYTE | keeps `0` \[19\] |
| `Creature List.ItemList.Tag` | CExoString | keeps `""` \[19\] |
| `Creature List.ItemList.Upgrades` | DWORD | keeps `0` \[19\] |
| `Creature List.JoiningXP` | INT | **NOT EXAMINED** |
| `Creature List.LastName` | CExoLocString | **NOT EXAMINED** |
| `Creature List.Listening` | BYTE | **NOT EXAMINED** |
| `Creature List.MClassLevUpIn` | BYTE | **NOT EXAMINED** |
| `Creature List.MaxForcePoints` | SHORT | **NOT EXAMINED** |
| `Creature List.MaxHitPoints` | SHORT | **NOT EXAMINED** |
| `Creature List.Min1HP` | BYTE | **NOT EXAMINED** |
| `Creature List.MovementRate` | BYTE | **NOT EXAMINED** |
| `Creature List.NaturalAC` | BYTE | **NOT EXAMINED** |
| `Creature List.NotReorienting` | BYTE | **NOT EXAMINED** |
| `Creature List.PM_IsDisguised` | BYTE | **NOT EXAMINED** |
| `Creature List.PartyInteract` | BYTE | **NOT EXAMINED** |
| `Creature List.Phenotype` | INT | **NOT EXAMINED** |
| `Creature List.Plot` | BYTE | **NOT EXAMINED** |
| `Creature List.PortraitId` | WORD | stamps `65535` \[30\] |
| `Creature List.PregameCurrent` | SHORT | **NOT EXAMINED** |
| `Creature List.Race` | BYTE | **NOT EXAMINED** |
| `Creature List.RefSaveThrow` | CHAR | **NOT EXAMINED** |
| `Creature List.ScriptAttacked` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptDamaged` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptDeath` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptDialogue` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptDisturbed` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptEndDialogu` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptEndRound` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptHeartbeat` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptOnBlocked` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptOnNotice` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptRested` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptSpawn` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptSpellAt` | CResRef | **NOT EXAMINED** |
| `Creature List.ScriptUserDefine` | CResRef | **NOT EXAMINED** |
| `Creature List.SkillList` | List | **NOT EXAMINED** |
| `Creature List.SkillList.Rank` | BYTE | **NOT EXAMINED** |
| `Creature List.SkillPoints` | WORD | **NOT EXAMINED** |
| `Creature List.SoundSetFile` | WORD | **NOT EXAMINED** |
| `Creature List.StartingPackage` | BYTE | **NOT EXAMINED** |
| `Creature List.StealthMode` | BYTE | **NOT EXAMINED** |
| `Creature List.Str` | BYTE | **NOT EXAMINED** |
| `Creature List.Subrace` | CExoString | **NOT EXAMINED** |
| `Creature List.SubraceIndex` | BYTE | **NOT EXAMINED** |
| `Creature List.Tag` | CExoString | **NOT EXAMINED** |
| `Creature List.Tail` | BYTE | **NOT EXAMINED** |
| `Creature List.UseBackupHead` | BYTE | **NOT EXAMINED** |
| `Creature List.WillSaveThrow` | CHAR | **NOT EXAMINED** |
| `Creature List.Wings` | BYTE | **NOT EXAMINED** |
| `Creature List.Wis` | BYTE | **NOT EXAMINED** |
| `Creature List.fortbonus` | SHORT | **NOT EXAMINED** |
| `Creature List.refbonus` | SHORT | **NOT EXAMINED** |
| `Creature List.willbonus` | SHORT | **NOT EXAMINED** |
| `List` | List | not one constant \[15\] |
| `List.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `List.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `List.XPosition` | FLOAT | **NOT EXAMINED** |
| `List.YPosition` | FLOAT | **NOT EXAMINED** |
| `List.ZPosition` | FLOAT | **NOT EXAMINED** |
| `List.XOrientation` | FLOAT | **NOT EXAMINED** |
| `List.YOrientation` | FLOAT | **NOT EXAMINED** |
| `List.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `List.AddCost` | DWORD | keeps `0` \[19\] |
| `List.BaseItem` | INT | keeps `30` \[19\] |
| `List.Charges` | BYTE | stamps `50` \[20\] |
| `List.Cost` | DWORD | **NOT EXAMINED** |
| `List.DELETING` | BYTE | keeps `0` \[19\] |
| `List.DescIdentified` | CExoLocString | keeps `empty` \[19\] |
| `List.Description` | CExoLocString | keeps `empty` \[19\] |
| `List.Dropable` | BYTE | stamps `0` \[21\] |
| `List.Identified` | BYTE | stamps `1` \[22\] |
| `List.LocalizedName` | CExoLocString | keeps `empty` \[19\] |
| `List.MaxCharges` | BYTE | not one constant \[23\] |
| `List.ModelVariation` | BYTE | not one constant \[24\] |
| `List.NewItem` | BYTE | keeps `0` \[19\] |
| `List.NonEquippable` | BYTE | keeps `0` \[19\] |
| `List.Pickpocketable` | BYTE | stamps `0` \[21\] |
| `List.Plot` | BYTE | keeps `0` \[19\] |
| `List.PropertiesList` | List | not one constant \[25\] |
| `List.PropertiesList.PropertyName` **(required)** | WORD | whatever the memory held \[26\] |
| `List.PropertiesList.Subtype` **(required)** | WORD | whatever the memory held \[26\] |
| `List.PropertiesList.CostTable` **(required)** | BYTE | whatever the memory held \[26\] |
| `List.PropertiesList.CostValue` **(required)** | WORD | whatever the memory held \[26\] |
| `List.PropertiesList.Param1` **(required)** | BYTE | whatever the memory held \[26\] |
| `List.PropertiesList.Param1Value` **(required)** | BYTE | whatever the memory held \[26\] |
| `List.PropertiesList.ChanceAppear` **(required)** | BYTE | whatever the memory held \[26\] |
| `List.PropertiesList.Useable` | BYTE | not one constant \[27\] |
| `List.PropertiesList.UsesPerDay` | BYTE | stamps `0` \[28\] |
| `List.PropertiesList.UpgradeType` | BYTE | stamps `0` \[28\] |
| `List.StackSize` | WORD | keeps `1` \[19\] |
| `List.Stolen` | BYTE | keeps `0` \[19\] |
| `List.Tag` | CExoString | keeps `""` \[19\] |
| `List.Upgrades` | DWORD | keeps `0` \[19\] |
| `Door List` | List | not one constant \[15\] |
| `Door List.Appearance` | DWORD | **NOT EXAMINED** |
| `Door List.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Door List.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Door List.LinkedToModule` | CResRef | not one constant \[31\] |
| `Door List.LinkedTo` | CExoString | not one constant \[31\] |
| `Door List.LinkedToFlags` | BYTE | not one constant \[31\] |
| `Door List.TransitionDestin` | CExoLocString | keeps `empty` \[32\] |
| `Door List.Bearing` | FLOAT | **NOT EXAMINED** |
| `Door List.X` | FLOAT | **NOT EXAMINED** |
| `Door List.Y` | FLOAT | **NOT EXAMINED** |
| `Door List.Z` | FLOAT | **NOT EXAMINED** |
| `Door List.AutoRemoveKey` | BYTE | **NOT EXAMINED** |
| `Door List.CloseLockDC` | BYTE | **NOT EXAMINED** |
| `Door List.Commandable` | BYTE | **NOT EXAMINED** |
| `Door List.Conversation` | CResRef | **NOT EXAMINED** |
| `Door List.CurrentHP` | SHORT | **NOT EXAMINED** |
| `Door List.Description` | CExoLocString | **NOT EXAMINED** |
| `Door List.DisarmDC` | BYTE | keeps `0` \[33\] |
| `Door List.Faction` | DWORD | **NOT EXAMINED** |
| `Door List.Fort` | BYTE | **NOT EXAMINED** |
| `Door List.GenericType` | BYTE | **NOT EXAMINED** |
| `Door List.HP` | SHORT | **NOT EXAMINED** |
| `Door List.Hardness` | BYTE | **NOT EXAMINED** |
| `Door List.KeyName` | CExoString | **NOT EXAMINED** |
| `Door List.KeyRequired` | BYTE | **NOT EXAMINED** |
| `Door List.LoadScreenID` | WORD | **NOT EXAMINED** |
| `Door List.LocName` | CExoLocString | **NOT EXAMINED** |
| `Door List.Lockable` | BYTE | **NOT EXAMINED** |
| `Door List.Locked` | BYTE | **NOT EXAMINED** |
| `Door List.Min1HP` | BYTE | **NOT EXAMINED** |
| `Door List.OnClick` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnClosed` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnDamaged` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnDeath` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnDialog` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnDisarm` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnFailToOpen` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnHeartbeat` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnLock` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnMeleeAttacked` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnOpen` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnSpellCastAt` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnTrapTriggered` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnUnlock` | CResRef | keeps `"default"` \[33\] |
| `Door List.OnUserDefined` | CResRef | keeps `"default"` \[33\] |
| `Door List.OpenLockDC` | BYTE | **NOT EXAMINED** |
| `Door List.OpenState` | BYTE | **NOT EXAMINED** |
| `Door List.Plot` | BYTE | **NOT EXAMINED** |
| `Door List.Portrait` | CResRef | **NOT EXAMINED** |
| `Door List.PortraitId` | WORD | stamps `65535` \[34\] |
| `Door List.Ref` | BYTE | **NOT EXAMINED** |
| `Door List.SecretDoorDC` | BYTE | **NOT EXAMINED** |
| `Door List.Static` | BYTE | **NOT EXAMINED** |
| `Door List.TrapDetectDC` | BYTE | keeps `0` \[33\] |
| `Door List.TrapDetectable` | BYTE | keeps `1` \[33\] |
| `Door List.TrapDisarmable` | BYTE | keeps `1` \[33\] |
| `Door List.TrapFlag` | BYTE | keeps `0` \[33\] |
| `Door List.TrapOneShot` | BYTE | keeps `1` \[33\] |
| `Door List.TrapType` | BYTE | keeps `255` \[33\] |
| `Door List.Will` | BYTE | **NOT EXAMINED** |
| `Placeable List` | List | not one constant \[15\] |
| `Placeable List.Appearance` | DWORD | **NOT EXAMINED** |
| `Placeable List.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Placeable List.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Placeable List.Bearing` | FLOAT | **NOT EXAMINED** |
| `Placeable List.X` | FLOAT | **NOT EXAMINED** |
| `Placeable List.Y` | FLOAT | **NOT EXAMINED** |
| `Placeable List.Z` | FLOAT | **NOT EXAMINED** |
| `Placeable List.Animation` | INT | **NOT EXAMINED** |
| `Placeable List.AutoRemoveKey` | BYTE | **NOT EXAMINED** |
| `Placeable List.BodyBag` | BYTE | **NOT EXAMINED** |
| `Placeable List.CloseLockDC` | BYTE | **NOT EXAMINED** |
| `Placeable List.Commandable` | BYTE | **NOT EXAMINED** |
| `Placeable List.Conversation` | CResRef | **NOT EXAMINED** |
| `Placeable List.CurrentHP` | SHORT | **NOT EXAMINED** |
| `Placeable List.Description` | CExoLocString | **NOT EXAMINED** |
| `Placeable List.DieWhenEmpty` | BYTE | **NOT EXAMINED** |
| `Placeable List.DisarmDC` | BYTE | stamps `0` \[35\] |
| `Placeable List.Faction` | DWORD | **NOT EXAMINED** |
| `Placeable List.Fort` | BYTE | **NOT EXAMINED** |
| `Placeable List.GroundPile` | BYTE | **NOT EXAMINED** |
| `Placeable List.HP` | SHORT | **NOT EXAMINED** |
| `Placeable List.Hardness` | BYTE | **NOT EXAMINED** |
| `Placeable List.HasInventory` | BYTE | **NOT EXAMINED** |
| `Placeable List.IsBodyBag` | BYTE | **NOT EXAMINED** |
| `Placeable List.IsBodyBagVisible` | BYTE | **NOT EXAMINED** |
| `Placeable List.IsCorpse` | BYTE | **NOT EXAMINED** |
| `Placeable List.KeyName` | CExoString | **NOT EXAMINED** |
| `Placeable List.KeyRequired` | BYTE | **NOT EXAMINED** |
| `Placeable List.LightState` | BYTE | **NOT EXAMINED** |
| `Placeable List.LocName` | CExoLocString | **NOT EXAMINED** |
| `Placeable List.Lockable` | BYTE | **NOT EXAMINED** |
| `Placeable List.Locked` | BYTE | **NOT EXAMINED** |
| `Placeable List.Min1HP` | BYTE | **NOT EXAMINED** |
| `Placeable List.OnClosed` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnDamaged` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnDeath` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnDialog` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnDisarm` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnEndDialogue` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnHeartbeat` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnInvDisturbed` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnLock` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnMeleeAttacked` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnOpen` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnSpellCastAt` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnTrapTriggered` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnUnlock` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnUsed` | CResRef | stamps `""` \[35\] |
| `Placeable List.OnUserDefined` | CResRef | stamps `""` \[35\] |
| `Placeable List.Open` | BYTE | **NOT EXAMINED** |
| `Placeable List.OpenLockDC` | BYTE | **NOT EXAMINED** |
| `Placeable List.PartyInteract` | BYTE | **NOT EXAMINED** |
| `Placeable List.Plot` | BYTE | **NOT EXAMINED** |
| `Placeable List.Portrait` | CResRef | stamps `""` \[36\] |
| `Placeable List.PortraitId` | WORD | stamps `65535` \[37\] |
| `Placeable List.Ref` | BYTE | **NOT EXAMINED** |
| `Placeable List.Static` | BYTE | **NOT EXAMINED** |
| `Placeable List.Tag` | CExoString | **NOT EXAMINED** |
| `Placeable List.TrapDetectDC` | BYTE | stamps `0` \[35\] |
| `Placeable List.TrapDetectable` | BYTE | stamps `0` \[35\] |
| `Placeable List.TrapDisarmable` | BYTE | stamps `0` \[35\] |
| `Placeable List.TrapFlag` | BYTE | stamps `0` \[35\] |
| `Placeable List.TrapOneShot` | BYTE | stamps `0` \[35\] |
| `Placeable List.TrapType` | BYTE | keeps `255` \[35\] |
| `Placeable List.Useable` | BYTE | **NOT EXAMINED** |
| `Placeable List.Will` | BYTE | **NOT EXAMINED** |
| `WaypointList` | List | not one constant \[15\] |
| `WaypointList.Tag` | CExoString | stamps `""` \[38\] |
| `WaypointList.LocalizedName` | CExoLocString | stamps `empty` \[38\] |
| `WaypointList.Commandable` | BYTE | **NOT EXAMINED** |
| `WaypointList.HasMapNote` | BYTE | keeps `0` \[39\] |
| `WaypointList.MapNote` | CExoLocString | keeps `empty` \[39\] |
| `WaypointList.MapNoteEnabled` | BYTE | stamps `0` \[40\] |
| `WaypointList.XOrientation` | FLOAT | not one constant \[41\] |
| `WaypointList.YOrientation` | FLOAT | not one constant \[41\] |
| `WaypointList.ZOrientation` | FLOAT | not one constant \[41\] |
| `WaypointList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `WaypointList.XPosition` | FLOAT | stamps `0.0` \[42\] |
| `WaypointList.YPosition` | FLOAT | stamps `0.0` \[42\] |
| `WaypointList.ZPosition` | FLOAT | stamps `0.0` \[42\] |
| `SoundList` | List | not one constant \[15\] |
| `SoundList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `SoundList.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `SoundList.GeneratedType` | DWORD | **NOT EXAMINED** |
| `SoundList.XPosition` | FLOAT | **NOT EXAMINED** |
| `SoundList.YPosition` | FLOAT | **NOT EXAMINED** |
| `SoundList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `SoundList.Active` | BYTE | **NOT EXAMINED** |
| `SoundList.Commandable` | BYTE | **NOT EXAMINED** |
| `SoundList.Continuous` | BYTE | **NOT EXAMINED** |
| `SoundList.FixedVariance` | FLOAT | **NOT EXAMINED** |
| `SoundList.Hours` | DWORD | **NOT EXAMINED** |
| `SoundList.Interval` | DWORD | **NOT EXAMINED** |
| `SoundList.IntervalVrtn` | DWORD | **NOT EXAMINED** |
| `SoundList.Looping` | BYTE | **NOT EXAMINED** |
| `SoundList.MaxDistance` | FLOAT | **NOT EXAMINED** |
| `SoundList.MinDistance` | FLOAT | **NOT EXAMINED** |
| `SoundList.PitchVariation` | FLOAT | **NOT EXAMINED** |
| `SoundList.Positional` | BYTE | **NOT EXAMINED** |
| `SoundList.Random` | BYTE | **NOT EXAMINED** |
| `SoundList.RandomPosition` | BYTE | **NOT EXAMINED** |
| `SoundList.RandomRangeX` | FLOAT | **NOT EXAMINED** |
| `SoundList.RandomRangeY` | FLOAT | **NOT EXAMINED** |
| `SoundList.Sounds` | List | **NOT EXAMINED** |
| `SoundList.Sounds.Sound` | CResRef | **NOT EXAMINED** |
| `SoundList.Tag` | CExoString | **NOT EXAMINED** |
| `SoundList.Times` | BYTE | **NOT EXAMINED** |
| `SoundList.Volume` | BYTE | **NOT EXAMINED** |
| `SoundList.VolumeVrtn` | BYTE | **NOT EXAMINED** |
| `TriggerList` | List | not one constant \[15\] |
| `TriggerList.XOrientation` | FLOAT | **NOT EXAMINED** |
| `TriggerList.YOrientation` | FLOAT | **NOT EXAMINED** |
| `TriggerList.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `TriggerList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `TriggerList.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `TriggerList.LinkedToModule` | CResRef | not one constant \[43\] |
| `TriggerList.TransitionDestin` | CExoLocString | keeps `empty` \[32\] |
| `TriggerList.LinkedTo` | CExoString | not one constant \[43\] |
| `TriggerList.LinkedToFlags` | BYTE | not one constant \[43\] |
| `TriggerList.XPosition` | FLOAT | **NOT EXAMINED** |
| `TriggerList.YPosition` | FLOAT | **NOT EXAMINED** |
| `TriggerList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `TriggerList.Geometry` | List | not one constant \[44\] |
| `TriggerList.Geometry.PointX` | FLOAT | **NOT EXAMINED** |
| `TriggerList.Geometry.PointY` | FLOAT | **NOT EXAMINED** |
| `TriggerList.Geometry.PointZ` | FLOAT | **NOT EXAMINED** |
| `TriggerList.AutoRemoveKey` | BYTE | **NOT EXAMINED** |
| `TriggerList.Commandable` | BYTE | **NOT EXAMINED** |
| `TriggerList.CreatorId` | DWORD | **NOT EXAMINED** |
| `TriggerList.Cursor` | BYTE | **NOT EXAMINED** |
| `TriggerList.Faction` | DWORD | **NOT EXAMINED** |
| `TriggerList.HighlightHeight` | FLOAT | **NOT EXAMINED** |
| `TriggerList.KeyName` | CExoString | **NOT EXAMINED** |
| `TriggerList.LoadScreenID` | WORD | **NOT EXAMINED** |
| `TriggerList.LocalizedName` | CExoLocString | **NOT EXAMINED** |
| `TriggerList.OnClick` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.OnDisarm` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.OnTrapTriggered` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.Portrait` | CResRef | stamps `""` \[46\] |
| `TriggerList.PortraitId` | WORD | stamps `65535` \[47\] |
| `TriggerList.ScriptHeartbeat` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.ScriptOnEnter` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.ScriptOnExit` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.ScriptUserDefine` | CResRef | keeps `"default"` \[45\] |
| `TriggerList.SetByPlayerParty` | BYTE | **NOT EXAMINED** |
| `TriggerList.TrapDetectable` | BYTE | stamps `0` \[45\] |
| `TriggerList.TrapDisarmable` | BYTE | stamps `0` \[45\] |
| `TriggerList.TrapOneShot` | BYTE | keeps `1` \[45\] |
| `TriggerList.TrapType` | BYTE | keeps `255` \[45\] |
| `TriggerList.Type` | INT | **NOT EXAMINED** |
| `StoreList` | List | not one constant \[15\] |
| `StoreList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `StoreList.ResRef` | CResRef | **NOT EXAMINED** |
| `StoreList.XOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.YOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.XPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.YPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.BuySellFlag` | BYTE | keeps `3` \[48\] |
| `StoreList.Commandable` | BYTE | **NOT EXAMINED** |
| `StoreList.ItemList` | List | not one constant \[49\] |
| `StoreList.ItemList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `StoreList.ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `StoreList.ItemList.XPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.YPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.ZPosition` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.XOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.YOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** |
| `StoreList.ItemList.AddCost` | DWORD | keeps `0` \[19\] |
| `StoreList.ItemList.BaseItem` | INT | keeps `30` \[19\] |
| `StoreList.ItemList.Charges` | BYTE | stamps `50` \[20\] |
| `StoreList.ItemList.Cost` | DWORD | **NOT EXAMINED** |
| `StoreList.ItemList.DELETING` | BYTE | keeps `0` \[19\] |
| `StoreList.ItemList.DescIdentified` | CExoLocString | keeps `empty` \[19\] |
| `StoreList.ItemList.Description` | CExoLocString | keeps `empty` \[19\] |
| `StoreList.ItemList.Dropable` | BYTE | stamps `0` \[21\] |
| `StoreList.ItemList.Identified` | BYTE | stamps `1` \[22\] |
| `StoreList.ItemList.LocalizedName` | CExoLocString | keeps `empty` \[19\] |
| `StoreList.ItemList.MaxCharges` | BYTE | not one constant \[23\] |
| `StoreList.ItemList.ModelVariation` | BYTE | not one constant \[24\] |
| `StoreList.ItemList.NewItem` | BYTE | keeps `0` \[19\] |
| `StoreList.ItemList.NonEquippable` | BYTE | keeps `0` \[19\] |
| `StoreList.ItemList.Pickpocketable` | BYTE | stamps `0` \[21\] |
| `StoreList.ItemList.Plot` | BYTE | keeps `0` \[19\] |
| `StoreList.ItemList.PropertiesList` | List | not one constant \[25\] |
| `StoreList.ItemList.PropertiesList.PropertyName` **(required)** | WORD | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.Subtype` **(required)** | WORD | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.CostTable` **(required)** | BYTE | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.CostValue` **(required)** | WORD | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.Param1` **(required)** | BYTE | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.Param1Value` **(required)** | BYTE | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.ChanceAppear` **(required)** | BYTE | whatever the memory held \[26\] |
| `StoreList.ItemList.PropertiesList.Useable` | BYTE | not one constant \[27\] |
| `StoreList.ItemList.PropertiesList.UsesPerDay` | BYTE | stamps `0` \[28\] |
| `StoreList.ItemList.PropertiesList.UpgradeType` | BYTE | stamps `0` \[28\] |
| `StoreList.ItemList.StackSize` | WORD | keeps `1` \[19\] |
| `StoreList.ItemList.Stolen` | BYTE | keeps `0` \[19\] |
| `StoreList.ItemList.Tag` | CExoString | keeps `""` \[19\] |
| `StoreList.ItemList.Upgrades` | DWORD | keeps `0` \[19\] |
| `StoreList.LocName` | CExoLocString | stamps `empty` \[50\] |
| `StoreList.MarkDown` | INT | stamps `0` \[50\] |
| `StoreList.MarkUp` | INT | stamps `0` \[50\] |
| `StoreList.OnOpenStore` | CResRef | stamps `""` \[50\] |
| `StoreList.Tag` | CExoString | stamps `""` \[50\] |
| `Encounter List` | List | not one constant \[15\] |
| `Encounter List.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `Encounter List.TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Encounter List.XPosition` | FLOAT | keeps `0.0` \[51\] |
| `Encounter List.YPosition` | FLOAT | keeps `0.0` \[51\] |
| `Encounter List.ZPosition` | FLOAT | keeps `0.0` \[51\] |
| `Encounter List.Geometry` | List | not one constant \[52\] |
| `Encounter List.Geometry.X` | FLOAT | **NOT EXAMINED** |
| `Encounter List.Geometry.Y` | FLOAT | **NOT EXAMINED** |
| `Encounter List.Geometry.Z` | FLOAT | **NOT EXAMINED** |
| `Encounter List.SpawnPointList` | List | not one constant \[53\] |
| `Encounter List.SpawnPointList.X` | FLOAT | **NOT EXAMINED** |
| `Encounter List.SpawnPointList.Y` | FLOAT | **NOT EXAMINED** |
| `Encounter List.SpawnPointList.Z` | FLOAT | **NOT EXAMINED** |
| `Encounter List.SpawnPointList.Orientation` | FLOAT | **NOT EXAMINED** |
| `AreaEffectList` | List | not one constant \[15\] |
| `AreaEffectList.Tag` | CExoString | stamps `""` \[54\] |
| `AreaEffectList.AreaEffectId` | INT | stamps `0` \[55\] |
| `AreaEffectList.SpellId` | DWORD | stamps `0` \[55\] |
| `AreaEffectList.SpellSaveDC` | INT | stamps `0` \[55\] |
| `AreaEffectList.SpellLevel` | INT | stamps `0` \[54\] |
| `AreaEffectList.MetaMagicType` | BYTE | stamps `0` \[54\] |
| `AreaEffectList.Shape` | BYTE | stamps `0` \[54\] |
| `AreaEffectList.Radius` | FLOAT | not one constant \[56\] |
| `AreaEffectList.Length` | FLOAT | not one constant \[56\] |
| `AreaEffectList.Width` | FLOAT | not one constant \[56\] |
| `AreaEffectList.CreatorId` | DWORD | stamps `0` \[55\] |
| `AreaEffectList.LinkedToObject` | DWORD | stamps `0` \[55\] |
| `AreaEffectList.LastEntered` | DWORD | stamps `0` \[55\] |
| `AreaEffectList.LastLeft` | DWORD | stamps `0` \[55\] |
| `AreaEffectList.Duration` | DWORD | stamps `0` \[54\] |
| `AreaEffectList.DurationType` | BYTE | stamps `0` \[55\] |
| `AreaEffectList.LastHrtbtDay` | DWORD | stamps `0` \[54\] |
| `AreaEffectList.LastHrtbtTime` | DWORD | stamps `0` \[54\] |
| `AreaEffectList.ObjectId` | DWORD | stamps `2130706432` \[16\] |
| `AreaEffectList.OrientationX` | FLOAT | not one constant \[57\] |
| `AreaEffectList.OrientationY` | FLOAT | not one constant \[57\] |
| `AreaEffectList.OrientationZ` | FLOAT | not one constant \[57\] |
| `AreaEffectList.PositionX` | FLOAT | stamps `0.0` \[54\] |
| `AreaEffectList.PositionY` | FLOAT | stamps `0.0` \[54\] |
| `AreaEffectList.PositionZ` | FLOAT | stamps `0.0` \[54\] |
| `AreaProperties` | Struct | **NOT EXAMINED** |
| `AreaProperties.Unescapable` | BYTE | **NOT EXAMINED** |
| `AreaProperties.MusicDelay` | INT | keeps `5000` \[58\] |
| `AreaProperties.MusicDay` | INT | keeps `2` \[58\] |
| `AreaProperties.MusicNight` | INT | keeps `3` \[58\] |
| `AreaProperties.MusicBattle` | INT | keeps `1` \[58\] |
| `AreaProperties.AmbientSndDay` | INT | keeps `1` \[58\] |
| `AreaProperties.AmbientSndNight` | INT | keeps `2` \[58\] |
| `AreaProperties.AmbientSndDayVol` | INT | keeps `0` \[58\] |
| `AreaProperties.AmbientSndNitVol` | INT | keeps `0` \[58\] |
| `AreaMap` | Struct | **NOT EXAMINED** |
| `AreaMap.AreaMapResX` | INT | **NOT EXAMINED** |
| `AreaMap.AreaMapResY` | INT | **NOT EXAMINED** |
| `AreaMap.AreaMapDataSize` | DWORD | **NOT EXAMINED** |
| `AreaMap.AreaMapData` | VOID | **NOT EXAMINED** |
| `CameraList` | List | not one constant \[59\] |
| `CameraList.CameraID` | INT | stamps `-1` \[60\] |
| `CameraList.Position` | Vector3 | stamps `(0.0, 0.0, 0.0)` \[61\] |
| `CameraList.Orientation` | Vector4 | stamps `(1.0, 0.0, 0.0, 0.0)` \[62\] |
| `CameraList.Pitch` | FLOAT | stamps `0.0` \[63\] |
| `CameraList.Height` | FLOAT | stamps `0.0` \[63\] |
| `CameraList.FieldOfView` | FLOAT | stamps `55.0` \[64\] |
| `CameraList.MicRange` | FLOAT | stamps `0.0` \[63\] |
| `VarTable` | List | **NOT EXAMINED** |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. a templated placement takes its tag from the blueprint, which the placement cannot override
2. a waypoint has no rendered model to select, and no waypoint load path reads the field
3. a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread
4. a waypoint has no transition capability, so there is nothing for a destination tag to name
5. no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call
6. the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path
7. [git.md](git.md): nothing reads this back, so there is no absent-value for a reader to hold
8. no path populates it, fresh creation included, so it is dead in this build regardless of load versus save
9. the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label
10. the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held
11. [git.md](git.md): the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held
12. written both here and at the GIT's top level, and only the top-level copy is ever consulted
13. [git.md](git.md): written both here and at the GIT's top level, and only the top-level copy is ever consulted
14. [git.md](git.md): SaveGIT never emits this field, confirmed by inspecting a real save file's GIT struct directly; every save relies entirely on the loader's own hardcoded default of 0
15. git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first
16. [git.md](git.md): every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms
17. [utc.md](utc.md): an absent or empty KnownList0 simply leaves that class with zero known powers, no abort
18. [utc.md](utc.md): a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op
19. [uti.md](uti.md): most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member
20. [uti.md](uti.md): Charges falls back to the constant 50, which MaxCharges then chains off
21. [uti.md](uti.md): the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent
22. [uti.md](uti.md): Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags
23. [uti.md](uti.md): MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent
24. [uti.md](uti.md): an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal
25. [uti.md](uti.md): a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all
26. [uti.md](uti.md): each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide
27. [uti.md](uti.md): when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal
28. [uti.md](uti.md): Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent
29. [utc.md](utc.md): a genuinely absent FeatList and a present-but-empty one hit the exact same skip and are behaviourally identical, both leaving the object's existing feats untouched
30. [utc.md](utc.md): PortraitId uses a literal sentinel default of 0xFFFF, not a carry-over
31. [utd.md](utd.md): one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken
32. [utt.md](utt.md): TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction
33. [utd.md](utd.md): CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does
34. [utd.md](utd.md): an absent PortraitId defaults to the literal sentinel 0xFFFF, the same as UTC/UTT/UTP; there is a single read site for doors, so this is the one and only default
35. [utp.md](utp.md): CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does
36. [utp.md](utp.md): an absent PortraitId defaults to the literal sentinel 0xFFFF which routes to the string Portrait branch, and Portrait itself defaults to an empty resref when also absent
37. [utp.md](utp.md): an absent PortraitId defaults to the literal sentinel 0xFFFF, the same unconditional literal UTC and UTT use for the same field
38. [utw.md](utw.md): both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value
39. [utw.md](utw.md): absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, MapNote empty)
40. [utw.md](utw.md): MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked
41. [utw.md](utw.md): below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal
42. [utw.md](utw.md): LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward
43. [utt.md](utt.md): falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place
44. [utt.md](utt.md): the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it
45. [utt.md](utt.md): CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically
46. [utt.md](utt.md): Portrait defaults to an empty resref, and LoadTrigger reads it a second time unconditionally so that second read determines the final value
47. [utt.md](utt.md): PortraitId is an unconditional literal 0xFFFF on absence, which lands squarely in the already-documented >= 0xFFFE use string Portrait range
48. [utm.md](utm.md): BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed
49. [utm.md](utm.md): LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared
50. [utm.md](utm.md): Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward
51. [ute.md](ute.md): ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does
52. [ute.md](ute.md): the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built
53. [ute.md](ute.md): only reloaded if present and non-empty; omitting it leaves that list exactly as it already was, empty on a freshly built encounter
54. [git.md](git.md): the area-of-effect table gives this field's load default directly
55. [git.md](git.md): a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to
56. [git.md](git.md): read and written only under the matching Shape, so a file with the other shape never reaches this read at all
57. [git.md](git.md): normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps
58. [git.md](git.md): the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback
59. git.md:114: LoadPlaceableCameras is the one dispatcher that skips the success-flag check, but what it overwrites unconditionally is a client-side camera counter rather than the list, and no per-camera data reaches anything because SetPlaceableCamera never runs at a count of zero; an absent CameraList is still a no-op for a file projection
60. [git.md](git.md): CameraID defaults to -1, confirmed directly against the read call; an entry left there is unreachable by the script-side camera-id lookup rather than treated as a sentinel
61. [git.md](git.md): Position defaults to the literal zero vector, unconditional
62. [git.md](git.md): Orientation defaults to the literal identity quaternion (w=1, x=0, y=0, z=0), unconditional, with w in slot 0 of a GFF Vector4
63. [git.md](git.md): Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over
64. [git.md](git.md): FieldOfView defaults to 55.0, confirmed directly against the binary
