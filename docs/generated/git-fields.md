<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `CurrentWeather` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `WeatherStarted` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `UseTemplates` | BYTE | **NOT EXAMINED** | stamps `0` | [1] |
| `Creature List` | List | **NOT EXAMINED** | not one constant | [2] |
| `Creature List.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Creature List.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.AIState` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Age` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.AmbientAnimState` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Animation` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Appearance_Head` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Appearance_Type` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.AreaId` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ArmorClass` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.BodyBag` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Cha` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ChallengeRating` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ClassList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ClassList.Class` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ClassList.ClassLevel` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ClassList.KnownList0` | List | **NOT EXAMINED** | not one constant | [4] |
| `Creature List.ClassList.KnownList0.Spell` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ClassList.SpellsPerDayList` | List | **NOT EXAMINED** | not one constant | [5] |
| `Creature List.ClassList.SpellsPerDayList.NumSpellsLeft` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Color_Hair` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Color_Skin` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Color_Tattoo1` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Color_Tattoo2` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Con` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Conversation` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.CreatnScrptFird` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.CreatureSize` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.CurrentForce` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.CurrentHitPoints` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.DeadSelectable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Deity` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Description` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.DetectMode` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Dex` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Disarmable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.DuplicatingHead` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Creature List.Equip_ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.AddCost` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.BaseItem` | INT | **NOT EXAMINED** | keeps `30` | [6] |
| `Creature List.Equip_ItemList.Charges` | BYTE | **NOT EXAMINED** | stamps `50` | [7] |
| `Creature List.Equip_ItemList.Cost` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.DELETING` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.DescIdentified` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.Description` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.Dropable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `Creature List.Equip_ItemList.Identified` | BYTE | **NOT EXAMINED** | stamps `1` | [9] |
| `Creature List.Equip_ItemList.LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.Equip_ItemList.MaxCharges` | BYTE | **NOT EXAMINED** | not one constant | [10] |
| `Creature List.Equip_ItemList.ModelVariation` | BYTE | **NOT EXAMINED** | not one constant | [11] |
| `Creature List.Equip_ItemList.NewItem` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.NonEquippable` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.Pickpocketable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `Creature List.Equip_ItemList.Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.PropertiesList` | List | **NOT EXAMINED** | not one constant | [12] |
| `Creature List.Equip_ItemList.PropertiesList.PropertyName` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Subtype` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.CostTable` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.CostValue` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Param1` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Param1Value` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.ChanceAppear` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.Equip_ItemList.PropertiesList.Useable` | BYTE | **NOT EXAMINED** | not one constant | [14] |
| `Creature List.Equip_ItemList.PropertiesList.UsesPerDay` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `Creature List.Equip_ItemList.PropertiesList.UpgradeType` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `Creature List.Equip_ItemList.StackSize` | WORD | **NOT EXAMINED** | keeps `1` | [6] |
| `Creature List.Equip_ItemList.Stolen` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Equip_ItemList.Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [6] |
| `Creature List.Equip_ItemList.Upgrades` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.Experience` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.FactionID` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.FeatList` | List | **NOT EXAMINED** | not one constant | [16] |
| `Creature List.FeatList.Feat` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.FirstName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ForcePoints` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.FortSaveThrow` | CHAR | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Gender` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Gold` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.GoodEvil` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.HitPoints` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Int` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Interruptable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.IsDestroyable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.IsPC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.IsRaiseable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Creature List.ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.AddCost` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.BaseItem` | INT | **NOT EXAMINED** | keeps `30` | [6] |
| `Creature List.ItemList.Charges` | BYTE | **NOT EXAMINED** | stamps `50` | [7] |
| `Creature List.ItemList.Cost` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ItemList.DELETING` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.DescIdentified` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.ItemList.Description` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.ItemList.Dropable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `Creature List.ItemList.Identified` | BYTE | **NOT EXAMINED** | stamps `1` | [9] |
| `Creature List.ItemList.LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `Creature List.ItemList.MaxCharges` | BYTE | **NOT EXAMINED** | not one constant | [10] |
| `Creature List.ItemList.ModelVariation` | BYTE | **NOT EXAMINED** | not one constant | [11] |
| `Creature List.ItemList.NewItem` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.NonEquippable` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.Pickpocketable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `Creature List.ItemList.Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.PropertiesList` | List | **NOT EXAMINED** | not one constant | [12] |
| `Creature List.ItemList.PropertiesList.PropertyName` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Subtype` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.CostTable` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.CostValue` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Param1` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Param1Value` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.ChanceAppear` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `Creature List.ItemList.PropertiesList.Useable` | BYTE | **NOT EXAMINED** | not one constant | [14] |
| `Creature List.ItemList.PropertiesList.UsesPerDay` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `Creature List.ItemList.PropertiesList.UpgradeType` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `Creature List.ItemList.StackSize` | WORD | **NOT EXAMINED** | keeps `1` | [6] |
| `Creature List.ItemList.Stolen` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.ItemList.Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [6] |
| `Creature List.ItemList.Upgrades` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `Creature List.JoiningXP` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.LastName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Listening` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.MClassLevUpIn` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.MaxForcePoints` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.MaxHitPoints` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Min1HP` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.MovementRate` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.NaturalAC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.NotReorienting` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.PM_IsDisguised` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.PartyInteract` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Phenotype` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Plot` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [17] |
| `Creature List.PregameCurrent` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Race` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.RefSaveThrow` | CHAR | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptAttacked` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptDamaged` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptDeath` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptDialogue` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptDisturbed` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptEndDialogu` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptEndRound` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptHeartbeat` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptOnBlocked` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptOnNotice` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptRested` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptSpawn` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptSpellAt` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.ScriptUserDefine` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.SkillList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.SkillList.Rank` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.SkillPoints` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.SoundSetFile` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.StartingPackage` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.StealthMode` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Str` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Subrace` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.SubraceIndex` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Tag` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Tail` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.UseBackupHead` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.WillSaveThrow` | CHAR | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Wings` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.Wis` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.fortbonus` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.refbonus` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Creature List.willbonus` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List` | List | **NOT EXAMINED** | not one constant | [2] |
| `List.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `List.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.AddCost` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `List.BaseItem` | INT | **NOT EXAMINED** | keeps `30` | [6] |
| `List.Charges` | BYTE | **NOT EXAMINED** | stamps `50` | [7] |
| `List.Cost` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `List.DELETING` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `List.DescIdentified` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `List.Description` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `List.Dropable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `List.Identified` | BYTE | **NOT EXAMINED** | stamps `1` | [9] |
| `List.LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `List.MaxCharges` | BYTE | **NOT EXAMINED** | not one constant | [10] |
| `List.ModelVariation` | BYTE | **NOT EXAMINED** | not one constant | [11] |
| `List.NewItem` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `List.NonEquippable` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `List.Pickpocketable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `List.Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `List.PropertiesList` | List | **NOT EXAMINED** | not one constant | [12] |
| `List.PropertiesList.PropertyName` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Subtype` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.CostTable` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.CostValue` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Param1` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Param1Value` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.ChanceAppear` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `List.PropertiesList.Useable` | BYTE | **NOT EXAMINED** | not one constant | [14] |
| `List.PropertiesList.UsesPerDay` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `List.PropertiesList.UpgradeType` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `List.StackSize` | WORD | **NOT EXAMINED** | keeps `1` | [6] |
| `List.Stolen` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `List.Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [6] |
| `List.Upgrades` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `Door List` | List | **NOT EXAMINED** | not one constant | [2] |
| `Door List.Appearance` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Door List.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `Door List.LinkedToModule` | CResRef | **NOT EXAMINED** | not one constant | [18] |
| `Door List.LinkedTo` | CExoString | **NOT EXAMINED** | not one constant | [18] |
| `Door List.LinkedToFlags` | BYTE | **NOT EXAMINED** | not one constant | [18] |
| `Door List.TransitionDestin` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [19] |
| `Door List.Bearing` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.AutoRemoveKey` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.CloseLockDC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Conversation` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.CurrentHP` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Description` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.DisarmDC` | BYTE | **NOT EXAMINED** | keeps `0` | [20] |
| `Door List.Faction` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Fort` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.GenericType` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.HP` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Hardness` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.KeyName` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.KeyRequired` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.LoadScreenID` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.LocName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Lockable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Locked` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Min1HP` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.OnClick` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnClosed` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnDamaged` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnDeath` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnDialog` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnDisarm` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnFailToOpen` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnHeartbeat` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnLock` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnMeleeAttacked` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnOpen` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnSpellCastAt` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnTrapTriggered` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnUnlock` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OnUserDefined` | CResRef | **NOT EXAMINED** | keeps `"default"` | [20] |
| `Door List.OpenLockDC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.OpenState` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Plot` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Portrait` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [21] |
| `Door List.Ref` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.SecretDoorDC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.Static` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Door List.TrapDetectDC` | BYTE | **NOT EXAMINED** | keeps `0` | [20] |
| `Door List.TrapDetectable` | BYTE | **NOT EXAMINED** | keeps `1` | [20] |
| `Door List.TrapDisarmable` | BYTE | **NOT EXAMINED** | keeps `1` | [20] |
| `Door List.TrapFlag` | BYTE | **NOT EXAMINED** | keeps `0` | [20] |
| `Door List.TrapOneShot` | BYTE | **NOT EXAMINED** | keeps `1` | [20] |
| `Door List.TrapType` | BYTE | **NOT EXAMINED** | keeps `255` | [20] |
| `Door List.Will` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List` | List | **NOT EXAMINED** | not one constant | [2] |
| `Placeable List.Appearance` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Placeable List.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Bearing` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Animation` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.AutoRemoveKey` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.BodyBag` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.CloseLockDC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Conversation` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.CurrentHP` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Description` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.DieWhenEmpty` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.DisarmDC` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.Faction` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Fort` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.GroundPile` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.HP` | SHORT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Hardness` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.HasInventory` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.IsBodyBag` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.IsBodyBagVisible` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.IsCorpse` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.KeyName` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.KeyRequired` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.LightState` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.LocName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Lockable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Locked` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Min1HP` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.OnClosed` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnDamaged` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnDeath` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnDialog` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnDisarm` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnEndDialogue` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnHeartbeat` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnInvDisturbed` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnLock` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnMeleeAttacked` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnOpen` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnSpellCastAt` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnTrapTriggered` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnUnlock` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnUsed` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.OnUserDefined` | CResRef | **NOT EXAMINED** | stamps `""` | [22] |
| `Placeable List.Open` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.OpenLockDC` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.PartyInteract` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Plot` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Portrait` | CResRef | **NOT EXAMINED** | stamps `""` | [23] |
| `Placeable List.PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [24] |
| `Placeable List.Ref` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Static` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Tag` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.TrapDetectDC` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.TrapDetectable` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.TrapDisarmable` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.TrapFlag` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.TrapOneShot` | BYTE | **NOT EXAMINED** | stamps `0` | [22] |
| `Placeable List.TrapType` | BYTE | **NOT EXAMINED** | keeps `255` | [22] |
| `Placeable List.Useable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Placeable List.Will` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `WaypointList` | List | **NOT EXAMINED** | not one constant | [2] |
| `WaypointList.Appearance` | BYTE | never reads it: a waypoint has no rendered model to select, and no waypoint load path reads the field | **NOT EXAMINED** |  |
| `WaypointList.Description` | CExoLocString | never reads it: a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread | **NOT EXAMINED** |  |
| `WaypointList.Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [25] |
| `WaypointList.LocalizedName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [25] |
| `WaypointList.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `WaypointList.HasMapNote` | BYTE | **NOT EXAMINED** | keeps `0` | [26] |
| `WaypointList.MapNote` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [26] |
| `WaypointList.MapNoteEnabled` | BYTE | **NOT EXAMINED** | stamps `0` | [27] |
| `WaypointList.XOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [28] |
| `WaypointList.YOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [28] |
| `WaypointList.ZOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [28] |
| `WaypointList.LinkedTo` | CExoString | never reads it: a waypoint has no transition capability, so there is nothing for a destination tag to name | **NOT EXAMINED** |  |
| `WaypointList.TemplateResRef` | CResRef | never reads it: no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call | **NOT EXAMINED** |  |
| `WaypointList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `WaypointList.XPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `WaypointList.YPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `WaypointList.ZPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [29] |
| `SoundList` | List | **NOT EXAMINED** | not one constant | [2] |
| `SoundList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `SoundList.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.GeneratedType` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Active` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Continuous` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.FixedVariance` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Hours` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Interval` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.IntervalVrtn` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Looping` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.MaxDistance` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.MinDistance` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.PitchVariation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Positional` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Random` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.RandomPosition` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.RandomRangeX` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.RandomRangeY` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Sounds` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Sounds.Sound` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Tag` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Times` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.Volume` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `SoundList.VolumeVrtn` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList` | List | **NOT EXAMINED** | not one constant | [2] |
| `TriggerList.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `TriggerList.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `TriggerList.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.LinkedToModule` | CResRef | **NOT EXAMINED** | not one constant | [30] |
| `TriggerList.TransitionDestin` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [19] |
| `TriggerList.LinkedTo` | CExoString | **NOT EXAMINED** | not one constant | [30] |
| `TriggerList.LinkedToFlags` | BYTE | **NOT EXAMINED** | not one constant | [30] |
| `TriggerList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Geometry` | List | **NOT EXAMINED** | not one constant | [31] |
| `TriggerList.Geometry.PointX` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Geometry.PointY` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Geometry.PointZ` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.AutoRemoveKey` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.CreatorId` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Cursor` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.Faction` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.HighlightHeight` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.KeyName` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.LoadScreenID` | WORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.LocalizedName` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.OnClick` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.OnDisarm` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.OnTrapTriggered` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.Portrait` | CResRef | **NOT EXAMINED** | stamps `""` | [33] |
| `TriggerList.PortraitId` | WORD | **NOT EXAMINED** | stamps `65535` | [34] |
| `TriggerList.ScriptHeartbeat` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.ScriptOnEnter` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.ScriptOnExit` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.ScriptUserDefine` | CResRef | **NOT EXAMINED** | keeps `"default"` | [32] |
| `TriggerList.SetByPlayerParty` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `TriggerList.TrapDetectable` | BYTE | **NOT EXAMINED** | stamps `0` | [32] |
| `TriggerList.TrapDisarmable` | BYTE | **NOT EXAMINED** | stamps `0` | [32] |
| `TriggerList.TrapOneShot` | BYTE | **NOT EXAMINED** | keeps `1` | [32] |
| `TriggerList.TrapType` | BYTE | **NOT EXAMINED** | keeps `255` | [32] |
| `TriggerList.Type` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList` | List | **NOT EXAMINED** | not one constant | [2] |
| `StoreList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `StoreList.ResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.BuySellFlag` | BYTE | **NOT EXAMINED** | keeps `3` | [35] |
| `StoreList.Commandable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList` | List | **NOT EXAMINED** | not one constant | [36] |
| `StoreList.ItemList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `StoreList.ItemList.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.XPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.YPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZPosition` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.XOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.YOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZOrientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.AddCost` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.BaseItem` | INT | **NOT EXAMINED** | keeps `30` | [6] |
| `StoreList.ItemList.Charges` | BYTE | **NOT EXAMINED** | stamps `50` | [7] |
| `StoreList.ItemList.Cost` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `StoreList.ItemList.DELETING` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.DescIdentified` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `StoreList.ItemList.Description` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `StoreList.ItemList.Dropable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `StoreList.ItemList.Identified` | BYTE | **NOT EXAMINED** | stamps `1` | [9] |
| `StoreList.ItemList.LocalizedName` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [6] |
| `StoreList.ItemList.MaxCharges` | BYTE | **NOT EXAMINED** | not one constant | [10] |
| `StoreList.ItemList.ModelVariation` | BYTE | **NOT EXAMINED** | not one constant | [11] |
| `StoreList.ItemList.NewItem` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.NonEquippable` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.Pickpocketable` | BYTE | **NOT EXAMINED** | stamps `0` | [8] |
| `StoreList.ItemList.Plot` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.PropertiesList` | List | **NOT EXAMINED** | not one constant | [12] |
| `StoreList.ItemList.PropertiesList.PropertyName` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Subtype` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.CostTable` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.CostValue` | WORD | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Param1` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Param1Value` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.ChanceAppear` | BYTE | **NOT EXAMINED**. **Required** | whatever the memory held | [13] |
| `StoreList.ItemList.PropertiesList.Useable` | BYTE | **NOT EXAMINED** | not one constant | [14] |
| `StoreList.ItemList.PropertiesList.UsesPerDay` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `StoreList.ItemList.PropertiesList.UpgradeType` | BYTE | **NOT EXAMINED** | stamps `0` | [15] |
| `StoreList.ItemList.StackSize` | WORD | **NOT EXAMINED** | keeps `1` | [6] |
| `StoreList.ItemList.Stolen` | BYTE | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.ItemList.Tag` | CExoString | **NOT EXAMINED** | keeps `""` | [6] |
| `StoreList.ItemList.Upgrades` | DWORD | **NOT EXAMINED** | keeps `0` | [6] |
| `StoreList.LocName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [37] |
| `StoreList.MarkDown` | INT | **NOT EXAMINED** | stamps `0` | [37] |
| `StoreList.MarkUp` | INT | **NOT EXAMINED** | stamps `0` | [37] |
| `StoreList.OnOpenStore` | CResRef | **NOT EXAMINED** | stamps `""` | [37] |
| `StoreList.Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [37] |
| `Encounter List` | List | **NOT EXAMINED** | not one constant | [2] |
| `Encounter List.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `Encounter List.TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.XPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [38] |
| `Encounter List.YPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [38] |
| `Encounter List.ZPosition` | FLOAT | **NOT EXAMINED** | keeps `0.0` | [38] |
| `Encounter List.Geometry` | List | **NOT EXAMINED** | not one constant | [39] |
| `Encounter List.Geometry.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList` | List | **NOT EXAMINED** | not one constant | [40] |
| `Encounter List.SpawnPointList.X` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Y` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Z` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Orientation` | FLOAT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaEffectList` | List | **NOT EXAMINED** | not one constant | [2] |
| `AreaEffectList.Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [41] |
| `AreaEffectList.AreaEffectId` | INT | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.SpellId` | DWORD | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.SpellSaveDC` | INT | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.SpellLevel` | INT | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.MetaMagicType` | BYTE | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.Shape` | BYTE | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.Radius` | FLOAT | **NOT EXAMINED** | not one constant | [43] |
| `AreaEffectList.Length` | FLOAT | **NOT EXAMINED** | not one constant | [43] |
| `AreaEffectList.Width` | FLOAT | **NOT EXAMINED** | not one constant | [43] |
| `AreaEffectList.CreatorId` | DWORD | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.LinkedToObject` | DWORD | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.LastEntered` | DWORD | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.LastLeft` | DWORD | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.Duration` | DWORD | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.DurationType` | BYTE | **NOT EXAMINED** | stamps `0` | [42] |
| `AreaEffectList.LastHrtbtDay` | DWORD | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.LastHrtbtTime` | DWORD | **NOT EXAMINED** | stamps `0` | [41] |
| `AreaEffectList.OnHeartbeat` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.OnUserDefined` | CResRef | writes it, never reads it back: no path populates it, fresh creation included, so it is dead in this build regardless of load versus save | not one constant | [44] |
| `AreaEffectList.OnObjEnter` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.OnObjExit` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | [44] |
| `AreaEffectList.ObjectId` | DWORD | **NOT EXAMINED** | stamps `2130706432` | [3] |
| `AreaEffectList.OrientationX` | FLOAT | **NOT EXAMINED** | not one constant | [45] |
| `AreaEffectList.OrientationY` | FLOAT | **NOT EXAMINED** | not one constant | [45] |
| `AreaEffectList.OrientationZ` | FLOAT | **NOT EXAMINED** | not one constant | [45] |
| `AreaEffectList.PositionX` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [41] |
| `AreaEffectList.PositionY` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [41] |
| `AreaEffectList.PositionZ` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [41] |
| `AreaProperties` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaProperties.EnvAudio` | INT | never reads it: the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label | **NOT EXAMINED** |  |
| `AreaProperties.Unescapable` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaProperties.StealthXPMax` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPCurrent` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPLoss` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.StealthXPEnabled` | BYTE | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.TransPending` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.TransPendNextID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.TransPendCurrID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | [47] |
| `AreaProperties.SunFogColor` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | [46] |
| `AreaProperties.MusicDelay` | INT | **NOT EXAMINED** | keeps `5000` | [48] |
| `AreaProperties.MusicDay` | INT | **NOT EXAMINED** | keeps `2` | [48] |
| `AreaProperties.MusicNight` | INT | **NOT EXAMINED** | keeps `3` | [48] |
| `AreaProperties.MusicBattle` | INT | **NOT EXAMINED** | keeps `1` | [48] |
| `AreaProperties.AmbientSndDay` | INT | **NOT EXAMINED** | keeps `1` | [48] |
| `AreaProperties.AmbientSndNight` | INT | **NOT EXAMINED** | keeps `2` | [48] |
| `AreaProperties.AmbientSndDayVol` | INT | **NOT EXAMINED** | keeps `0` | [48] |
| `AreaProperties.AmbientSndNitVol` | INT | **NOT EXAMINED** | keeps `0` | [48] |
| `AreaMap` | Struct | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResX` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResY` | INT | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaMap.AreaMapDataSize` | DWORD | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `AreaMap.AreaMapData` | VOID | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `CameraList` | List | **NOT EXAMINED** | not one constant | [49] |
| `CameraList.CameraID` | INT | **NOT EXAMINED** | stamps `-1` | [50] |
| `CameraList.Position` | Vector | **NOT EXAMINED** | stamps `(0.0, 0.0, 0.0)` | [51] |
| `CameraList.Orientation` | Quaternion | **NOT EXAMINED** | stamps `(1.0, 0.0, 0.0, 0.0)` | [52] |
| `CameraList.Pitch` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [53] |
| `CameraList.Height` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [53] |
| `CameraList.FieldOfView` | FLOAT | **NOT EXAMINED** | stamps `55.0` | [54] |
| `CameraList.MicRange` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [53] |
| `VarTable` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |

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
