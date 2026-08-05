<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `Tag` | CExoString | reads it | stamps `""` | utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value |
| `LocalizedName` | CExoLocString | reads it | stamps `empty` | utw.md: both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value |
| `HasMapNote` | BYTE | reads it | keeps `0` | utw.md: an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults |
| `MapNoteEnabled` | BYTE | reads it | stamps `0` | utw.md: MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked |
| `MapNote` | CExoLocString | reads it | keeps `empty` | utw.md: an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults |
| `XPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `YPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `ZPosition` | FLOAT | reads it | stamps `0.0` | utw.md: LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward |
| `XOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `YOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `ZOrientation` | FLOAT | reads it | not one constant | utw.md: below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal |
| `TemplateResRef` | CResRef | reads it | **NOT EXAMINED** |  |
| `Appearance` | BYTE | never reads it: utw.md: a placed waypoint has no rendered model to select, and LoadWaypoint's fully-decompiled field list has no room for it | not one constant | utw.md: nothing reads this, so there is no absent-value for a reader to hold |
| `PaletteID` | BYTE | reads it | **NOT EXAMINED** |  |
| `Comment` | CExoString | reads it | **NOT EXAMINED** |  |
| `LinkedTo` | CExoString | reads it | **NOT EXAMINED** |  |
| `Description` | CExoLocString | reads it | **NOT EXAMINED** |  |
