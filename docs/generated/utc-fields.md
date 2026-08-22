<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `MaxHitPoints` | SHORT | writes it, never reads it back: the field-name string has exactly two cross-references in the binary, both writers, and zero readers anywhere on any path | not one constant; we substitute `0` |
| `HitPoints` | SHORT | reads it | keeps `1` |
| `CurrentHitPoints` | SHORT | reads it | not one constant; we substitute `0` |
| `ItemList[].Repos_PosX` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant; the field holds the absence |
| `ItemList[].Repos_Posy` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant; the field holds the absence |
| `ItemList[].Infinite` | BYTE | never reads it: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it | not one constant; we substitute `0` |
| `ItemList[].Repos_PosY` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant; we substitute `0` |
| `Comment` | CExoString | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `""` |
| `PaletteID` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `SaveWill` | BYTE | never reads it: the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never | not one constant; we substitute `0` |
| `SaveFortitude` | BYTE | never reads it: the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never | not one constant; we substitute `0` |
| `BodyVariation` | BYTE | never reads it: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it | not one constant; we substitute `0` |
| `TextureVar` | BYTE | never reads it: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it | not one constant; we substitute `0` |
| `Morale` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `MoraleRecovery` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `MoraleBreakpoint` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `BlindSpot` | FLOAT | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0.0` |
| `MultiplierSet` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `NoPermDeath` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `IgnoreCrePath` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `Hologram` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `WillNotRender` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |
| `LawfulChaotic` | BYTE | never reads it: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `FirstName` | CExoLocString | stamps `empty` |
| `LastName` | CExoLocString | stamps `empty` |
| `Description` | CExoLocString | keeps `empty` |
| `IsPC` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Tag` | CExoString | keeps `""` |
| `Conversation` | CResRef | keeps `""` |
| `Interruptable` | BYTE | keeps `0` |
| `Age` | INT | keeps `0` |
| `Gender` | BYTE | keeps `0` |
| `StartingPackage` | BYTE | keeps `0` |
| `Race` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Subrace` | CExoString | keeps `""` |
| `SubraceIndex` | BYTE | keeps `0` |
| `Deity` | CExoString | keeps `""` |
| `Str` | BYTE | keeps `0` |
| `Dex` | BYTE | keeps `0` |
| `Int` | BYTE | keeps `0` |
| `Wis` | BYTE | keeps `0` |
| `Con` | BYTE | keeps `0` |
| `Cha` | BYTE | keeps `0` |
| `NaturalAC` | BYTE | keeps `0` |
| `SoundSetFile` | WORD | stamps `65535` |
| `Gold` | DWORD | keeps `0` |
| `Invulnerable` | BYTE | keeps `0` |
| `Plot` | BYTE | keeps `0` |
| `Min1HP` | BYTE | keeps `0` |
| `PartyInteract` | BYTE | keeps `0` |
| `NotReorienting` | BYTE | keeps `0` |
| `Disarmable` | BYTE | keeps `0` |
| `Experience` | DWORD | keeps `0` |
| `PortraitId` | WORD | stamps `65535` |
| `Portrait` | CResRef | keeps `""` |
| `GoodEvil` | BYTE | keeps `0` |
| `Color_Skin` | BYTE | keeps `0` |
| `Color_Hair` | BYTE | keeps `0` |
| `Color_Tattoo1` | BYTE | keeps `0` |
| `Color_Tattoo2` | BYTE | keeps `0` |
| `Phenotype` | INT | keeps `0` |
| `Appearance_Type` | WORD | keeps `0` |
| `Appearance_Head` | BYTE | keeps `0` |
| `DuplicatingHead` | BYTE | keeps `0` |
| `UseBackupHead` | BYTE | keeps `0` |
| `FactionID` | WORD | keeps `0` |
| `ChallengeRating` | FLOAT | keeps `0.0` |
| `AIState` | INT | keeps `0` |
| `BodyBag` | BYTE | keeps `0` |
| `PerceptionRange` | BYTE | stamps `11` |
| `willbonus` | SHORT | keeps `0` |
| `fortbonus` | SHORT | keeps `0` |
| `refbonus` | SHORT | keeps `0` |
| `ForcePoints` | SHORT | keeps `0` |
| `CurrentForce` | SHORT | not one constant; we substitute `0` |
| `SkillPoints` | WORD | keeps `0` |
| `MovementRate` | BYTE | not one constant; our reader works it out from other fields |
| `WalkRate` | INT | not one constant; we substitute `0` |
| `ScriptHeartbeat` | CResRef | keeps `"default"` |
| `ScriptOnNotice` | CResRef | keeps `"default"` |
| `ScriptSpellAt` | CResRef | keeps `"default"` |
| `ScriptAttacked` | CResRef | keeps `"default"` |
| `ScriptDamaged` | CResRef | keeps `"default"` |
| `ScriptDisturbed` | CResRef | keeps `"default"` |
| `ScriptEndRound` | CResRef | keeps `"default"` |
| `ScriptDialogue` | CResRef | keeps `"default"` |
| `ScriptSpawn` | CResRef | keeps `"default"` |
| `ScriptRested` | CResRef | keeps `"default"` |
| `ScriptDeath` | CResRef | keeps `"default"` |
| `ScriptUserDefine` | CResRef | keeps `"default"` |
| `ScriptOnBlocked` | CResRef | keeps `"default"` |
| `ScriptEndDialogu` | CResRef | keeps `"default"` |
| `ClassList` | List | **NOT EXAMINED**; we substitute `container` |
| `ClassList[].KnownList0` | List | not one constant; we substitute `container` |
| `ClassList[].KnownList0[].Spell` | WORD | **NOT EXAMINED**; we substitute `0` |
| `ClassList[].KnownList0[].SpellFlags` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `ClassList[].KnownList0[].SpellMetaMagic` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `ClassList[].Class` | INT | **NOT EXAMINED**; we substitute `0` |
| `ClassList[].ClassLevel` | SHORT | **NOT EXAMINED**; we substitute `0` |
| `ClassList[].SpellsPerDayList` | List | not one constant; we substitute `container` |
| `FeatList` | List | **NOT EXAMINED**; we substitute `container` |
| `FeatList[].Feat` **(required)** | WORD | **NOT EXAMINED**; we substitute `0` |
| `SkillList` | List | not one constant; we substitute `container` |
| `SkillList[].Rank` **(required)** | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Equip_ItemList` | List | **NOT EXAMINED**; we substitute `container` |
| `Equip_ItemList[].EquippedRes` **(required)** | CResRef | not one constant; we substitute `""` |
| `Equip_ItemList[].Dropable` | BYTE | stamps `0` |
| `Equip_ItemList[].ObjectId` | DWORD | stamps `2130706432` |
| `ItemList` | List | not one constant; we substitute `container` |
| `ItemList[].InventoryRes` **(required)** | CResRef | not one constant; we substitute `""` |
| `ItemList[].Dropable` | BYTE | stamps `0` |
| `ItemList[].ObjectId` | DWORD | stamps `2130706432` |
| `SpecAbilityList` | List | not one constant; we substitute `container` |
| `SpecAbilityList[].Spell` **(required)** | WORD | **NOT EXAMINED**; we substitute `0` |
| `SpecAbilityList[].SpellFlags` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `SpecAbilityList[].SpellCasterLevel` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `TemplateResRef` | CResRef | not one constant; we substitute `""` |
| `CreatureSize` | INT | stamps `3` |
| `IsDestroyable` | BYTE | stamps `1` |
| `IsRaiseable` | BYTE | stamps `1` |
| `DeadSelectable` | BYTE | stamps `1` |
| `AmbientAnimState` | BYTE | stamps `0` |
| `Animation` | INT | stamps `10000` |
| `CreatnScrptFird` | BYTE | stamps `0` |
| `PM_IsDisguised` | BYTE | stamps `0` |
| `PM_Appearance` | WORD | stamps `0` |
| `Listening` | BYTE | stamps `0` |
| `AreaId` | DWORD | stamps `0` |
| `DetectMode` | BYTE | stamps `0` |
| `StealthMode` | BYTE | stamps `0` |
| `LvlStatList` | List | not one constant; we substitute `container` |

