<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `MaxHitPoints` | SHORT | writes it, never reads it back \[1\] | not one constant \[2\] |
| `HitPoints` | SHORT | reads it \[3\] | keeps `1` \[4\] |
| `CurrentHitPoints` | SHORT | reads it \[5\] | not one constant \[6\] |
| `ItemList.Infinite` | BYTE | never reads it \[7\] | not one constant \[8\] |
| `ItemList.Repos_PosX` | WORD | never reads it \[9\] | not one constant \[10\] |
| `ItemList.Repos_PosY` | WORD | never reads it \[9\] | not one constant \[10\] |
| `ItemList.Repos_Posy` | WORD | never reads it \[9\] | not one constant \[10\] |
| `Comment` | CExoString | never reads it \[11\] | not one constant \[12\] |
| `PaletteID` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `SaveWill` | BYTE | never reads it \[13\] | not one constant \[2\] |
| `SaveFortitude` | BYTE | never reads it \[13\] | not one constant \[2\] |
| `BodyVariation` | BYTE | never reads it \[14\] | not one constant \[12\] |
| `TextureVar` | BYTE | never reads it \[14\] | not one constant \[12\] |
| `Morale` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `MoraleRecovery` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `MoraleBreakpoint` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `BlindSpot` | FLOAT | never reads it \[11\] | not one constant \[12\] |
| `MultiplierSet` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `NoPermDeath` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `IgnoreCrePath` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `Hologram` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `WillNotRender` | BYTE | never reads it \[11\] | not one constant \[12\] |
| `LawfulChaotic` | BYTE | never reads it \[11\] | not one constant \[12\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `FirstName` | CExoLocString | stamps `empty` \[15\] |
| `LastName` | CExoLocString | stamps `empty` \[15\] |
| `Description` | CExoLocString | keeps `empty` \[16\] |
| `IsPC` | BYTE | **NOT EXAMINED** |
| `Tag` | CExoString | keeps `""` \[16\] |
| `Conversation` | CResRef | keeps `""` \[16\] |
| `Interruptable` | BYTE | keeps `0` \[17\] |
| `Age` | INT | keeps `0` \[16\] |
| `Gender` | BYTE | keeps `0` \[16\] |
| `StartingPackage` | BYTE | keeps `0` \[16\] |
| `Race` | BYTE | **NOT EXAMINED** |
| `Subrace` | CExoString | keeps `""` \[16\] |
| `SubraceIndex` | BYTE | keeps `0` \[16\] |
| `Deity` | CExoString | keeps `""` \[16\] |
| `Str` | BYTE | keeps `0` \[18\] |
| `Dex` | BYTE | keeps `0` \[18\] |
| `Int` | BYTE | keeps `0` \[18\] |
| `Wis` | BYTE | keeps `0` \[18\] |
| `Con` | BYTE | keeps `0` \[18\] |
| `Cha` | BYTE | keeps `0` \[18\] |
| `NaturalAC` | BYTE | keeps `0` \[16\] |
| `SoundSetFile` | WORD | stamps `65535` \[19\] |
| `Gold` | DWORD | keeps `0` \[20\] |
| `Invulnerable` | BYTE | keeps `0` \[21\] |
| `Plot` | BYTE | keeps `0` \[21\] |
| `Min1HP` | BYTE | keeps `0` \[16\] |
| `PartyInteract` | BYTE | keeps `0` \[16\] |
| `NotReorienting` | BYTE | keeps `0` \[22\] |
| `Disarmable` | BYTE | keeps `0` \[16\] |
| `Experience` | DWORD | keeps `0` \[23\] |
| `PortraitId` | WORD | stamps `65535` \[24\] |
| `Portrait` | CResRef | keeps `""` \[16\] |
| `GoodEvil` | BYTE | keeps `0` \[16\] |
| `Color_Skin` | BYTE | keeps `0` \[16\] |
| `Color_Hair` | BYTE | keeps `0` \[16\] |
| `Color_Tattoo1` | BYTE | keeps `0` \[16\] |
| `Color_Tattoo2` | BYTE | keeps `0` \[16\] |
| `Phenotype` | INT | keeps `0` \[16\] |
| `Appearance_Type` | WORD | keeps `0` \[16\] |
| `Appearance_Head` | BYTE | keeps `0` \[25\] |
| `DuplicatingHead` | BYTE | keeps `0` \[16\] |
| `UseBackupHead` | BYTE | keeps `0` \[16\] |
| `FactionID` | WORD | keeps `0` \[16\] |
| `ChallengeRating` | FLOAT | keeps `0.0` \[16\] |
| `AIState` | INT | keeps `0` \[16\] |
| `BodyBag` | BYTE | keeps `0` \[17\] |
| `PerceptionRange` | BYTE | stamps `11` \[26\] |
| `willbonus` | SHORT | keeps `0` \[27\] |
| `fortbonus` | SHORT | keeps `0` \[27\] |
| `refbonus` | SHORT | keeps `0` \[27\] |
| `ForcePoints` | SHORT | keeps `0` \[28\] |
| `CurrentForce` | SHORT | not one constant \[29\] |
| `SkillPoints` | WORD | keeps `0` \[30\] |
| `MovementRate` | BYTE | not one constant \[31\] |
| `WalkRate` | INT | not one constant \[32\] |
| `CreatureSize` | INT | stamps `3` \[33\] |
| `IsDestroyable` | BYTE | stamps `1` \[34\] |
| `IsRaiseable` | BYTE | stamps `1` \[33\] |
| `DeadSelectable` | BYTE | stamps `1` \[33\] |
| `AmbientAnimState` | BYTE | stamps `0` \[34\] |
| `Animation` | INT | stamps `10000` \[35\] |
| `CreatnScrptFird` | BYTE | stamps `0` \[34\] |
| `PM_IsDisguised` | BYTE | stamps `0` \[34\] |
| `PM_Appearance` | WORD | stamps `0` \[34\] |
| `Listening` | BYTE | stamps `0` \[34\] |
| `AreaId` | DWORD | stamps `0` \[36\] |
| `DetectMode` | BYTE | stamps `0` \[37\] |
| `StealthMode` | BYTE | stamps `0` \[34\] |
| `ScriptHeartbeat` | CResRef | keeps `"default"` \[38\] |
| `ScriptOnNotice` | CResRef | keeps `"default"` \[38\] |
| `ScriptSpellAt` | CResRef | keeps `"default"` \[38\] |
| `ScriptAttacked` | CResRef | keeps `"default"` \[38\] |
| `ScriptDamaged` | CResRef | keeps `"default"` \[38\] |
| `ScriptDisturbed` | CResRef | keeps `"default"` \[38\] |
| `ScriptEndRound` | CResRef | keeps `"default"` \[38\] |
| `ScriptDialogue` | CResRef | keeps `"default"` \[38\] |
| `ScriptSpawn` | CResRef | keeps `"default"` \[38\] |
| `ScriptRested` | CResRef | keeps `"default"` \[38\] |
| `ScriptDeath` | CResRef | keeps `"default"` \[38\] |
| `ScriptUserDefine` | CResRef | keeps `"default"` \[38\] |
| `ScriptOnBlocked` | CResRef | keeps `"default"` \[38\] |
| `ScriptEndDialogu` | CResRef | keeps `"default"` \[38\] |
| `ClassList` | List | **NOT EXAMINED** |
| `ClassList.KnownList0` | List | not one constant \[39\] |
| `ClassList.Class` | INT | **NOT EXAMINED** |
| `ClassList.ClassLevel` | SHORT | **NOT EXAMINED** |
| `ClassList.SpellsPerDayList` | List | not one constant \[40\] |
| `FeatList` | List | **NOT EXAMINED** |
| `FeatList.Feat` **(required)** | WORD | **NOT EXAMINED** |
| `SkillList` | List | not one constant \[41\] |
| `SkillList.Rank` **(required)** | BYTE | **NOT EXAMINED** |
| `Equip_ItemList` | List | **NOT EXAMINED** |
| `Equip_ItemList.EquippedRes` **(required)** | CResRef | not one constant \[42\] |
| `Equip_ItemList.ObjectId` | DWORD | stamps `2130706432` \[43\] |
| `Equip_ItemList.Dropable` | BYTE | stamps `0` \[44\] |
| `ItemList` | List | not one constant \[45\] |
| `ItemList.InventoryRes` **(required)** | CResRef | not one constant \[42\] |
| `ItemList.ObjectId` | DWORD | stamps `2130706432` \[43\] |
| `ItemList.Dropable` | BYTE | stamps `0` \[46\] |
| `SpecAbilityList` | List | not one constant \[45\] |
| `SpecAbilityList.Spell` **(required)** | WORD | **NOT EXAMINED** |
| `SpecAbilityList.SpellFlags` | BYTE | **NOT EXAMINED** |
| `SpecAbilityList.SpellCasterLevel` | BYTE | **NOT EXAMINED** |
| `LvlStatList` | List | not one constant \[45\] |
| `TemplateResRef` | CResRef | not one constant \[47\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. the field-name string has exactly two cross-references in the binary, both writers, and zero readers anywhere on any path
2. [utc.md](utc.md): nothing reads this back, so there is no absent-value for a reader to hold
3. [utc.md](utc.md): read on the stats path, and traced past the carry-over to its origin
4. [utc.md](utc.md): the read carries over the object's current hit points, and the object constructor sets that to 1 before any GFF field is read, so a blueprint omitting this leaves the creature on 1 hit point
5. [utc.md](utc.md): read on the stats path, immediately after HitPoints
6. [utc.md](utc.md): derives from whatever HitPoints resolved to, so no literal describes it in general; where HitPoints is also absent the chain bottoms out at the constructor's 1
7. [utc.md](utc.md): the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it
8. [utc.md](utc.md): nothing reads this on this path, so there is no absent-value for a reader to hold
9. never read anywhere in the creature item-loading call graph; the only reader of either label is ReadContainerItemsFromGff, serving placeable and store containers, which no creature load reaches
10. [utc.md](utc.md): nothing on the creature path reads this, so there is no absent-value for a reader to hold
11. [utc.md](utc.md): the field-name string does not exist anywhere in swkotor.exe, so no creature function can look it up; a binary-wide string-existence check settles this as never read rather than read and ignored
12. [utc.md](utc.md): nothing reads this on the creature path, so there is no absent-value for a reader to hold
13. the template's own save-throw fields are ignored; the engine computes saving throws from base plus ability modifier plus active effects and reads these never
14. [utc.md](utc.md): the string exists in the binary but its only cross-references are the item loader and saver, so it is a real field name on a different format and no creature function reads it
15. [utc.md](utc.md): FirstName and LastName are read against a freshly default-constructed empty localized string, so an absent one overwrites rather than carrying over
16. [utc.md](utc.md): the read fallback is the object's own current value, stamped back unconditionally, so an absent field is a no-op on a freshly constructed load
17. [utc.md](utc.md): BodyBag and Interruptable are read live via an ordinary carry-over byte read, unlike the identically-named dead field on UTD and UTP
18. [utc.md](utc.md): the constructor initializes all six ability scores to a literal 0 before any read, so an absent score resolves to 0 rather than a tabletop 10
19. [utc.md](utc.md): a soundset.2da row index read as a WORD despite the resref-shaped name, constructing to -1, the same nothing-assigned sentinel PortraitId and FactionID use
20. [utc.md](utc.md): unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSCreature::gold, proxied through GetGold and SetGold
21. [utc.md](utc.md): the Invulnerable and Plot labels both land in one member, with a final fallback of the object's own prior plot value
22. [utc.md](utc.md): unconditional carry-over on the stats path, the read's own default being the object's current value; the backing storage is CSWSObject::reorienting, which constructs to 1, so the inverted label constructs to 0
23. [utc.md](utc.md): Experience is absent from every vanilla file; the constructor holds 0 and SetExperience refuses to lower XP, so both sides agree
24. [utc.md](utc.md): PortraitId uses a fresh literal sentinel 0xFFFF, which fails the same < 0xFFFE check and routes to the Portrait resref path
25. [utc.md](utc.md): the head constructor default is 0; the engine override of 0 to 1 checks the resolved value rather than presence, so it is resolution and not a read fallback
26. [utc.md](utc.md): a non-PC PerceptionRange defaults to a hardcoded literal 11, itself the sentinel routing into the appearance.2da lookup, and the field is never read at all for a PC
27. [utc.md](utc.md): unconditional carry-over on the stats path, the read's own default being the object's current value; the permanent-bonus bytes construct to 0
28. [utc.md](utc.md): the save-snapshot table gives this field's blueprint-path answer directly: unconditional, carrying over the object's own constructed value of 0
29. [utc.md](utc.md): sibling-derived rather than carried over independently, so no literal describes the absent case; CurrentForce derives from ForcePoints
30. [utc.md](utc.md): the flat top-level read is the ordinary idiom, its default being the top-level member's own constructed value; the separate per-entry read inside LvlStatList borrows from this same member and is not modelled here
31. [utc.md](utc.md): MovementRate falls back to the WalkRate label; what the pair resolves to when neither is present is not documented
32. [utc.md](utc.md): WalkRate falls back to the object's current movement_rate, the mirror of the MovementRate-falls-back-to-WalkRate rule
33. [utc.md](utc.md): LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0
34. [utc.md](utc.md): LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field
35. [utc.md](utc.md): LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 10001, which CSWSCreature's constructor reaches through its own SetAnimation call
36. [utc.md](utc.md): LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 0x7F000000: the read genuinely stamps a plain zero despite the field being an object reference
37. [utc.md](utc.md): LoadCreature's default-if-absent arguments are hardcoded literals baked into each read call site rather than live reads of the object's current field, and this one disagrees with the true constructed value of 1, which an internal SetDetectMode call reaches after LoadCreature returns
38. [utc.md](utc.md): the creature constructor pre-arms all fourteen script slots with the literal `default` before any GFF read happens
39. [utc.md](utc.md): an absent or empty KnownList0 simply leaves that class with zero known powers, no abort
40. [utc.md](utc.md): a Jedi-only SpellsPerDayList/NumSpellsLeft block; an absent list is a soft no-op
41. [utc.md](utc.md): an absent SkillList skips the block and leaves the eight skill ranks at whatever they held, eight zeroes on a fresh load, which is a structured value rather than one constant
42. [utc.md](utc.md): presence-gated, and a missing or unresolvable resref destroys the freshly-allocated item on the spot; a resref-less entry is dropped entirely rather than kept with an empty resref
43. [utc.md](utc.md): a creature's Equip_ItemList and ItemList ObjectId are read by the identical mechanism, the object-reference sentinel rather than a plain zero
44. [utc.md](utc.md): Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence, with no gating
45. [utc.md](utc.md): a variable-length list has no fixed slots to reset, so absent and present-but-empty are the same skip; the force-zero-then-refill step exists only for SkillList's eight fixed ranks
46. [utc.md](utc.md): Dropable is unconditional on both item lists, a literal 0 stamped regardless of presence
47. [utc.md](utc.md): read one level up by the area loader and only on the GIT blueprint-reference branch, where the presence flag is checked explicitly: an absent TemplateResRef destroys the just-allocated creature and drops the entry
