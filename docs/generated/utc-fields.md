<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `MaxHitPoints` | SHORT | writes it, never reads it back: the field-name string has exactly two cross-references in the binary, both writers, and zero readers anywhere on any path | not one constant | [1] |
| `FirstName` | CExoLocString | reads it | stamps `empty` | [2] |
| `LastName` | CExoLocString | reads it | stamps `empty` | [2] |
| `Description` | CExoLocString | reads it | keeps `empty` | [3] |
| `IsPC` | BYTE | reads it | **NOT EXAMINED** |  |
| `Tag` | CExoString | reads it | keeps `""` | [3] |
| `Conversation` | CResRef | reads it | keeps `""` | [3] |
| `Interruptable` | BYTE | reads it | keeps `0` | [4] |
| `Age` | INT | reads it | keeps `0` | [3] |
| `Gender` | BYTE | reads it | keeps `0` | [3] |
| `StartingPackage` | BYTE | reads it | keeps `0` | [3] |
| `Race` | BYTE | reads it | **NOT EXAMINED** |  |
| `Subrace` | CExoString | reads it | keeps `""` | [3] |
| `SubraceIndex` | BYTE | reads it | keeps `0` | [3] |
| `Deity` | CExoString | reads it | keeps `""` | [3] |
| `Str` | BYTE | reads it | keeps `0` | [5] |
| `Dex` | BYTE | reads it | keeps `0` | [5] |
| `Int` | BYTE | reads it | keeps `0` | [5] |
| `Wis` | BYTE | reads it | keeps `0` | [5] |
| `Con` | BYTE | reads it | keeps `0` | [5] |
| `Cha` | BYTE | reads it | keeps `0` | [5] |
| `NaturalAC` | BYTE | reads it | keeps `0` | [3] |
| `SoundSetFile` | WORD | reads it | stamps `65535` | [6] |
| `Gold` | DWORD | reads it | keeps `0` | [7] |
| `Invulnerable` | BYTE | reads it | keeps `0` | [8] |
| `Plot` | BYTE | reads it | keeps `0` | [8] |
| `Min1HP` | BYTE | reads it | keeps `0` | [3] |
| `PartyInteract` | BYTE | reads it | keeps `0` | [3] |
| `NotReorienting` | BYTE | reads it | keeps `0` | [9] |
| `Disarmable` | BYTE | reads it | keeps `0` | [3] |
| `Experience` | DWORD | reads it | keeps `0` | [10] |
| `PortraitId` | WORD | reads it | stamps `65535` | [11] |
| `Portrait` | CResRef | reads it | keeps `""` | [3] |
| `GoodEvil` | BYTE | reads it | keeps `0` | [3] |
| `Color_Skin` | BYTE | reads it | keeps `0` | [3] |
| `Color_Hair` | BYTE | reads it | keeps `0` | [3] |
| `Color_Tattoo1` | BYTE | reads it | keeps `0` | [3] |
| `Color_Tattoo2` | BYTE | reads it | keeps `0` | [3] |
| `Phenotype` | INT | reads it | keeps `0` | [3] |
| `Appearance_Type` | WORD | reads it | keeps `0` | [3] |
| `Appearance_Head` | BYTE | reads it | keeps `0` | [12] |
| `DuplicatingHead` | BYTE | reads it | keeps `0` | [3] |
| `UseBackupHead` | BYTE | reads it | keeps `0` | [3] |
| `FactionID` | WORD | reads it | keeps `0` | [3] |
| `ChallengeRating` | FLOAT | reads it | keeps `0.0` | [3] |
| `AIState` | INT | reads it | keeps `0` | [3] |
| `BodyBag` | BYTE | reads it | keeps `0` | [4] |
| `PerceptionRange` | BYTE | reads it | stamps `11` | [13] |
| `willbonus` | SHORT | reads it | keeps `0` | [14] |
| `fortbonus` | SHORT | reads it | keeps `0` | [14] |
| `refbonus` | SHORT | reads it | keeps `0` | [14] |
| `HitPoints` | SHORT | reads it | **NOT EXAMINED** |  |
| `ForcePoints` | SHORT | reads it | keeps `0` | [15] |
| `CurrentHitPoints` | SHORT | reads it | not one constant | [16] |
| `CurrentForce` | SHORT | reads it | not one constant | [17] |
| `SkillPoints` | WORD | reads it | keeps `0` | [18] |
| `MovementRate` | BYTE | reads it | not one constant | [19] |
| `WalkRate` | INT | reads it | not one constant | [20] |
| `CreatureSize` | INT | reads it | stamps `3` | [21] |
| `IsDestroyable` | BYTE | reads it | stamps `1` | [22] |
| `IsRaiseable` | BYTE | reads it | stamps `1` | [21] |
| `DeadSelectable` | BYTE | reads it | stamps `1` | [21] |
| `AmbientAnimState` | BYTE | reads it | stamps `0` | [22] |
| `Animation` | INT | reads it | stamps `10000` | [23] |
| `CreatnScrptFird` | BYTE | reads it | stamps `0` | [22] |
| `PM_IsDisguised` | BYTE | reads it | stamps `0` | [22] |
| `PM_Appearance` | WORD | reads it | stamps `0` | [22] |
| `Listening` | BYTE | reads it | stamps `0` | [22] |
| `AreaId` | DWORD | reads it | stamps `0` | [24] |
| `DetectMode` | BYTE | reads it | stamps `0` | [25] |
| `StealthMode` | BYTE | reads it | stamps `0` | [22] |
| `ScriptHeartbeat` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptOnNotice` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptSpellAt` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptAttacked` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptDamaged` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptDisturbed` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptEndRound` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptDialogue` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptSpawn` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptRested` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptDeath` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptUserDefine` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptOnBlocked` | CResRef | reads it | keeps `"default"` | [26] |
| `ScriptEndDialogu` | CResRef | reads it | keeps `"default"` | [26] |
| `ClassList` | List | reads it | **NOT EXAMINED** |  |
| `ClassList.KnownList0` | List | reads it | not one constant | [27] |
| `ClassList.Class` | INT | reads it | **NOT EXAMINED** |  |
| `ClassList.ClassLevel` | SHORT | reads it | **NOT EXAMINED** |  |
| `ClassList.SpellsPerDayList` | List | reads it | not one constant | [28] |
| `FeatList` | List | reads it | **NOT EXAMINED** |  |
| `FeatList.Feat` | WORD | reads it. **Required** | **NOT EXAMINED** |  |
| `SkillList` | List | reads it | not one constant | [29] |
| `SkillList.Rank` | BYTE | reads it. **Required** | **NOT EXAMINED** |  |
| `Equip_ItemList` | List | reads it | **NOT EXAMINED** |  |
| `Equip_ItemList.EquippedRes` | CResRef | reads it. **Required** | not one constant | [30] |
| `Equip_ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [31] |
| `Equip_ItemList.Dropable` | BYTE | reads it | stamps `0` | [32] |
| `ItemList` | List | reads it | not one constant | [33] |
| `ItemList.InventoryRes` | CResRef | reads it. **Required** | not one constant | [30] |
| `ItemList.Infinite` | BYTE | never reads it: utc.md: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it | not one constant | [34] |
| `ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [31] |
| `ItemList.Dropable` | BYTE | reads it | stamps `0` | [35] |
| `ItemList.Repos_PosX` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant | [36] |
| `ItemList.Repos_PosY` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant | [36] |
| `ItemList.Repos_Posy` | WORD | never reads it: never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches | not one constant | [36] |
| `SpecAbilityList` | List | reads it | not one constant | [33] |
| `SpecAbilityList.Spell` | WORD | reads it. **Required** | **NOT EXAMINED** |  |
| `SpecAbilityList.SpellFlags` | BYTE | reads it | **NOT EXAMINED** |  |
| `SpecAbilityList.SpellCasterLevel` | BYTE | reads it | **NOT EXAMINED** |  |
| `LvlStatList` | List | reads it | not one constant | [33] |
| `TemplateResRef` | CResRef | reads it | not one constant | [37] |
| `Comment` | CExoString | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `PaletteID` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `SaveWill` | BYTE | never reads it: the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never | not one constant | [1] |
| `SaveFortitude` | BYTE | never reads it: the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never | not one constant | [1] |
| `BodyVariation` | BYTE | never reads it: utc.md: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it | not one constant | [38] |
| `TextureVar` | BYTE | never reads it: utc.md: the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it | not one constant | [38] |
| `Morale` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `MoraleRecovery` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `MoraleBreakpoint` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `BlindSpot` | FLOAT | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `MultiplierSet` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `NoPermDeath` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `IgnoreCrePath` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `Hologram` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `WillNotRender` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |
| `LawfulChaotic` | BYTE | never reads it: utc.md: the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored | not one constant | [38] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. utc.md: nothing reads this back, so there is no absent-value for a reader to hold
2. utc.md: FirstName and LastName are read against a freshly default-constructed empty localized string, so an absent one overwrites rather than carrying over
3. utc.md: the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load
4. utc.md: BodyBag and Interruptable are read live via an ordinary carry-over byte read, unlike the identically-named dead field on UTD and UTP
5. utc.md: the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10
6. utc.md: a soundset.2da row index read as a WORD despite the resref-shaped name, constructing to -1, the same nothing-assigned sentinel PortraitId and FactionID use
7. utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSCreature::gold, proxied through GetGold and SetGold
8. utc.md: the Invulnerable and Plot labels both land in one member, with a final fallback of the object's own prior plot value
9. utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSObject::reorienting, which constructs to 1, so the inverted label constructs to 0
10. utc.md: Experience is absent from every vanilla file; the constructor holds 0 and SetExperience refuses to lower XP, so both sides agree
11. utc.md: PortraitId uses a fresh literal sentinel 0xFFFF, which fails the same < 0xFFFE check and routes to the Portrait resref path
12. utc.md: the head constructor default is 0; the engine override of 0 to 1 checks the resolved value rather than presence, so it is resolution and not a read fallback
13. utc.md: a non-PC PerceptionRange defaults to a hardcoded literal 11, itself the sentinel routing into the appearance.2da lookup, and the field is never read at all for a PC
14. utc.md: unconditional carry-over on the stats path, the read's own default being the object's current value; the permanent-bonus bytes construct to 0
15. utc.md: the save-snapshot table gives this field's blueprint-path answer directly: unconditional, carrying over the object's own constructed value of 0
16. utc.md: sibling-derived rather than carried over independently, so no literal describes the absent case; CurrentHitPoints derives from HitPoints
17. utc.md: sibling-derived rather than carried over independently, so no literal describes the absent case; CurrentForce derives from ForcePoints
18. utc.md: the flat top-level read is the ordinary idiom, its default being the top-level member's own constructed value; the separate per-entry read inside LvlStatList borrows from this same member and is not modelled here
19. utc.md: MovementRate falls back to the WalkRate label; what the pair resolves to when neither is present is not documented
20. utc.md: WalkRate falls back to the object's current movement_rate, the mirror of the MovementRate-falls-back-to-WalkRate rule
21. utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0
22. utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field
23. utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 10001, which CSWSCreature's constructor reaches through its own SetAnimation call
24. utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0x7F000000: the read genuinely stamps a plain zero despite the field being an object reference
25. utc.md: LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 1, which an internal SetDetectMode call reaches after LoadCreature returns
26. utc.md: the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens
27. utc.md: an absent or empty KnownList0 simply leaves that class with zero known powers, no abort
28. utc.md: a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op
29. utc.md: an absent SkillList skips the block and leaves the eight skill ranks at whatever they held, eight zeroes on a fresh load, which is a structured value rather than one constant
30. utc.md: presence-gated, and a missing or unresolvable resref destroys the freshly-allocated item on the spot; a resref-less entry is dropped entirely rather than kept with an empty resref
31. utc.md: a creature's Equip_ItemList and ItemList ObjectId are read by the identical mechanism, the object-reference sentinel rather than a plain zero
32. utc.md: Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence, with no gating
33. utc.md: a variable-length list has no fixed slots to reset, so absent and present-but-empty are the same skip; the force-zero-then-refill step exists only for SkillList's eight fixed ranks
34. utc.md: nothing reads this on this path, so there is no absent-value for a reader to hold
35. utc.md: Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence
36. utc.md: nothing on the creature path reads this, so there is no absent-value for a reader to hold
37. utc.md: read one level up by the area loader and only on the GIT blueprint-reference branch, where the presence flag is checked explicitly: an absent TemplateResRef destroys the just-allocated creature and drops the entry
38. utc.md: nothing reads this on the creature path, so there is no absent-value for a reader to hold
