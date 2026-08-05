<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `CurrentWeather` | BYTE | reads it | **NOT EXAMINED** |  |
| `WeatherStarted` | BYTE | reads it | **NOT EXAMINED** |  |
| `UseTemplates` | BYTE | reads it | stamps `0` | [1] |
| `Creature List` | List | reads it | not one constant | [2] |
| `Creature List.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Creature List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.AIState` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.Age` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.AmbientAnimState` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Animation` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.Appearance_Head` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Appearance_Type` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.AreaId` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.ArmorClass` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.BodyBag` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Cha` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.ChallengeRating` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList` | List | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList.Class` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList.ClassLevel` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList.KnownList0` | List | reads it | not one constant | [4] |
| `Creature List.ClassList.KnownList0.Spell` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList.SpellsPerDayList` | List | reads it | not one constant | [5] |
| `Creature List.ClassList.SpellsPerDayList.NumSpellsLeft` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Color_Hair` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Color_Skin` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Color_Tattoo1` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Color_Tattoo2` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Con` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Conversation` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.CreatnScrptFird` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.CreatureSize` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.CurrentForce` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.CurrentHitPoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.DeadSelectable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Deity` | CExoString | reads it | **NOT EXAMINED** |  |
| `Creature List.Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Creature List.DetectMode` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Dex` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Disarmable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.DuplicatingHead` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList` | List | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Creature List.Equip_ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.AddCost` | DWORD | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.BaseItem` | INT | reads it | keeps `30` | [6] |
| `Creature List.Equip_ItemList.Charges` | BYTE | reads it | stamps `50` | [7] |
| `Creature List.Equip_ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.DELETING` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.Description` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.Dropable` | BYTE | reads it | stamps `0` | [8] |
| `Creature List.Equip_ItemList.Identified` | BYTE | reads it | stamps `1` | [9] |
| `Creature List.Equip_ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.MaxCharges` | BYTE | reads it | not one constant | [10] |
| `Creature List.Equip_ItemList.ModelVariation` | BYTE | reads it | not one constant | [11] |
| `Creature List.Equip_ItemList.NewItem` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.NonEquippable` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | [8] |
| `Creature List.Equip_ItemList.Plot` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.PropertiesList` | List | reads it | not one constant | [12] |
| `Creature List.Equip_ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | [14] |
| `Creature List.Equip_ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | [15] |
| `Creature List.Equip_ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | [15] |
| `Creature List.Equip_ItemList.StackSize` | WORD | reads it | keeps `1` | [6] |
| `Creature List.Equip_ItemList.Stolen` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.Equip_ItemList.Tag` | CExoString | reads it | keeps `""` | [6] |
| `Creature List.Equip_ItemList.Upgrades` | DWORD | reads it | keeps `0` | [6] |
| `Creature List.Experience` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.FactionID` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.FeatList` | List | reads it | not one constant | [16] |
| `Creature List.FeatList.Feat` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.FirstName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Creature List.ForcePoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.FortSaveThrow` | CHAR | reads it | **NOT EXAMINED** |  |
| `Creature List.Gender` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Gold` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.GoodEvil` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.HitPoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.Int` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Interruptable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.IsDestroyable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.IsPC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.IsRaiseable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList` | List | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Creature List.ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.AddCost` | DWORD | reads it | keeps `0` | [6] |
| `Creature List.ItemList.BaseItem` | INT | reads it | keeps `30` | [6] |
| `Creature List.ItemList.Charges` | BYTE | reads it | stamps `50` | [7] |
| `Creature List.ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.DELETING` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.ItemList.Description` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.ItemList.Dropable` | BYTE | reads it | stamps `0` | [8] |
| `Creature List.ItemList.Identified` | BYTE | reads it | stamps `1` | [9] |
| `Creature List.ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | [6] |
| `Creature List.ItemList.MaxCharges` | BYTE | reads it | not one constant | [10] |
| `Creature List.ItemList.ModelVariation` | BYTE | reads it | not one constant | [11] |
| `Creature List.ItemList.NewItem` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.ItemList.NonEquippable` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | [8] |
| `Creature List.ItemList.Plot` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.ItemList.PropertiesList` | List | reads it | not one constant | [12] |
| `Creature List.ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | [14] |
| `Creature List.ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | [15] |
| `Creature List.ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | [15] |
| `Creature List.ItemList.StackSize` | WORD | reads it | keeps `1` | [6] |
| `Creature List.ItemList.Stolen` | BYTE | reads it | keeps `0` | [6] |
| `Creature List.ItemList.Tag` | CExoString | reads it | keeps `""` | [6] |
| `Creature List.ItemList.Upgrades` | DWORD | reads it | keeps `0` | [6] |
| `Creature List.JoiningXP` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.LastName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Creature List.Listening` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.MClassLevUpIn` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.MaxForcePoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.MaxHitPoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.Min1HP` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.MovementRate` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.NaturalAC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.NotReorienting` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.PM_IsDisguised` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.PartyInteract` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Phenotype` | INT | reads it | **NOT EXAMINED** |  |
| `Creature List.Plot` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.PortraitId` | WORD | reads it | stamps `65535` | [17] |
| `Creature List.PregameCurrent` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.Race` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.RefSaveThrow` | CHAR | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptAttacked` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptDamaged` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptDeath` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptDialogue` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptDisturbed` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptEndDialogu` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptEndRound` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptHeartbeat` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptOnBlocked` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptOnNotice` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptRested` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptSpawn` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptSpellAt` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ScriptUserDefine` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.SkillList` | List | reads it | **NOT EXAMINED** |  |
| `Creature List.SkillList.Rank` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.SkillPoints` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.SoundSetFile` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.StartingPackage` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.StealthMode` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Str` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Subrace` | CExoString | reads it | **NOT EXAMINED** |  |
| `Creature List.SubraceIndex` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `Creature List.Tail` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.UseBackupHead` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.WillSaveThrow` | CHAR | reads it | **NOT EXAMINED** |  |
| `Creature List.Wings` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.Wis` | BYTE | reads it | **NOT EXAMINED** |  |
| `Creature List.fortbonus` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.refbonus` | SHORT | reads it | **NOT EXAMINED** |  |
| `Creature List.willbonus` | SHORT | reads it | **NOT EXAMINED** |  |
| `List` | List | reads it | not one constant | [2] |
| `List.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `List.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.AddCost` | DWORD | reads it | keeps `0` | [6] |
| `List.BaseItem` | INT | reads it | keeps `30` | [6] |
| `List.Charges` | BYTE | reads it | stamps `50` | [7] |
| `List.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `List.DELETING` | BYTE | reads it | keeps `0` | [6] |
| `List.DescIdentified` | CExoLocString | reads it | keeps `empty` | [6] |
| `List.Description` | CExoLocString | reads it | keeps `empty` | [6] |
| `List.Dropable` | BYTE | reads it | stamps `0` | [8] |
| `List.Identified` | BYTE | reads it | stamps `1` | [9] |
| `List.LocalizedName` | CExoLocString | reads it | keeps `empty` | [6] |
| `List.MaxCharges` | BYTE | reads it | not one constant | [10] |
| `List.ModelVariation` | BYTE | reads it | not one constant | [11] |
| `List.NewItem` | BYTE | reads it | keeps `0` | [6] |
| `List.NonEquippable` | BYTE | reads it | keeps `0` | [6] |
| `List.Pickpocketable` | BYTE | reads it | stamps `0` | [8] |
| `List.Plot` | BYTE | reads it | keeps `0` | [6] |
| `List.PropertiesList` | List | reads it | not one constant | [12] |
| `List.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Useable` | BYTE | reads it | not one constant | [14] |
| `List.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | [15] |
| `List.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | [15] |
| `List.StackSize` | WORD | reads it | keeps `1` | [6] |
| `List.Stolen` | BYTE | reads it | keeps `0` | [6] |
| `List.Tag` | CExoString | reads it | keeps `""` | [6] |
| `List.Upgrades` | DWORD | reads it | keeps `0` | [6] |
| `Door List` | List | reads it | not one constant | [2] |
| `Door List.Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `Door List.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Door List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Door List.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `Door List.LinkedToModule` | CResRef | reads it | not one constant | [18] |
| `Door List.LinkedTo` | CExoString | reads it | not one constant | [18] |
| `Door List.LinkedToFlags` | BYTE | reads it | not one constant | [18] |
| `Door List.TransitionDestin` | CExoLocString | reads it | keeps `empty` | [19] |
| `Door List.Bearing` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Door List.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Door List.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Door List.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Door List.AutoRemoveKey` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.CloseLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Conversation` | CResRef | reads it | **NOT EXAMINED** |  |
| `Door List.CurrentHP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Door List.Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Door List.DisarmDC` | BYTE | reads it | keeps `0` | [20] |
| `Door List.Faction` | DWORD | reads it | **NOT EXAMINED** |  |
| `Door List.Fort` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.GenericType` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.HP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Door List.Hardness` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.KeyName` | CExoString | reads it | **NOT EXAMINED** |  |
| `Door List.KeyRequired` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.LoadScreenID` | WORD | reads it | **NOT EXAMINED** |  |
| `Door List.LocName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Door List.Lockable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Locked` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Min1HP` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.OnClick` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnClosed` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnDamaged` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnDeath` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnDialog` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnDisarm` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnFailToOpen` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnHeartbeat` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnLock` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnMeleeAttacked` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnOpen` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnSpellCastAt` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnTrapTriggered` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnUnlock` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OnUserDefined` | CResRef | reads it | keeps `"default"` | [20] |
| `Door List.OpenLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.OpenState` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Plot` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Portrait` | CResRef | reads it | **NOT EXAMINED** |  |
| `Door List.PortraitId` | WORD | reads it | stamps `65535` | [21] |
| `Door List.Ref` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.SecretDoorDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Static` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.TrapDetectDC` | BYTE | reads it | keeps `0` | [20] |
| `Door List.TrapDetectable` | BYTE | reads it | keeps `1` | [20] |
| `Door List.TrapDisarmable` | BYTE | reads it | keeps `1` | [20] |
| `Door List.TrapFlag` | BYTE | reads it | keeps `0` | [20] |
| `Door List.TrapOneShot` | BYTE | reads it | keeps `1` | [20] |
| `Door List.TrapType` | BYTE | reads it | keeps `255` | [20] |
| `Door List.Will` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List` | List | reads it | not one constant | [2] |
| `Placeable List.Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `Placeable List.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Placeable List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Placeable List.Bearing` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Placeable List.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Placeable List.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Placeable List.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Placeable List.Animation` | INT | reads it | **NOT EXAMINED** |  |
| `Placeable List.AutoRemoveKey` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.BodyBag` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.CloseLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Conversation` | CResRef | reads it | **NOT EXAMINED** |  |
| `Placeable List.CurrentHP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Placeable List.Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Placeable List.DieWhenEmpty` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.DisarmDC` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.Faction` | DWORD | reads it | **NOT EXAMINED** |  |
| `Placeable List.Fort` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.GroundPile` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.HP` | SHORT | reads it | **NOT EXAMINED** |  |
| `Placeable List.Hardness` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.HasInventory` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.IsBodyBag` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.IsBodyBagVisible` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.IsCorpse` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.KeyName` | CExoString | reads it | **NOT EXAMINED** |  |
| `Placeable List.KeyRequired` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.LightState` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.LocName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `Placeable List.Lockable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Locked` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Min1HP` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.OnClosed` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnDamaged` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnDeath` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnDialog` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnDisarm` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnEndDialogue` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnHeartbeat` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnInvDisturbed` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnLock` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnMeleeAttacked` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnOpen` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnSpellCastAt` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnTrapTriggered` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnUnlock` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnUsed` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.OnUserDefined` | CResRef | reads it | stamps `""` | [22] |
| `Placeable List.Open` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.OpenLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.PartyInteract` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Plot` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Portrait` | CResRef | reads it | stamps `""` | [23] |
| `Placeable List.PortraitId` | WORD | reads it | stamps `65535` | [24] |
| `Placeable List.Ref` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Static` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `Placeable List.TrapDetectDC` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.TrapDetectable` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.TrapDisarmable` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.TrapFlag` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.TrapOneShot` | BYTE | reads it | stamps `0` | [22] |
| `Placeable List.TrapType` | BYTE | reads it | keeps `255` | [22] |
| `Placeable List.Useable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Will` | BYTE | reads it | **NOT EXAMINED** |  |
| `WaypointList` | List | reads it | not one constant | [2] |
| `WaypointList.Appearance` | BYTE | never reads it: a waypoint has no rendered model to select, and no waypoint load path reads the field | **NOT EXAMINED** |  |
| `WaypointList.Description` | CExoLocString | never reads it: a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread | **NOT EXAMINED** |  |
| `WaypointList.Tag` | CExoString | reads it | stamps `""` | [25] |
| `WaypointList.LocalizedName` | CExoLocString | reads it | stamps `empty` | [25] |
| `WaypointList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `WaypointList.HasMapNote` | BYTE | reads it | keeps `0` | [26] |
| `WaypointList.MapNote` | CExoLocString | reads it | keeps `empty` | [26] |
| `WaypointList.MapNoteEnabled` | BYTE | reads it | stamps `0` | [27] |
| `WaypointList.XOrientation` | FLOAT | reads it | not one constant | [28] |
| `WaypointList.YOrientation` | FLOAT | reads it | not one constant | [28] |
| `WaypointList.ZOrientation` | FLOAT | reads it | not one constant | [28] |
| `WaypointList.LinkedTo` | CExoString | never reads it: a waypoint has no transition capability, so there is nothing for a destination tag to name | **NOT EXAMINED** |  |
| `WaypointList.TemplateResRef` | CResRef | never reads it: no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call | **NOT EXAMINED** |  |
| `WaypointList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `WaypointList.XPosition` | FLOAT | reads it | stamps `0.0` | [29] |
| `WaypointList.YPosition` | FLOAT | reads it | stamps `0.0` | [29] |
| `WaypointList.ZPosition` | FLOAT | reads it | stamps `0.0` | [29] |
| `SoundList` | List | reads it | not one constant | [2] |
| `SoundList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `SoundList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `SoundList.GeneratedType` | DWORD | reads it | **NOT EXAMINED** |  |
| `SoundList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.Active` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.Continuous` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.FixedVariance` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.Hours` | DWORD | reads it | **NOT EXAMINED** |  |
| `SoundList.Interval` | DWORD | reads it | **NOT EXAMINED** |  |
| `SoundList.IntervalVrtn` | DWORD | reads it | **NOT EXAMINED** |  |
| `SoundList.Looping` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.MaxDistance` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.MinDistance` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.PitchVariation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.Positional` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.Random` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.RandomPosition` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.RandomRangeX` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.RandomRangeY` | FLOAT | reads it | **NOT EXAMINED** |  |
| `SoundList.Sounds` | List | reads it | **NOT EXAMINED** |  |
| `SoundList.Sounds.Sound` | CResRef | reads it | **NOT EXAMINED** |  |
| `SoundList.Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `SoundList.Times` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.Volume` | BYTE | reads it | **NOT EXAMINED** |  |
| `SoundList.VolumeVrtn` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList` | List | reads it | not one constant | [2] |
| `TriggerList.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `TriggerList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `TriggerList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `TriggerList.LinkedToModule` | CResRef | reads it | not one constant | [30] |
| `TriggerList.TransitionDestin` | CExoLocString | reads it | keeps `empty` | [19] |
| `TriggerList.LinkedTo` | CExoString | reads it | not one constant | [30] |
| `TriggerList.LinkedToFlags` | BYTE | reads it | not one constant | [30] |
| `TriggerList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.Geometry` | List | reads it | not one constant | [31] |
| `TriggerList.Geometry.PointX` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.Geometry.PointY` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.Geometry.PointZ` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.AutoRemoveKey` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList.CreatorId` | DWORD | reads it | **NOT EXAMINED** |  |
| `TriggerList.Cursor` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList.Faction` | DWORD | reads it | **NOT EXAMINED** |  |
| `TriggerList.HighlightHeight` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.KeyName` | CExoString | reads it | **NOT EXAMINED** |  |
| `TriggerList.LoadScreenID` | WORD | reads it | **NOT EXAMINED** |  |
| `TriggerList.LocalizedName` | CExoLocString | reads it | **NOT EXAMINED** |  |
| `TriggerList.OnClick` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.OnDisarm` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.OnTrapTriggered` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.Portrait` | CResRef | reads it | stamps `""` | [33] |
| `TriggerList.PortraitId` | WORD | reads it | stamps `65535` | [34] |
| `TriggerList.ScriptHeartbeat` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.ScriptOnEnter` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.ScriptOnExit` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.ScriptUserDefine` | CResRef | reads it | keeps `"default"` | [32] |
| `TriggerList.SetByPlayerParty` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList.TrapDetectable` | BYTE | reads it | stamps `0` | [32] |
| `TriggerList.TrapDisarmable` | BYTE | reads it | stamps `0` | [32] |
| `TriggerList.TrapOneShot` | BYTE | reads it | keeps `1` | [32] |
| `TriggerList.TrapType` | BYTE | reads it | keeps `255` | [32] |
| `TriggerList.Type` | INT | reads it | **NOT EXAMINED** |  |
| `StoreList` | List | reads it | not one constant | [2] |
| `StoreList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `StoreList.ResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `StoreList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.BuySellFlag` | BYTE | reads it | keeps `3` | [35] |
| `StoreList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList` | List | reads it | not one constant | [36] |
| `StoreList.ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `StoreList.ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.AddCost` | DWORD | reads it | keeps `0` | [6] |
| `StoreList.ItemList.BaseItem` | INT | reads it | keeps `30` | [6] |
| `StoreList.ItemList.Charges` | BYTE | reads it | stamps `50` | [7] |
| `StoreList.ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.DELETING` | BYTE | reads it | keeps `0` | [6] |
| `StoreList.ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | [6] |
| `StoreList.ItemList.Description` | CExoLocString | reads it | keeps `empty` | [6] |
| `StoreList.ItemList.Dropable` | BYTE | reads it | stamps `0` | [8] |
| `StoreList.ItemList.Identified` | BYTE | reads it | stamps `1` | [9] |
| `StoreList.ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | [6] |
| `StoreList.ItemList.MaxCharges` | BYTE | reads it | not one constant | [10] |
| `StoreList.ItemList.ModelVariation` | BYTE | reads it | not one constant | [11] |
| `StoreList.ItemList.NewItem` | BYTE | reads it | keeps `0` | [6] |
| `StoreList.ItemList.NonEquippable` | BYTE | reads it | keeps `0` | [6] |
| `StoreList.ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | [8] |
| `StoreList.ItemList.Plot` | BYTE | reads it | keeps `0` | [6] |
| `StoreList.ItemList.PropertiesList` | List | reads it | not one constant | [12] |
| `StoreList.ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | [14] |
| `StoreList.ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | [15] |
| `StoreList.ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | [15] |
| `StoreList.ItemList.StackSize` | WORD | reads it | keeps `1` | [6] |
| `StoreList.ItemList.Stolen` | BYTE | reads it | keeps `0` | [6] |
| `StoreList.ItemList.Tag` | CExoString | reads it | keeps `""` | [6] |
| `StoreList.ItemList.Upgrades` | DWORD | reads it | keeps `0` | [6] |
| `StoreList.LocName` | CExoLocString | reads it | stamps `empty` | [37] |
| `StoreList.MarkDown` | INT | reads it | stamps `0` | [37] |
| `StoreList.MarkUp` | INT | reads it | stamps `0` | [37] |
| `StoreList.OnOpenStore` | CResRef | reads it | stamps `""` | [37] |
| `StoreList.Tag` | CExoString | reads it | stamps `""` | [37] |
| `Encounter List` | List | reads it | not one constant | [2] |
| `Encounter List.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `Encounter List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Encounter List.XPosition` | FLOAT | reads it | keeps `0.0` | [38] |
| `Encounter List.YPosition` | FLOAT | reads it | keeps `0.0` | [38] |
| `Encounter List.ZPosition` | FLOAT | reads it | keeps `0.0` | [38] |
| `Encounter List.Geometry` | List | reads it | not one constant | [39] |
| `Encounter List.Geometry.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList` | List | reads it | not one constant | [40] |
| `Encounter List.SpawnPointList.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Orientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `AreaEffectList` | List | reads it | not one constant | [2] |
| `AreaEffectList.Tag` | CExoString | reads it | stamps `""` | [41] |
| `AreaEffectList.AreaEffectId` | INT | reads it | stamps `0` | [42] |
| `AreaEffectList.SpellId` | DWORD | reads it | stamps `0` | [42] |
| `AreaEffectList.SpellSaveDC` | INT | reads it | stamps `0` | [42] |
| `AreaEffectList.SpellLevel` | INT | reads it | stamps `0` | [41] |
| `AreaEffectList.MetaMagicType` | BYTE | reads it | stamps `0` | [41] |
| `AreaEffectList.Shape` | BYTE | reads it | stamps `0` | [41] |
| `AreaEffectList.Radius` | FLOAT | reads it | not one constant | [43] |
| `AreaEffectList.Length` | FLOAT | reads it | not one constant | [43] |
| `AreaEffectList.Width` | FLOAT | reads it | not one constant | [43] |
| `AreaEffectList.CreatorId` | DWORD | reads it | stamps `0` | [42] |
| `AreaEffectList.LinkedToObject` | DWORD | reads it | stamps `0` | [42] |
| `AreaEffectList.LastEntered` | DWORD | reads it | stamps `0` | [42] |
| `AreaEffectList.LastLeft` | DWORD | reads it | stamps `0` | [42] |
| `AreaEffectList.Duration` | DWORD | reads it | stamps `0` | [41] |
| `AreaEffectList.DurationType` | BYTE | reads it | stamps `0` | [42] |
| `AreaEffectList.LastHrtbtDay` | DWORD | reads it | stamps `0` | [41] |
| `AreaEffectList.LastHrtbtTime` | DWORD | reads it | stamps `0` | [41] |
| `AreaEffectList.OnHeartbeat` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.OnUserDefined` | CResRef | writes it, never reads it back: no path populates it, fresh creation included, so it is dead in this build regardless of load versus save | not one constant | [44] |
| `AreaEffectList.OnObjEnter` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.OnObjExit` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.ObjectId` | DWORD | reads it | stamps `2130706432` | [3] |
| `AreaEffectList.OrientationX` | FLOAT | reads it | not one constant | [45] |
| `AreaEffectList.OrientationY` | FLOAT | reads it | not one constant | [45] |
| `AreaEffectList.OrientationZ` | FLOAT | reads it | not one constant | [45] |
| `AreaEffectList.PositionX` | FLOAT | reads it | stamps `0.0` | [41] |
| `AreaEffectList.PositionY` | FLOAT | reads it | stamps `0.0` | [41] |
| `AreaEffectList.PositionZ` | FLOAT | reads it | stamps `0.0` | [41] |
| `AreaProperties` | Struct | reads it | **NOT EXAMINED** |  |
| `AreaProperties.EnvAudio` | INT | never reads it: the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label | **NOT EXAMINED** |  |
| `AreaProperties.Unescapable` | BYTE | reads it | **NOT EXAMINED** |  |
| `AreaProperties.StealthXPMax` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPCurrent` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPLoss` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPEnabled` | BYTE | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.TransPending` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.TransPendNextID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.TransPendCurrID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.SunFogColor` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.MusicDelay` | INT | reads it | keeps `5000` | [48] |
| `AreaProperties.MusicDay` | INT | reads it | keeps `2` | [48] |
| `AreaProperties.MusicNight` | INT | reads it | keeps `3` | [48] |
| `AreaProperties.MusicBattle` | INT | reads it | keeps `1` | [48] |
| `AreaProperties.AmbientSndDay` | INT | reads it | keeps `1` | [48] |
| `AreaProperties.AmbientSndNight` | INT | reads it | keeps `2` | [48] |
| `AreaProperties.AmbientSndDayVol` | INT | reads it | keeps `0` | [48] |
| `AreaProperties.AmbientSndNitVol` | INT | reads it | keeps `0` | [48] |
| `AreaMap` | Struct | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResX` | INT | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResY` | INT | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapDataSize` | DWORD | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapData` | VOID | reads it | **NOT EXAMINED** |  |
| `CameraList` | List | reads it | not one constant | [49] |
| `CameraList.CameraID` | INT | reads it | stamps `-1` | [50] |
| `CameraList.Position` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | [51] |
| `CameraList.Orientation` | Quaternion | reads it | stamps `(1.0, 0.0, 0.0, 0.0)` | [52] |
| `CameraList.Pitch` | FLOAT | reads it | stamps `0.0` | [53] |
| `CameraList.Height` | FLOAT | reads it | stamps `0.0` | [53] |
| `CameraList.FieldOfView` | FLOAT | reads it | stamps `55.0` | [54] |
| `CameraList.MicRange` | FLOAT | reads it | stamps `0.0` | [53] |
| `VarTable` | List | reads it | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. git.md: SaveGIT never emits this field, confirmed by inspecting a real save file's GIT struct directly; every save relies entirely on the loader's own hardcoded default of 0
2. git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first
3. git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms
4. utc.md: an absent or empty KnownList0 simply leaves that class with zero known powers, no abort
5. utc.md: a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op
6. uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member
7. uti.md: Charges falls back to the constant 50, which MaxCharges then chains off
8. uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent
9. uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags
10. uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent
11. uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal
12. uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all
13. uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide
14. uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal
15. uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent
16. utc.md: a genuinely absent FeatList and a present-but-empty one hit the exact same skip and are behaviourally identical, both leaving the object's existing feats untouched
17. utc.md: PortraitId uses a literal sentinel default of 0xFFFF, not a carry-over
18. utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken
19. utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction
20. utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does
21. utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same as UTC/UTT/UTP; there is a single read site for doors, so this is the one and only default
22. utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does
23. utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF which routes to the string Portrait branch, and Portrait itself defaults to an empty resref when also absent
24. utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same unconditional literal UTC and UTT use for the same field
25. utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value
26. utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, MapNote empty)
27. utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked
28. utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal
29. utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward
30. utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place
31. utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it
32. utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically
33. utt.md: Portrait defaults to an empty resref, and LoadTrigger reads it a second time unconditionally so that second read determines the final value
34. utt.md: PortraitId is an unconditional literal 0xFFFF on absence, which lands squarely in the already-documented >= 0xFFFE use string Portrait range
35. utm.md: BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed
36. utm.md: LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared
37. utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward
38. ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does
39. ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built
40. ute.md: only reloaded if present and non-empty; omitting it leaves that list exactly as it already was, empty on a freshly built encounter
41. git.md: the area-of-effect table gives this field's load default directly
42. git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to
43. git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all
44. git.md: nothing reads this back, so there is no absent-value for a reader to hold
45. git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps
46. git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held
47. git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted
48. git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback
49. git.md:114: LoadPlaceableCameras is the one dispatcher that skips the success-flag check, but what it overwrites unconditionally is a client-side camera counter rather than the list, and no per-camera data reaches anything because SetPlaceableCamera never runs at a count of zero; an absent CameraList is still a no-op for a file projection
50. git.md: CameraID defaults to -1, confirmed directly against the read call; an entry left there is unreachable by the script-side camera-id lookup rather than treated as a sentinel
51. git.md: Position defaults to the literal zero vector, unconditional
52. git.md: Orientation defaults to the literal identity quaternion (w=1, x=0, y=0, z=0), unconditional, with w in slot 0 of a GFF Vector4
53. git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over
54. git.md: FieldOfView defaults to 55.0, confirmed directly against the binary
