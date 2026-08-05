# JRL Format (Journal)

**Description**: A `.jrl` file is the quest journal: a list of categories, each a quest with its own list of numbered entries. Entry text is what the player reads in the journal UI, and the entry number a script sets is what selects which text is shown and whether the quest reads as finished.

### At a Glance
| Property | Value |
|---|---|
| **Extension(s)** | `.jrl` |
| **Magic Signature** | `JRL ` / `V3.2` |
| **Type** | Quest journal |
| **Rust Reference** | No typed view. Read as a generic [GFF](index.md) tree via `rakata_formats::Gff`. |

**Population**: four files in a retail install, so they are named rather than counted. `global` in `data/_newbif.bif`, and a `module.jrl` in each of `modules/tar_m02ab_s.rim`, `modules/tar_m02ad_s.rim` and `modules/tar_m04aa_s.rim`. The last of those carries an empty `Categories` list and nothing else.

> [!WARNING]
> **A module's own `.jrl` is never opened. Only `global.jrl` is.**
> Every quest-state change in the game funnels through one function, and the journal it opens is built from the literal string `Global`. Not the current module's resref, not a parameter, not a lookup: a constant. No branch in that function can open any other `.jrl`.
>
> So the three module journals shipped in the Taris archives are dead content, and so is any journal a mod adds to a module. **Editing `<modulename>.jrl` changes nothing in the game**, and nothing in the toolset or the file will tell you. Quest content belongs in `global.jrl`.
>
> There is consequently no merge behaviour to describe, and no separate module-file semantics: everything below is what happens to `global.jrl`.

### File Layout

One list at the root. Each element is a quest; each quest owns a list of entries.

| Label | Element |
|---|---|
| `Categories` | A quest: identity, priority, planet and plot linkage, and its entries |
| `Categories[].EntryList` | One journal entry: its number, its text, and whether it closes the quest |

#### Field table

Every read below happens inside the single state-setting function, each with an explicit default supplied at the read site, so an absent field takes that default rather than following a separate code path.

| Label | GFF type | Absent-value default | Read? | Notes |
|---|---|---|---|---|
| `Categories` | List | empty | Yes | |
| `Categories[].Tag` | CExoString | empty string | Yes | What a script names the quest by |
| `Categories[].Name` | CExoLocString | empty | Yes | |
| `Categories[].Priority` | DWORD | `0` | Yes | Shipped values are `0` through `4` |
| `Categories[].PlanetID` | INT | `0` | Yes | `-1` means no planet. See below. |
| `Categories[].PlotIndex` | INT | `0` | Yes | A `plot.2da` row key, not a sentinel. See below. |
| `Categories[].Comment` | CExoString | -- | No | Design notes left in by the toolset; never read |
| `Categories[].Picture` | WORD | `0` | Yes | Stored, with no consumer found. See below. |
| `Categories[].XP` | DWORD | -- | **No** | Inert. The award comes from `XP_Percentage`. |
| `Categories[].EntryList` | List | empty | Yes | |
| `Categories[].EntryList[].ID` | DWORD | `0` | Yes | The entry number a script selects |
| `Categories[].EntryList[].Text` | CExoLocString | empty | Yes | |
| `Categories[].EntryList[].XP_Percentage` | FLOAT | `0.0` | Yes | Drives the award. See below. |
| `Categories[].EntryList[].End` | WORD | `0` | Yes | **Tested against bit zero.** See below. |

### Core Structural Findings

> [!IMPORTANT]
> **`End` is tested against bit zero, not for non-zero**
> The value is masked with `1` and only that bit is carried into the entry's flags. Shipped data holds `0` or `1` and behaves as a boolean either way, so the distinction is invisible in the corpus and matters only to a writer choosing a value.
>
> It matters because the obvious generalisation is wrong: **`2` does not close the quest.** `2 & 1` is zero, so a file writing `2` for "true" produces an entry the engine treats as open. Write `1`.

**XP comes from `XP_Percentage` and a 2DA row, not from `XP`.** When an entry carries `XP_Percentage`, the engine takes the quest's `PlotIndex` as a row into `plot.2da`, reads that row's `XP` column, multiplies by the percentage, rounds, and stores the result as the entry's award. The entry-level `XP` field is never read anywhere in that function, which is why every shipped instance of it holding `0` is unremarkable rather than meaningful.

That also settles what `PlotIndex` is. It is **a table key, used as one every time, with no sentinel test of its own**. A `-1` there is not "no plot"; it is row `-1` of `plot.2da`, which simply fails the lookup.

**`PlanetID`'s `-1` is a real sentinel, and it is tested at the consumer rather than at the read.** The journal UI compares it against `-1` before using it, and where it is not `-1` it reads the `Name` column of `planetary.2da` at that row to prefix the quest with the planet's name. Signed comparison, so this is an equality sentinel in the [usual sense](../sentinels.md).

> [!NOTE]
> **`Picture` is read and stored, and the journal UI does not consume it**
> It comes in as a `WORD`, defaults to `0`, and lands on the entry with no sentinel comparison at the read site. The journal UI's quest list, entry rendering and hover handling were each traced, and none of the three touches it.
>
> **That scope is the claim.** It says the field is inert along the path the journal itself takes; it does not say the value reaches nothing anywhere in the client. The two shipped files carrying it both hold `65535`, which has the shape of a sentinel and is recorded here as a value, since a sentinel needs a comparison and no comparison has been found.

### Engine Audits & Decompilation

*Read from `CSWSJournal::SetState` at `0x005c5a40` in `swkotor.exe`. **Provenance: traced.***

| Pipeline Event | Engine Behaviour |
|---|---|
| **One funnel for every write** | Script actions and save restores alike reach the same function. Its callers are both `LoadJournal` overloads that replay a save's `PARTYTABLE` journal state (`CSWSCreature::LoadJournal` `0x004f17d0`, `CSWPartyTable::LoadJournal` `0x00563430`), the two `AddJournalEntry` sites, `SetInt`, and the `AddJournalQuestEntry` script command. |
| **Hardcoded resref** | The journal GFF it opens is constructed from the literal `Global`. This is what makes module-scoped files inert. |
| **Reads live with the write** | Field-level reading happens inside this same function rather than in a separate load pass, so the field table above and the state machine are one thing. |
| **Consumers** | `CSWGuiInGameJournal::OnControlEntered` (`0x00645100`) is where `PlanetID`'s sentinel test and the `planetary.2da` lookup live. |

### Implemented Linter Rules (Rakata-Lint)

None yet. A module-scoped `.jrl` is the obvious candidate, since it is both detectable and always wrong, but no rule currently reads this format.

---
