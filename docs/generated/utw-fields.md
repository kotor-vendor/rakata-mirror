<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `LocalizedName` | CExoLocString | **NOT EXAMINED** | stamps `empty` | [1] |
| `HasMapNote` | BYTE | **NOT EXAMINED** | keeps `0` | [2] |
| `MapNoteEnabled` | BYTE | **NOT EXAMINED** | stamps `0` | [3] |
| `MapNote` | CExoLocString | **NOT EXAMINED** | keeps `empty` | [2] |
| `XPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `YPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `ZPosition` | FLOAT | **NOT EXAMINED** | stamps `0.0` | [4] |
| `XOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [5] |
| `YOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [5] |
| `ZOrientation` | FLOAT | **NOT EXAMINED** | not one constant | [5] |
| `TemplateResRef` | CResRef | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Appearance` | BYTE | never reads it: utw.md: a placed waypoint has no rendered model to select, and LoadWaypoint's fully-decompiled field list has no room for it | not one constant | [6] |
| `PaletteID` | BYTE | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Comment` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `LinkedTo` | CExoString | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `Description` | CExoLocString | **NOT EXAMINED** | **NOT EXAMINED** |  |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value
2. utw.md: an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults
3. utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked
4. utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward
5. utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal
6. utw.md: nothing reads this, so there is no absent-value for a reader to hold
