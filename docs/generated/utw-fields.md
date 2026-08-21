<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

#### What the engine does with each field

| Field | Type | Engine | When absent |
|---|---|---|---|
| `Appearance` | BYTE | never reads it \[1\] | not one constant; we substitute `0` \[2\] |

#### Fields nobody has examined

Whether the engine reads these has not been established, which is not the same as establishing that it does not. Where **When absent** carries an answer, that half is settled.

| Field | Type | When absent |
|---|---|---|
| `TemplateResRef` | CResRef | **NOT EXAMINED**; we substitute `""` |
| `Tag` | CExoString | stamps `""` \[3\] |
| `LocalizedName` | CExoLocString | stamps `empty` \[3\] |
| `HasMapNote` | BYTE | keeps `0` \[4\] |
| `MapNoteEnabled` | BYTE | stamps `0` \[5\] |
| `MapNote` | CExoLocString | keeps `empty` \[4\] |
| `PaletteID` | BYTE | **NOT EXAMINED**; we substitute `0` |
| `Comment` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `LinkedTo` | CExoString | **NOT EXAMINED**; we substitute `""` |
| `Description` | CExoLocString | **NOT EXAMINED**; we substitute `empty` |
| `XPosition` | FLOAT | stamps `0.0` \[6\] |
| `YPosition` | FLOAT | stamps `0.0` \[6\] |
| `ZPosition` | FLOAT | stamps `0.0` \[6\] |
| `XOrientation` | FLOAT | not one constant \[7\] |
| `YOrientation` | FLOAT | not one constant \[7\] |
| `ZOrientation` | FLOAT | not one constant \[7\] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. [utw.md](utw.md): a placed waypoint has no rendered model to select, and LoadWaypoint's fully-decompiled field list has no room for it
2. [utw.md](utw.md): nothing reads this, so there is no absent-value for a reader to hold
3. [utw.md](utw.md): both are read with an empty-value literal default and applied unconditionally, LoadWaypoint's own presence flag captured and never inspected, so an absent field overwrites with empty rather than leaving a prior value
4. [utw.md](utw.md): an absent MapNote on an otherwise-HasMapNote=1 file discards the whole trio silently, leaving the waypoint at its constructed defaults
5. [utw.md](utw.md): MapNoteEnabled's own default is an unconditional literal 0, not a carry-over, and unlike MapNote its own presence is never separately checked
6. [utw.md](utw.md): LoadWaypoint unconditionally reads all six placement components and applies them before anything else, each falling back to a literal 0.0 if individually absent with no presence check consulted afterward
7. [utw.md](utw.md): below a magnitude of 1e-9 Normalize does not divide at all and snaps to a sentinel facing of (1.0, 0.0, 0.0), so a fully-absent orientation vector lands there rather than on the component's own literal
