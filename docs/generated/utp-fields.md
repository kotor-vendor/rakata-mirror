<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `OnFailToOpen` | CResRef | never reads it \[1\] | **NOT EXAMINED** |
| `GroundPile` | BYTE | never reads it \[2\] | **NOT EXAMINED**; we substitute `1` |
| `LoadScreenID` | WORD | never reads it \[3\] | not one constant \[4\] |
| `ItemList.Infinite` | BYTE | never reads it \[5\] | not one constant \[6\] |
| `ItemList.Repos_PosY` | WORD | never reads it \[7\] | not one constant \[8\] |
| `Comment` | CExoString | never reads it \[9\] | not one constant \[10\] |
| `PaletteID` | BYTE | never reads it \[9\] | not one constant \[10\] |
| `OpenLockDiff` | BYTE | never reads it \[9\] | not one constant \[10\] |
| `OpenLockDiffMod` | CHAR | never reads it \[9\] | not one constant \[10\] |
| `NotBlastable` | BYTE | never reads it \[11\] | not one constant \[10\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `Animation` | INT | stamps `0` \[12\] |
| `Tag` | CExoString | stamps `""` \[13\] |
| `LocName` | CExoLocString | stamps `empty` \[13\] |
| `Description` | CExoLocString | stamps `empty` \[13\] |
| `Conversation` | CResRef | stamps `""` \[13\] |
| `Faction` | DWORD | stamps `0` \[13\] |
| `Appearance` | DWORD | **NOT EXAMINED** |
| `AnimationState` | BYTE | stamps `0` \[12\] |
| `Open` | BYTE | stamps `0` \[12\] |
| `HP` | SHORT | stamps `0` \[13\] |
| `CurrentHP` | SHORT | stamps `0` \[14\] |
| `Hardness` | BYTE | stamps `0` \[13\] |
| `Fort` | BYTE | stamps `0` \[13\] |
| `Ref` | BYTE | stamps `0` \[13\] |
| `Will` | BYTE | stamps `0` \[13\] |
| `Plot` | BYTE | keeps `0` \[15\] |
| `Useable` | BYTE | stamps `0` \[13\] |
| `Static` | BYTE | not one constant \[16\] |
| `Invulnerable` | BYTE | keeps `0` \[15\] |
| `Min1HP` | BYTE | keeps `0` \[13\] |
| `PartyInteract` | BYTE | stamps `0` \[13\] |
| `HasInventory` | BYTE | stamps `0` \[17\] |
| `DieWhenEmpty` | BYTE | stamps `0` \[17\] |
| `BodyBag` | BYTE | keeps `0` \[13\] |
| `LightState` | BYTE | not one constant \[18\] |
| `Locked` | BYTE | stamps `0` \[13\] |
| `Lockable` | BYTE | stamps `0` \[13\] |
| `OpenLockDC` | BYTE | stamps `0` \[13\] |
| `CloseLockDC` | BYTE | stamps `0` \[13\] |
| `KeyName` | CExoString | stamps `""` \[13\] |
| `KeyRequired` | BYTE | stamps `0` \[13\] |
| `AutoRemoveKey` | BYTE | stamps `0` \[13\] |
| `PortraitId` | WORD | stamps `65535` \[19\] |
| `Portrait` | CResRef | stamps `""` \[20\] |
| `TrapType` | BYTE | keeps `255` \[13\] |
| `TrapDisarmable` | BYTE | stamps `0` \[14\] |
| `TrapDetectable` | BYTE | stamps `0` \[14\] |
| `DisarmDC` | BYTE | stamps `0` \[13\] |
| `TrapDetectDC` | BYTE | stamps `0` \[13\] |
| `TrapFlag` | BYTE | stamps `0` \[13\] |
| `TrapOneShot` | BYTE | stamps `0` \[14\] |
| `OnClosed` | CResRef | stamps `""` \[21\] |
| `OnDamaged` | CResRef | stamps `""` \[21\] |
| `OnDeath` | CResRef | stamps `""` \[21\] |
| `OnDisarm` | CResRef | stamps `""` \[21\] |
| `OnHeartbeat` | CResRef | stamps `""` \[21\] |
| `OnInvDisturbed` | CResRef | stamps `""` \[21\] |
| `OnLock` | CResRef | stamps `""` \[21\] |
| `OnMeleeAttacked` | CResRef | stamps `""` \[21\] |
| `OnOpen` | CResRef | stamps `""` \[21\] |
| `OnSpellCastAt` | CResRef | stamps `""` \[21\] |
| `OnTrapTriggered` | CResRef | stamps `""` \[21\] |
| `OnUnlock` | CResRef | stamps `""` \[13\] |
| `OnUsed` | CResRef | stamps `""` \[21\] |
| `OnUserDefined` | CResRef | stamps `""` \[21\] |
| `OnDialog` | CResRef | stamps `""` \[21\] |
| `OnEndDialogue` | CResRef | stamps `""` \[21\] |
| `ItemList` | List | not one constant \[22\] |
| `ItemList.InventoryRes` | CResRef | **NOT EXAMINED** |
| `ItemList.ObjectId` | DWORD | stamps `2130706432` \[23\] |
| `ItemList.Dropable` | BYTE | stamps `0` \[24\] |
| `ItemList.Repos_PosX` | WORD | stamps `255` \[25\] |
| `ItemList.Repos_Posy` | WORD | stamps `255` \[25\] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** |
| `Interruptable` | BYTE | **NOT EXAMINED** |
| `Type` | BYTE | **NOT EXAMINED** |
| `IsBodyBag` | BYTE | keeps `0` \[13\] |
| `IsCorpse` | BYTE | keeps `0` \[26\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. this hook belongs to doors; a placeable never reads it
2. the loader reads this and throws the result away, then forces the placeable to a ground pile regardless
3. utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables
4. [utp.md](utp.md): nothing reads this on the placeable path, so there is no absent-value for a reader to hold
5. [utp.md](utp.md): the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it
6. [utp.md](utp.md): nothing reads this on this path, so there is no absent-value for a reader to hold
7. [utp.md](utp.md): no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only
8. [utp.md](utp.md): no such label exists in the binary, so nothing reads it
9. [utp.md](utp.md): legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads
10. [utp.md](utp.md): nothing reads this, so there is no absent-value for a reader to hold
11. [utp.md](utp.md): read by nothing on the placeable path
12. [utp.md](utp.md): Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default
13. [utp.md](utp.md): the rest are unremarkable unconditional literals
14. [utp.md](utp.md): the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it
15. [utp.md](utp.md): Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0
16. [utp.md](utp.md): an absent Static is derived from the placeable being usable rather than from a constant
17. [utp.md](utp.md): HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default
18. [utp.md](utp.md): LightState defaults to a placeables.2da LightColor lookup keyed by the already-resolved Appearance, so the value comes from a sibling through table data
19. [utp.md](utp.md): an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch
20. [utp.md](utp.md): Portrait itself defaults to an empty resref when absent
21. [utp.md](utp.md): a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty
22. [utp.md](utp.md): an entirely absent ItemList is a pure skip in both readers, LoadPlaceable's own loop and ReadContainerItemsFromGff, neither of which clears the existing inventory first
23. [utp.md](utp.md): LoadPlaceable's own ItemList loop reads exactly one field per entry, ObjectId, defaulting to the object-reference sentinel rather than a plain zero
24. [utp.md](utp.md): a container-nested item resolves Dropable through the shared LoadItem path, where every reachable branch lands on false
25. [utp.md](utp.md): the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree
26. [utp.md](utp.md): Min1HP, BodyBag, IsBodyBag and IsCorpse carry over the object's constructed value
