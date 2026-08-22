<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Comment` | CExoString | never reads it: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant; we substitute `""` |
| `OpenLockDiff` | BYTE | never reads it: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant; we substitute `0` |
| `OpenLockDiffMod` | CHAR | never reads it: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant; we substitute `0` |
| `NotBlastable` | BYTE | never reads it: read by nothing on the placeable path | not one constant; we substitute `0` |
| `GroundPile` | BYTE | never reads it: the loader reads this and throws the result away, then forces the placeable to a ground pile regardless | **NOT EXAMINED**; we substitute `1` |
| `PaletteID` | BYTE | never reads it: legacy metrics from older tools or other Odyssey games, listed among the placeable fields the engine never reads | not one constant; we substitute `0` |
| `ItemList[].Infinite` | BYTE | never reads it: the Infinite label has exactly two cross-references in the binary, both inside CSWSStore::LoadStore and SaveStore, so no function in this type's item-loading call graph reads it | not one constant; we substitute `0` |
| `ItemList[].Repos_PosY` | WORD | never reads it: no Repos_PosY string exists in swkotor.exe on any object type; the engine reads Repos_PosX and lowercase Repos_Posy only | not one constant; we substitute `0` |
| `LoadScreenID` | WORD | never reads it: utp.md never names the field, and the engine reads it on doors, triggers and areas rather than placeables | not one constant; we substitute `0` |
| `OnFailToOpen` | CResRef | never reads it: this hook belongs to doors; a placeable never reads it | **NOT EXAMINED**; we substitute `""` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | stamps `""` |
| `LocName` | CExoLocString | stamps `empty` |
| `Description` | CExoLocString | stamps `empty` |
| `Conversation` | CResRef | stamps `""` |
| `Faction` | DWORD | stamps `0` |
| `Appearance` | DWORD | **NOT EXAMINED**; we substitute `0` |
| `AnimationState` | BYTE | stamps `0` |
| `Animation` | INT | stamps `0` |
| `Open` | BYTE | stamps `0` |
| `Lockable` | BYTE | stamps `0` |
| `Locked` | BYTE | stamps `0` |
| `KeyRequired` | BYTE | stamps `0` |
| `KeyName` | CExoString | stamps `""` |
| `AutoRemoveKey` | BYTE | stamps `0` |
| `OpenLockDC` | BYTE | stamps `0` |
| `CloseLockDC` | BYTE | stamps `0` |
| `CurrentHP` | SHORT | stamps `0` |
| `HP` | SHORT | stamps `0` |
| `Hardness` | BYTE | stamps `0` |
| `Fort` | BYTE | stamps `0` |
| `Ref` | BYTE | stamps `0` |
| `Will` | BYTE | stamps `0` |
| `Plot` | BYTE | keeps `0` |
| `Invulnerable` | BYTE | keeps `0` |
| `Min1HP` | BYTE | keeps `0` |
| `Static` | BYTE | not one constant; our reader works it out from other fields |
| `Useable` | BYTE | stamps `0` |
| `PartyInteract` | BYTE | stamps `0` |
| `HasInventory` | BYTE | stamps `0` |
| `DieWhenEmpty` | BYTE | stamps `0` |
| `LightState` | BYTE | not one constant; we substitute `0` |
| `Interruptable` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `PortraitId` | WORD | stamps `65535` |
| `Portrait` | CResRef | stamps `""` |
| `BodyBag` | BYTE | keeps `0` |
| `Type` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `IsBodyBag` | BYTE | keeps `0` |
| `IsCorpse` | BYTE | keeps `0` |
| `TrapDetectable` | BYTE | stamps `0` |
| `TrapDetectDC` | BYTE | stamps `0` |
| `TrapDisarmable` | BYTE | stamps `0` |
| `DisarmDC` | BYTE | stamps `0` |
| `TrapFlag` | BYTE | stamps `0` |
| `TrapOneShot` | BYTE | stamps `0` |
| `TrapType` | BYTE | keeps `255` |
| `OnClosed` | CResRef | stamps `""` |
| `OnDamaged` | CResRef | stamps `""` |
| `OnDeath` | CResRef | stamps `""` |
| `OnDisarm` | CResRef | stamps `""` |
| `OnHeartbeat` | CResRef | stamps `""` |
| `OnInvDisturbed` | CResRef | stamps `""` |
| `OnLock` | CResRef | stamps `""` |
| `OnMeleeAttacked` | CResRef | stamps `""` |
| `OnOpen` | CResRef | stamps `""` |
| `OnSpellCastAt` | CResRef | stamps `""` |
| `OnUnlock` | CResRef | stamps `""` |
| `OnUsed` | CResRef | stamps `""` |
| `OnUserDefined` | CResRef | stamps `""` |
| `OnDialog` | CResRef | stamps `""` |
| `OnEndDialogue` | CResRef | stamps `""` |
| `OnTrapTriggered` | CResRef | stamps `""` |
| `ItemList` | List | not one constant; we substitute `container` |
| `ItemList[].InventoryRes` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `ItemList[].Dropable` | BYTE | stamps `0` |
| `ItemList[].Repos_PosX` | WORD | stamps `255` |
| `ItemList[].Repos_Posy` | WORD | stamps `255` |
| `ItemList[].ObjectId` | DWORD | stamps `2130706432` |

