<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `FactionList` | List | reads it | **NOT EXAMINED** |  |
| `FactionList.FactionName` | CExoString | reads it | stamps `""` | fac.md: FactionName defaults to a literal empty string when absent, unconditionally; an empty name stays in the roster but matches none of the six special named roles |
| `FactionList.FactionParentID` | DWORD | reads it | stamps `0` | fac.md: LoadFactionsFromSaveGame reads the field through the ordinary reader with a literal 0 default; the 0xFFFFFFFF every real save carries belongs to the fresh-game seeding path, which never calls a field reader for it |
| `FactionList.FactionGlobal` | WORD | reads it | stamps `1` | fac.md: a missing FactionGlobal defaults to 1, global |
| `RepList` | List | reads it | not one constant | fac.md: reputation is stored sparsely and an absent list leaves every pair at the rebuilt baseline of 100 |
| `RepList.FactionID1` | DWORD | reads it | stamps `0` | fac.md: defaults to a literal 0, which passes the row check as a legitimate faction index, so the entry is written against faction 0 rather than dropped |
| `RepList.FactionID2` | DWORD | reads it | stamps `0` | fac.md: defaults to a literal 0, which fails the strictly-greater-than-zero check the write is gated on, so the whole entry is silently skipped |
| `RepList.FactionRep` | DWORD | reads it. **Required** | stamps `0` | fac.md: an absent FactionRep on a present entry writes a standing of 0, hostile, into the matrix; separately the loader reuses one found-flag per entry and checks it only after this read, so the absence also truncates every RepList entry that follows |
