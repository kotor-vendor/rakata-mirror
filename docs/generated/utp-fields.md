<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Animation` | INT | reads it | stamps `0` | [1] |
| `OnFailToOpen` | CResRef | never reads it: this hook belongs to doors; a placeable never reads it | **NOT EXAMINED** |  |
| `Tag` | CExoString | reads it | stamps `""` | [2] |
| `LocName` | CExoLocString | reads it | stamps `empty` | [2] |
| `Description` | CExoLocString | reads it | stamps `empty` | [2] |
| `Conversation` | CResRef | reads it | stamps `""` | [2] |
| `Faction` | DWORD | reads it | stamps `0` | [2] |
| `Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `AnimationState` | BYTE | reads it | stamps `0` | [1] |
| `Open` | BYTE | reads it | stamps `0` | [1] |
| `HP` | SHORT | reads it | stamps `0` | [2] |
| `CurrentHP` | SHORT | reads it | stamps `0` | [3] |
| `Hardness` | BYTE | reads it | stamps `0` | [2] |
| `Fort` | BYTE | reads it | stamps `0` | [2] |
| `Ref` | BYTE | reads it | stamps `0` | [2] |
| `Will` | BYTE | reads it | stamps `0` | [2] |
| `Plot` | BYTE | reads it | keeps `0` | [4] |
| `Useable` | BYTE | reads it | stamps `0` | [2] |
| `Static` | BYTE | reads it | not one constant | [5] |
| `Invulnerable` | BYTE | reads it | keeps `0` | [4] |
| `Min1HP` | BYTE | reads it | keeps `0` | [2] |
| `PartyInteract` | BYTE | reads it | stamps `0` | [2] |
| `HasInventory` | BYTE | reads it | stamps `0` | [6] |
| `DieWhenEmpty` | BYTE | reads it | stamps `0` | [6] |
| `GroundPile` | BYTE | never reads it: the loader reads this and throws the result away, then forces the placeable to a ground pile regardless | **NOT EXAMINED** |  |
| `BodyBag` | BYTE | reads it | keeps `0` | [2] |
| `LightState` | BYTE | reads it | not one constant | [7] |
| `Locked` | BYTE | reads it | stamps `0` | [2] |
| `Lockable` | BYTE | reads it | stamps `0` | [2] |
| `OpenLockDC` | BYTE | reads it | stamps `0` | [2] |
| `CloseLockDC` | BYTE | reads it | stamps `0` | [2] |
| `KeyName` | CExoString | reads it | stamps `""` | [2] |
| `KeyRequired` | BYTE | reads it | stamps `0` | [2] |
| `AutoRemoveKey` | BYTE | reads it | stamps `0` | [2] |
| `PortraitId` | WORD | reads it | stamps `65535` | [8] |
| `Portrait` | CResRef | reads it | stamps `""` | [9] |
| `LoadScreenID` | WORD | never reads it: utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables | not one constant | [10] |
| `TrapType` | BYTE | reads it | keeps `255` | [2] |
| `TrapDisarmable` | BYTE | reads it | stamps `0` | [3] |
| `TrapDetectable` | BYTE | reads it | stamps `0` | [3] |
| `DisarmDC` | BYTE | reads it | stamps `0` | [2] |
| `TrapDetectDC` | BYTE | reads it | stamps `0` | [2] |
| `TrapFlag` | BYTE | reads it | stamps `0` | [2] |
| `TrapOneShot` | BYTE | reads it | stamps `0` | [3] |
| `OnClosed` | CResRef | reads it | stamps `""` | [11] |
| `OnDamaged` | CResRef | reads it | stamps `""` | [11] |
| `OnDeath` | CResRef | reads it | stamps `""` | [11] |
| `OnDisarm` | CResRef | reads it | stamps `""` | [11] |
| `OnHeartbeat` | CResRef | reads it | stamps `""` | [11] |
| `OnInvDisturbed` | CResRef | reads it | stamps `""` | [11] |
| `OnLock` | CResRef | reads it | stamps `""` | [11] |
| `OnMeleeAttacked` | CResRef | reads it | stamps `""` | [11] |
| `OnOpen` | CResRef | reads it | stamps `""` | [11] |
| `OnSpellCastAt` | CResRef | reads it | stamps `""` | [11] |
| `OnTrapTriggered` | CResRef | reads it | stamps `""` | [11] |
| `OnUnlock` | CResRef | reads it | stamps `""` | [2] |
| `OnUsed` | CResRef | reads it | stamps `""` | [11] |
| `OnUserDefined` | CResRef | reads it | stamps `""` | [11] |
| `OnDialog` | CResRef | reads it | stamps `""` | [11] |
| `OnEndDialogue` | CResRef | reads it | stamps `""` | [11] |
| `ItemList` | List | reads it | not one constant | [12] |
| `ItemList.InventoryRes` | CResRef | reads it | **NOT EXAMINED** |  |
| `ItemList.Infinite` | BYTE | never reads it: utp.md: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it | not one constant | [13] |
| `ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | [14] |
| `ItemList.Dropable` | BYTE | reads it | stamps `0` | [15] |
| `ItemList.Repos_PosX` | WORD | reads it | stamps `255` | [16] |
| `ItemList.Repos_PosY` | WORD | never reads it: utp.md: no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only | not one constant | [17] |
| `ItemList.Repos_Posy` | WORD | reads it | stamps `255` | [16] |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | [18] |
| `PaletteID` | BYTE | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | [18] |
| `OpenLockDiff` | BYTE | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | [18] |
| `OpenLockDiffMod` | CHAR | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | [18] |
| `NotBlastable` | BYTE | never reads it: utp.md: read by nothing on the placeable path | not one constant | [18] |
| `Interruptable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Type` | BYTE | reads it | **NOT EXAMINED** |  |
| `IsBodyBag` | BYTE | reads it | keeps `0` | [2] |
| `IsCorpse` | BYTE | reads it | keeps `0` | [19] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default
2. utp.md: the rest are unremarkable unconditional literals
3. utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it
4. utp.md: Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0
5. utp.md: an absent Static is derived from the placeable being usable rather than from a constant
6. utp.md: HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default
7. utp.md: LightState defaults to a placeables.2da LightColor lookup keyed by the already-resolved Appearance, so the value comes from a sibling through table data
8. utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch
9. utp.md: Portrait itself defaults to an empty resref when absent
10. utp.md: nothing reads this on the placeable path, so there is no absent-value for a reader to hold
11. utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty
12. utp.md: an entirely absent ItemList is a pure skip in both readers, LoadPlaceable's own loop and ReadContainerItemsFromGff, neither of which clears the existing inventory first
13. utp.md: nothing reads this on this path, so there is no absent-value for a reader to hold
14. utp.md: LoadPlaceable's own ItemList loop reads exactly one field per entry, ObjectId, defaulting to the object-reference sentinel rather than a plain zero
15. utp.md: a container-nested item resolves Dropable through the shared LoadItem path, where every reachable branch lands on false
16. utp.md: the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree
17. utp.md: no such label exists in the binary, so nothing reads it
18. utp.md: nothing reads this, so there is no absent-value for a reader to hold
19. utp.md: Min1HP, BodyBag, IsBodyBag and IsCorpse carry over the object's constructed value
