<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Appearance` | BYTE | never reads it: a placed waypoint has no rendered model to select, and LoadWaypoint's fully-decompiled field list has no room for it | not one constant; we substitute `0` |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | stamps `""` |
| `LocalizedName` | CExoLocString | stamps `empty` |
| `HasMapNote` | BYTE | keeps `0` |
| `MapNoteEnabled` | BYTE | stamps `0` |
| `MapNote` | CExoLocString | keeps `empty` |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `LinkedTo` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `XPosition` | FLOAT | stamps `0.0` |
| `YPosition` | FLOAT | stamps `0.0` |
| `ZPosition` | FLOAT | stamps `0.0` |
| `XOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `YOrientation` | FLOAT | not one constant; we substitute `0.0` |
| `ZOrientation` | FLOAT | not one constant; we substitute `0.0` |

