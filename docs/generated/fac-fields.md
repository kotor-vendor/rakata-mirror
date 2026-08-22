<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `FactionList` | List | **NOT EXAMINED**; we substitute `container` |
| `FactionList[].FactionName` | CExoString | stamps `""` |
| `FactionList[].FactionParentID` | DWORD | stamps `0` |
| `FactionList[].FactionGlobal` | WORD | stamps `1` |
| `RepList` | List | not one constant; we substitute `container` |
| `RepList[].FactionID1` | DWORD | stamps `0` |
| `RepList[].FactionID2` | DWORD | stamps `0` |
| `RepList[].FactionRep` **(required)** | DWORD | stamps `0` |

