<!-- Generated from the schema. Edit the schema, then run
     cargo test --test gen_field_tables -- --ignored -->

| Field | Type | Engine | When absent | Source |
|---|---|---|---|---|
| `FactionList` | List | **NOT EXAMINED** | **NOT EXAMINED** |  |
| `FactionList.FactionName` | CExoString | **NOT EXAMINED** | stamps `""` | [1] |
| `FactionList.FactionParentID` | DWORD | **NOT EXAMINED** | stamps `0` | [2] |
| `FactionList.FactionGlobal` | WORD | **NOT EXAMINED** | stamps `1` | [3] |
| `RepList` | List | **NOT EXAMINED** | not one constant | [4] |
| `RepList.FactionID1` | DWORD | **NOT EXAMINED** | stamps `0` | [5] |
| `RepList.FactionID2` | DWORD | **NOT EXAMINED** | stamps `0` | [6] |
| `RepList.FactionRep` | DWORD | **NOT EXAMINED**. **Required** | stamps `0` | [7] |

**Sources.** Each is an audited finding, quoted rather than cited by line number. A number appearing on many rows means one passage settles all of them.

1. fac.md: FactionName defaults to a literal empty string when absent, unconditionally; an empty name stays in the roster but matches none of the six special named roles
2. fac.md: LoadFactionsFromSaveGame reads the field through the ordinary reader with a literal 0 default; the 0xFFFFFFFF every real save carries belongs to the fresh-game seeding path, which never calls a field reader for it
3. fac.md: a missing FactionGlobal defaults to 1, global
4. fac.md: reputation is stored sparsely and an absent list leaves every pair at the rebuilt baseline of 100
5. fac.md: defaults to a literal 0, which passes the row check as a legitimate faction index, so the entry is written against faction 0 rather than dropped
6. fac.md: defaults to a literal 0, which fails the strictly-greater-than-zero check the write is gated on, so the whole entry is silently skipped
7. fac.md: an absent FactionRep on a present entry writes a standing of 0, hostile, into the matrix; separately the loader reuses one found-flag per entry and checks it only after this read, so the absence also truncates every RepList entry that follows
