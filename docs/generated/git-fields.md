<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `CurrentWeather` | BYTE | reads it | **NOT EXAMINED** |  |
| `WeatherStarted` | BYTE | reads it | **NOT EXAMINED** |  |
| `UseTemplates` | BYTE | reads it | stamps `0` | git.md: SaveGIT never emits this field, confirmed by inspecting a real save file's GIT struct directly; every save relies entirely on the loader's own hardcoded default of 0 |
| `Creature List` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `Creature List.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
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
| `Creature List.ClassList.KnownList0` | List | reads it | not one constant | utc.md: an absent or empty KnownList0 simply leaves that class with zero known powers, no abort |
| `Creature List.ClassList.KnownList0.Spell` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.ClassList.SpellsPerDayList` | List | reads it | not one constant | utc.md: a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op |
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
| `Creature List.Equip_ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `Creature List.Equip_ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.AddCost` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.BaseItem` | INT | reads it | keeps `30` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Charges` | BYTE | reads it | stamps `50` | uti.md: Charges falls back to the constant 50, which MaxCharges then chains off |
| `Creature List.Equip_ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.Equip_ItemList.DELETING` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Description` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Dropable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `Creature List.Equip_ItemList.Identified` | BYTE | reads it | stamps `1` | uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags |
| `Creature List.Equip_ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.MaxCharges` | BYTE | reads it | not one constant | uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent |
| `Creature List.Equip_ItemList.ModelVariation` | BYTE | reads it | not one constant | uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal |
| `Creature List.Equip_ItemList.NewItem` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.NonEquippable` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `Creature List.Equip_ItemList.Plot` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.PropertiesList` | List | reads it | not one constant | uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all |
| `Creature List.Equip_ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.Equip_ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal |
| `Creature List.Equip_ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `Creature List.Equip_ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `Creature List.Equip_ItemList.StackSize` | WORD | reads it | keeps `1` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Stolen` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Tag` | CExoString | reads it | keeps `""` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Equip_ItemList.Upgrades` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.Experience` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.FactionID` | WORD | reads it | **NOT EXAMINED** |  |
| `Creature List.FeatList` | List | reads it | not one constant | utc.md: a genuinely absent FeatList and a present-but-empty one hit the exact same skip and are behaviourally identical, both leaving the object's existing feats untouched |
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
| `Creature List.ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `Creature List.ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.AddCost` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.BaseItem` | INT | reads it | keeps `30` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Charges` | BYTE | reads it | stamps `50` | uti.md: Charges falls back to the constant 50, which MaxCharges then chains off |
| `Creature List.ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `Creature List.ItemList.DELETING` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Description` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Dropable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `Creature List.ItemList.Identified` | BYTE | reads it | stamps `1` | uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags |
| `Creature List.ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.MaxCharges` | BYTE | reads it | not one constant | uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent |
| `Creature List.ItemList.ModelVariation` | BYTE | reads it | not one constant | uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal |
| `Creature List.ItemList.NewItem` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.NonEquippable` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `Creature List.ItemList.Plot` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.PropertiesList` | List | reads it | not one constant | uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all |
| `Creature List.ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `Creature List.ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal |
| `Creature List.ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `Creature List.ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `Creature List.ItemList.StackSize` | WORD | reads it | keeps `1` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Stolen` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Tag` | CExoString | reads it | keeps `""` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Creature List.ItemList.Upgrades` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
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
| `Creature List.PortraitId` | WORD | reads it | stamps `65535` | utc.md: PortraitId uses a literal sentinel default of 0xFFFF, not a carry-over |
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
| `List` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `List.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `List.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `List.AddCost` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.BaseItem` | INT | reads it | keeps `30` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Charges` | BYTE | reads it | stamps `50` | uti.md: Charges falls back to the constant 50, which MaxCharges then chains off |
| `List.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `List.DELETING` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.DescIdentified` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Description` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Dropable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `List.Identified` | BYTE | reads it | stamps `1` | uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags |
| `List.LocalizedName` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.MaxCharges` | BYTE | reads it | not one constant | uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent |
| `List.ModelVariation` | BYTE | reads it | not one constant | uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal |
| `List.NewItem` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.NonEquippable` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Pickpocketable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `List.Plot` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.PropertiesList` | List | reads it | not one constant | uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all |
| `List.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `List.PropertiesList.Useable` | BYTE | reads it | not one constant | uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal |
| `List.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `List.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `List.StackSize` | WORD | reads it | keeps `1` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Stolen` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Tag` | CExoString | reads it | keeps `""` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `List.Upgrades` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `Door List` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `Door List.Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `Door List.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `Door List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Door List.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `Door List.LinkedToModule` | CResRef | reads it | not one constant | utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken |
| `Door List.LinkedTo` | CExoString | reads it | not one constant | utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken |
| `Door List.LinkedToFlags` | BYTE | reads it | not one constant | utd.md: one of four instance-only fields overlaid back onto the door from the save instance after a template load, unconditionally whenever that branch is taken |
| `Door List.TransitionDestin` | CExoLocString | reads it | keeps `empty` | utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction |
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
| `Door List.DisarmDC` | BYTE | reads it | keeps `0` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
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
| `Door List.OnClick` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnClosed` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnDamaged` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnDeath` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnDialog` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnDisarm` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnFailToOpen` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnHeartbeat` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnLock` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnMeleeAttacked` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnOpen` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnSpellCastAt` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnTrapTriggered` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnUnlock` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OnUserDefined` | CResRef | reads it | keeps `"default"` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.OpenLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.OpenState` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Plot` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Portrait` | CResRef | reads it | **NOT EXAMINED** |  |
| `Door List.PortraitId` | WORD | reads it | stamps `65535` | utd.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same as UTC/UTT/UTP; there is a single read site for doors, so this is the one and only default |
| `Door List.Ref` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.SecretDoorDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.Static` | BYTE | reads it | **NOT EXAMINED** |  |
| `Door List.TrapDetectDC` | BYTE | reads it | keeps `0` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.TrapDetectable` | BYTE | reads it | keeps `1` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.TrapDisarmable` | BYTE | reads it | keeps `1` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.TrapFlag` | BYTE | reads it | keeps `0` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.TrapOneShot` | BYTE | reads it | keeps `1` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.TrapType` | BYTE | reads it | keeps `255` | utd.md: CSWSArea::LoadDoors runs every placed door through the real constructor before it branches on UseTemplates, so a save-restored door resolves this to the same constructed value the blueprint path does |
| `Door List.Will` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `Placeable List.Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `Placeable List.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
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
| `Placeable List.DisarmDC` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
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
| `Placeable List.OnClosed` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnDamaged` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnDeath` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnDialog` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnDisarm` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnEndDialogue` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnHeartbeat` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnInvDisturbed` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnLock` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnMeleeAttacked` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnOpen` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnSpellCastAt` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnTrapTriggered` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnUnlock` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnUsed` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.OnUserDefined` | CResRef | reads it | stamps `""` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.Open` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.OpenLockDC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.PartyInteract` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Plot` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Portrait` | CResRef | reads it | stamps `""` | utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF which routes to the string Portrait branch, and Portrait itself defaults to an empty resref when also absent |
| `Placeable List.PortraitId` | WORD | reads it | stamps `65535` | utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, the same unconditional literal UTC and UTT use for the same field |
| `Placeable List.Ref` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Static` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Tag` | CExoString | reads it | **NOT EXAMINED** |  |
| `Placeable List.TrapDetectDC` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.TrapDetectable` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.TrapDisarmable` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.TrapFlag` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.TrapOneShot` | BYTE | reads it | stamps `0` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.TrapType` | BYTE | reads it | keeps `255` | utp.md: CSWSArea::LoadPlaceables runs every placed entry through the real constructor before it looks at whether a template applies, so a save-restored placeable resolves this to the same constructed value the blueprint path does |
| `Placeable List.Useable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Placeable List.Will` | BYTE | reads it | **NOT EXAMINED** |  |
| `WaypointList` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `WaypointList.Appearance` | BYTE | never reads it: a waypoint has no rendered model to select, and no waypoint load path reads the field | **NOT EXAMINED** |  |
| `WaypointList.Description` | CExoLocString | never reads it: a waypoint resolves no template, so this value has no source anywhere rather than one that goes unread | **NOT EXAMINED** |  |
| `WaypointList.Tag` | CExoString | reads it | stamps `""` | utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value |
| `WaypointList.LocalizedName` | CExoLocString | reads it | stamps `empty` | utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value |
| `WaypointList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `WaypointList.HasMapNote` | BYTE | reads it | keeps `0` | utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, MapNote empty) |
| `WaypointList.MapNote` | CExoLocString | reads it | keeps `empty` | utw.md: absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults (HasMapNote=0, MapNoteEnabled=0, MapNote empty) |
| `WaypointList.MapNoteEnabled` | BYTE | reads it | stamps `0` | utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked |
| `WaypointList.XOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `WaypointList.YOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `WaypointList.ZOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `WaypointList.LinkedTo` | CExoString | never reads it: a waypoint has no transition capability, so there is nothing for a destination tag to name | **NOT EXAMINED** |  |
| `WaypointList.TemplateResRef` | CResRef | never reads it: no waypoint load path reads it, including the script-spawn fallback, where the resref comes from the script call | **NOT EXAMINED** |  |
| `WaypointList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `WaypointList.XPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `WaypointList.YPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `WaypointList.ZPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `SoundList` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `SoundList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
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
| `TriggerList` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `TriggerList.Tag` | CExoString | never reads it: a templated placement takes its tag from the blueprint, which the placement cannot override | **NOT EXAMINED** |  |
| `TriggerList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `TriggerList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `TriggerList.LinkedToModule` | CResRef | reads it | not one constant | utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place |
| `TriggerList.TransitionDestin` | CExoLocString | reads it | keeps `empty` | utt.md: TransitionDestin reads unconditionally regardless of source struct and carries over the object's own current value, an empty localized string from construction |
| `TriggerList.LinkedTo` | CExoString | reads it | not one constant | utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place |
| `TriggerList.LinkedToFlags` | BYTE | reads it | not one constant | utt.md: falls back to a genuine constant while reading, but that constant only populates a temporary; the found flag decides whether it reaches the object, so an absent field leaves the prior value in place |
| `TriggerList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `TriggerList.Geometry` | List | reads it | not one constant | utt.md: the Geometry read is gated only on whether the struct it was handed contains a Geometry list at all, unlike the found-flag family beside it |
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
| `TriggerList.OnClick` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.OnDisarm` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.OnTrapTriggered` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.Portrait` | CResRef | reads it | stamps `""` | utt.md: Portrait defaults to an empty resref, and LoadTrigger reads it a second time unconditionally so that second read determines the final value |
| `TriggerList.PortraitId` | WORD | reads it | stamps `65535` | utt.md: PortraitId is an unconditional literal 0xFFFF on absence, which lands squarely in the already-documented >= 0xFFFE use string Portrait range |
| `TriggerList.ScriptHeartbeat` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.ScriptOnEnter` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.ScriptOnExit` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.ScriptUserDefine` | CResRef | reads it | keeps `"default"` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.SetByPlayerParty` | BYTE | reads it | **NOT EXAMINED** |  |
| `TriggerList.TrapDetectable` | BYTE | reads it | stamps `0` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.TrapDisarmable` | BYTE | reads it | stamps `0` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.TrapOneShot` | BYTE | reads it | keeps `1` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.TrapType` | BYTE | reads it | keeps `255` | utt.md: CSWSArea::LoadTriggers allocates and constructs every placed trigger before it looks at whether a template applies, and LoadTrigger takes no caller-context parameter, so both load paths resolve this identically |
| `TriggerList.Type` | INT | reads it | **NOT EXAMINED** |  |
| `StoreList` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `StoreList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `StoreList.ResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `StoreList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.BuySellFlag` | BYTE | reads it | keeps `3` | utm.md: BuySellFlag falls back to whatever the store already holds rather than resetting to a literal, and a freshly constructed store starts at 3, buy and sell both allowed |
| `StoreList.Commandable` | BYTE | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList` | List | reads it | not one constant | utm.md: LoadStore gates its whole ItemList block on the list being found and is purely additive either way, so an absent list leaves the store's existing stock untouched rather than cleared |
| `StoreList.ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `StoreList.ItemList.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.XPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.YPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZPosition` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.XOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.YOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.ZOrientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.AddCost` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.BaseItem` | INT | reads it | keeps `30` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Charges` | BYTE | reads it | stamps `50` | uti.md: Charges falls back to the constant 50, which MaxCharges then chains off |
| `StoreList.ItemList.Cost` | DWORD | reads it | **NOT EXAMINED** |  |
| `StoreList.ItemList.DELETING` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.DescIdentified` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Description` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Dropable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `StoreList.ItemList.Identified` | BYTE | reads it | stamps `1` | uti.md: Identified's load-side default is a hardcoded 1, stamped unconditionally with no presence check, unlike most of this item's boolean flags |
| `StoreList.ItemList.LocalizedName` | CExoLocString | reads it | keeps `empty` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.MaxCharges` | BYTE | reads it | not one constant | uti.md: MaxCharges has no default of its own; when missing the engine reuses whatever Charges just resolved to, including the constant 50 fallback if Charges was absent |
| `StoreList.ItemList.ModelVariation` | BYTE | reads it | not one constant | uti.md: an absent ModelVariation falls back to the older ModelPart1 label before the same zero-check applies, so it resolves from a sibling rather than a literal |
| `StoreList.ItemList.NewItem` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.NonEquippable` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Pickpocketable` | BYTE | reads it | stamps `0` | uti.md: the constructor flips both bits on, and the read is a hardcoded-literal-0 read with no presence check, so it overwrites that constructed true back to false on every load, present or absent |
| `StoreList.ItemList.Plot` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.PropertiesList` | List | reads it | not one constant | uti.md: a container item with the list absent loads with an empty inner inventory, and a non-container never has the list looked for at all |
| `StoreList.ItemList.PropertiesList.PropertyName` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.Subtype` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.CostTable` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.CostValue` | WORD | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.Param1` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.Param1Value` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.ChanceAppear` | BYTE | reads it. **Required** | whatever the memory held | uti.md: each of the seven PropertiesList scalars is written behind its own presence flag and the property array comes from an unzeroed allocator, so an absent field leaves whatever the heap held; an entirely empty entry leaves the same garbage a whole slot wide |
| `StoreList.ItemList.PropertiesList.Useable` | BYTE | reads it | not one constant | uti.md: when a PropertiesList entry omits a field the engine fills it from a fixed table keyed on PropertyName, Useable=1 for active properties and 0 for passive, so the value is table-derived rather than a single literal |
| `StoreList.ItemList.PropertiesList.UsesPerDay` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `StoreList.ItemList.PropertiesList.UpgradeType` | BYTE | reads it | stamps `0` | uti.md: Useable, UsesPerDay and UpgradeType are stamped unconditionally with no presence gate, the only PropertiesList fields that are deterministic when absent |
| `StoreList.ItemList.StackSize` | WORD | reads it | keeps `1` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Stolen` | BYTE | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Tag` | CExoString | reads it | keeps `""` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.ItemList.Upgrades` | DWORD | reads it | keeps `0` | uti.md: most top-level fields default to a carried-over constructed value rather than a fresh literal, the read's own default argument being the object's current member |
| `StoreList.LocName` | CExoLocString | reads it | stamps `empty` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `StoreList.MarkDown` | INT | reads it | stamps `0` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `StoreList.MarkUp` | INT | reads it | stamps `0` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `StoreList.OnOpenStore` | CResRef | reads it | stamps `""` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `StoreList.Tag` | CExoString | reads it | stamps `""` | utm.md: Tag and LocName are unconditional literal stamps, MarkUp and MarkDown unconditional literal 0, and OnOpenStore an unconditional empty resref, none with a presence check consulted afterward |
| `Encounter List` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `Encounter List.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `Encounter List.TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Encounter List.XPosition` | FLOAT | reads it | keeps `0.0` | ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does |
| `Encounter List.YPosition` | FLOAT | reads it | keeps `0.0` | ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does |
| `Encounter List.ZPosition` | FLOAT | reads it | keeps `0.0` | ute.md: ReadEncounterFromGff is shared verbatim between the save-game and template callers with no branch inside the field readers, so a GIT instance carries over the same constructed origin a blueprint does |
| `Encounter List.Geometry` | List | reads it | not one constant | ute.md: the geometry fallback that synthesises a four-vertex box only fires under a spawn-position-override mode the encounter loader's sole caller never enables, so no real load path reaches it and an omitted list stays as already built |
| `Encounter List.Geometry.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.Geometry.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList` | List | reads it | not one constant | ute.md: only reloaded if present and non-empty; omitting it leaves that list exactly as it already was, empty on a freshly built encounter |
| `Encounter List.SpawnPointList.X` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Y` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Z` | FLOAT | reads it | **NOT EXAMINED** |  |
| `Encounter List.SpawnPointList.Orientation` | FLOAT | reads it | **NOT EXAMINED** |  |
| `AreaEffectList` | List | reads it | not one constant | git.md:114: confirmed across all ten CSWSArea::Load* dispatchers, an absent list is a pure skip rather than a clear -- the per-entry body is gated on the list being found and nothing anywhere resets the area's existing object collection first |
| `AreaEffectList.Tag` | CExoString | reads it | stamps `""` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.AreaEffectId` | INT | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.SpellId` | DWORD | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.SpellSaveDC` | INT | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.SpellLevel` | INT | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.MetaMagicType` | BYTE | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.Shape` | BYTE | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.Radius` | FLOAT | reads it | not one constant | git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all |
| `AreaEffectList.Length` | FLOAT | reads it | not one constant | git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all |
| `AreaEffectList.Width` | FLOAT | reads it | not one constant | git.md: read and written only under the matching Shape, so a file with the other shape never reaches this read at all |
| `AreaEffectList.CreatorId` | DWORD | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.LinkedToObject` | DWORD | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.LastEntered` | DWORD | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.LastLeft` | DWORD | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.Duration` | DWORD | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.DurationType` | BYTE | reads it | stamps `0` | git.md: a fresh object starts elsewhere, but the constant load default is what a save genuinely omitting the field resolves to |
| `AreaEffectList.LastHrtbtDay` | DWORD | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.LastHrtbtTime` | DWORD | reads it | stamps `0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.OnHeartbeat` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | git.md: nothing reads this back, so there is no absent-value for a reader to hold |
| `AreaEffectList.OnUserDefined` | CResRef | writes it, never reads it back: no path populates it, fresh creation included, so it is dead in this build regardless of load versus save | not one constant | git.md: nothing reads this back, so there is no absent-value for a reader to hold |
| `AreaEffectList.OnObjEnter` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | git.md: nothing reads this back, so there is no absent-value for a reader to hold |
| `AreaEffectList.OnObjExit` | CResRef | writes it, never reads it back: the save writer emits it and no loader reads it back, so a restored effect never fires this hook again; the 2DA-driven re-derivation exists only on the fresh spell-cast path | not one constant | git.md: nothing reads this back, so there is no absent-value for a reader to hold |
| `AreaEffectList.ObjectId` | DWORD | reads it | stamps `2130706432` | git.md: every one of the nine area-level list dispatchers uses the identical ObjectId default of 0x7F000000, read once ahead of the static/saved branch, so one default covers every list in both forms |
| `AreaEffectList.OrientationX` | FLOAT | reads it | not one constant | git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps |
| `AreaEffectList.OrientationY` | FLOAT | reads it | not one constant | git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps |
| `AreaEffectList.OrientationZ` | FLOAT | reads it | not one constant | git.md: normalized on load, falling back to (0, 1, 0) when the vector's squared magnitude is negligibly small, so the stored component is not what the object keeps |
| `AreaEffectList.PositionX` | FLOAT | reads it | stamps `0.0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.PositionY` | FLOAT | reads it | stamps `0.0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaEffectList.PositionZ` | FLOAT | reads it | stamps `0.0` | git.md: the area-of-effect table gives this field's load default directly |
| `AreaProperties` | Struct | reads it | **NOT EXAMINED** |  |
| `AreaProperties.EnvAudio` | INT | never reads it: the only EnvAudio the engine reads is the ARE per-room field, a different field sharing the label | **NOT EXAMINED** |  |
| `AreaProperties.Unescapable` | BYTE | reads it | **NOT EXAMINED** |  |
| `AreaProperties.StealthXPMax` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held |
| `AreaProperties.StealthXPCurrent` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held |
| `AreaProperties.StealthXPLoss` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held |
| `AreaProperties.StealthXPEnabled` | BYTE | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held |
| `AreaProperties.TransPending` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted |
| `AreaProperties.TransPendNextID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted |
| `AreaProperties.TransPendCurrID` | BYTE | never reads it: written both here and at the GIT's top level, and only the top-level copy is ever consulted | not one constant | git.md: written both here and at the GIT's top level, and only the top-level copy is ever consulted |
| `AreaProperties.SunFogColor` | DWORD | never reads it: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held | not one constant | git.md: the save writer nests it here but the reader pulls it from the GIT's top level instead, so it always resolves to whatever the object already held |
| `AreaProperties.MusicDelay` | INT | reads it | keeps `5000` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.MusicDay` | INT | reads it | keeps `2` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.MusicNight` | INT | reads it | keeps `3` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.MusicBattle` | INT | reads it | keeps `1` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.AmbientSndDay` | INT | reads it | keeps `1` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.AmbientSndNight` | INT | reads it | keeps `2` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.AmbientSndDayVol` | INT | reads it | keeps `0` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaProperties.AmbientSndNitVol` | INT | reads it | keeps `0` | git.md: the ambient-sound delegate's fields each carry over their constructor's pre-armed value when absent, with no divergence between the constructed value and the read's own fallback |
| `AreaMap` | Struct | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResX` | INT | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapResY` | INT | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapDataSize` | DWORD | reads it | **NOT EXAMINED** |  |
| `AreaMap.AreaMapData` | VOID | reads it | **NOT EXAMINED** |  |
| `CameraList` | List | reads it | not one constant | git.md:114: LoadPlaceableCameras is the one dispatcher that skips the success-flag check, but what it overwrites unconditionally is a client-side camera counter rather than the list, and no per-camera data reaches anything because SetPlaceableCamera never runs at a count of zero; an absent CameraList is still a no-op for a file projection |
| `CameraList.CameraID` | INT | reads it | stamps `-1` | git.md: CameraID defaults to -1, confirmed directly against the read call; an entry left there is unreachable by the script-side camera-id lookup rather than treated as a sentinel |
| `CameraList.Position` | Vector | reads it | stamps `(0.0, 0.0, 0.0)` | git.md: Position defaults to the literal zero vector, unconditional |
| `CameraList.Orientation` | Quaternion | reads it | stamps `(1.0, 0.0, 0.0, 0.0)` | git.md: Orientation defaults to the literal identity quaternion (w=1, x=0, y=0, z=0), unconditional, with w in slot 0 of a GFF Vector4 |
| `CameraList.Pitch` | FLOAT | reads it | stamps `0.0` | git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over |
| `CameraList.Height` | FLOAT | reads it | stamps `0.0` | git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over |
| `CameraList.FieldOfView` | FLOAT | reads it | stamps `55.0` | git.md: FieldOfView defaults to 55.0, confirmed directly against the binary |
| `CameraList.MicRange` | FLOAT | reads it | stamps `0.0` | git.md: Pitch, Height and MicRange each default to 0.0, each independently defaulted at its own read site with no carry-over |
| `VarTable` | List | reads it | **NOT EXAMINED** |  |
