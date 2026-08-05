<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Animation` | INT | reads it | stamps `0` | utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default |
| `OnFailToOpen` | CResRef | never reads it: this hook belongs to doors; a placeable never reads it | **NOT EXAMINED** |  |
| `Tag` | CExoString | reads it | stamps `""` | utp.md: the rest are unremarkable unconditional literals |
| `LocName` | CExoLocString | reads it | stamps `empty` | utp.md: the rest are unremarkable unconditional literals |
| `Description` | CExoLocString | reads it | stamps `empty` | utp.md: the rest are unremarkable unconditional literals |
| `Conversation` | CResRef | reads it | stamps `""` | utp.md: the rest are unremarkable unconditional literals |
| `Faction` | DWORD | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Appearance` | DWORD | reads it | **NOT EXAMINED** |  |
| `AnimationState` | BYTE | reads it | stamps `0` | utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default |
| `Open` | BYTE | reads it | stamps `0` | utp.md: Open, Animation and AnimationState are each ordinary unconditional literal reads; the gating between them is a chain, not a default |
| `HP` | SHORT | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `CurrentHP` | SHORT | reads it | stamps `0` | utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it |
| `Hardness` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Fort` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Ref` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Will` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Plot` | BYTE | reads it | keeps `0` | utp.md: Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0 |
| `Useable` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Static` | BYTE | reads it | not one constant | utp.md: an absent Static is derived from the placeable being usable rather than from a constant |
| `Invulnerable` | BYTE | reads it | keeps `0` | utp.md: Invulnerable and Plot feed one member and the loader tries Invulnerable first, both carrying over the constructed 0 |
| `Min1HP` | BYTE | reads it | keeps `0` | utp.md: the rest are unremarkable unconditional literals |
| `PartyInteract` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `HasInventory` | BYTE | reads it | stamps `0` | utp.md: HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default |
| `DieWhenEmpty` | BYTE | reads it | stamps `0` | utp.md: HasInventory and DieWhenEmpty are both ordinary unconditional byte reads with a literal 0 default; the surprise is the label-to-member wiring, not the default |
| `GroundPile` | BYTE | never reads it: the loader reads this and throws the result away, then forces the placeable to a ground pile regardless | **NOT EXAMINED** |  |
| `BodyBag` | BYTE | reads it | keeps `0` | utp.md: the rest are unremarkable unconditional literals |
| `LightState` | BYTE | reads it | not one constant | utp.md: LightState defaults to a placeables.2da LightColor lookup keyed by the already-resolved Appearance, so the value comes from a sibling through table data |
| `Locked` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `Lockable` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `OpenLockDC` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `CloseLockDC` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `KeyName` | CExoString | reads it | stamps `""` | utp.md: the rest are unremarkable unconditional literals |
| `KeyRequired` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `AutoRemoveKey` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `PortraitId` | WORD | reads it | stamps `65535` | utp.md: an absent PortraitId defaults to the literal sentinel 0xFFFF, which fails the < 0xFFFE check and routes to the string Portrait branch |
| `Portrait` | CResRef | reads it | stamps `""` | utp.md: Portrait itself defaults to an empty resref when absent |
| `LoadScreenID` | WORD | never reads it: utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables | not one constant | utp.md: nothing reads this on the placeable path, so there is no absent-value for a reader to hold |
| `TrapType` | BYTE | reads it | keeps `255` | utp.md: the rest are unremarkable unconditional literals |
| `TrapDisarmable` | BYTE | reads it | stamps `0` | utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it |
| `TrapDetectable` | BYTE | reads it | stamps `0` | utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it |
| `DisarmDC` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `TrapDetectDC` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `TrapFlag` | BYTE | reads it | stamps `0` | utp.md: the rest are unremarkable unconditional literals |
| `TrapOneShot` | BYTE | reads it | stamps `0` | utp.md: the constructor arms HP, CurrentHP and all three trap flags, and each read stamps a hardcoded 0 over it |
| `OnClosed` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnDamaged` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnDeath` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnDisarm` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnHeartbeat` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnInvDisturbed` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnLock` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnMeleeAttacked` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnOpen` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnSpellCastAt` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnTrapTriggered` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnUnlock` | CResRef | reads it | stamps `""` | utp.md: the rest are unremarkable unconditional literals |
| `OnUsed` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnUserDefined` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnDialog` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `OnEndDialogue` | CResRef | reads it | stamps `""` | utp.md: a placeable constructor never pre-arms its script slots, so an absent hook is genuinely empty |
| `ItemList` | List | reads it | not one constant | utp.md: an entirely absent ItemList is a pure skip in both readers, LoadPlaceable's own loop and ReadContainerItemsFromGff, neither of which clears the existing inventory first |
| `ItemList.InventoryRes` | CResRef | reads it | **NOT EXAMINED** |  |
| `ItemList.Infinite` | BYTE | never reads it: utp.md: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it | not one constant | utp.md: nothing reads this on this path, so there is no absent-value for a reader to hold |
| `ItemList.ObjectId` | DWORD | reads it | stamps `2130706432` | utp.md: LoadPlaceable's own ItemList loop reads exactly one field per entry, ObjectId, defaulting to the object-reference sentinel rather than a plain zero |
| `ItemList.Dropable` | BYTE | reads it | stamps `0` | utp.md: a container-nested item resolves Dropable through the shared LoadItem path, where every reachable branch lands on false |
| `ItemList.Repos_PosX` | WORD | reads it | stamps `255` | utp.md: the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree |
| `ItemList.Repos_PosY` | WORD | never reads it: utp.md: no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only | not one constant | utp.md: no such label exists in the binary, so nothing reads it |
| `ItemList.Repos_Posy` | WORD | reads it | stamps `255` | utp.md: the engine's read takes a BYTE defaulting to the sentinel 0xFF rather than a plain zero; every vanilla file declares the field as WORD, so the width the file carries and the width the read asks for disagree |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | utp.md: nothing reads this, so there is no absent-value for a reader to hold |
| `PaletteID` | BYTE | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | utp.md: nothing reads this, so there is no absent-value for a reader to hold |
| `OpenLockDiff` | BYTE | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | utp.md: nothing reads this, so there is no absent-value for a reader to hold |
| `OpenLockDiffMod` | CHAR | never reads it: utp.md: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant | utp.md: nothing reads this, so there is no absent-value for a reader to hold |
| `NotBlastable` | BYTE | never reads it: utp.md: read by nothing on the placeable path | not one constant | utp.md: nothing reads this, so there is no absent-value for a reader to hold |
| `Interruptable` | BYTE | reads it | **NOT EXAMINED** |  |
| `Type` | BYTE | reads it | **NOT EXAMINED** |  |
| `IsBodyBag` | BYTE | reads it | keeps `0` | utp.md: the rest are unremarkable unconditional literals |
| `IsCorpse` | BYTE | reads it | keeps `0` | utp.md: Min1HP, BodyBag, IsBodyBag and IsCorpse carry over the object's constructed value |
