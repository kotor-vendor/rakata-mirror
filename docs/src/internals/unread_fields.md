# Fields Vanilla Writes That the Engine Never Reads

Vanilla resources are full of fields the shipped game does not look at. Not fields with unremarkable defaults, and not fields whose loader we simply have not traced yet: fields that carry real, deliberate-looking values in the retail data and reach no engine code path at all.

This page is one chapter rather than a paragraph on each format page, because the finding is the same finding every time and the interesting part is the pattern across formats. A tool author who wants to know whether it is safe to drop `Comment` on write is asking one question, not fourteen.

## Why this is worth writing down at all

The obvious reading of an unread field is "harmless leftover", and for a round-trip that is true. It stops being true the moment something reasons about the file's meaning:

- **Editors.** A field nobody reads still round-trips, so an editor that silently drops it produces diffs against vanilla for no behavioural reason and makes real changes harder to spot.
- **Linters.** A rule that tells an author to set a field the engine ignores is worse than no rule. The distinction between "the engine reads this and you got it wrong" and "the engine has never once looked at this" is the whole value of the diagnostic.
- **Modders.** Setting a dead field and expecting an effect is a trap that fails silently, which is the worst way for it to fail.

## The standard of evidence

There are two very different claims available here, and they are worth keeping apart.

The weak claim is "the loader we traced does not read it". That is always provisional. Tracing covers the paths somebody walked, and a field could be read somewhere nobody looked.

The strong claim is not "we did not find a reader", it is **"no reader can exist"**. There are two ways to earn it, and they fail in opposite situations, so it is worth knowing both.

### By name: the label appears nowhere in the executable

The engine's GFF readers take the field name as a literal string argument, so a label that appears nowhere in the binary cannot be handed to a reader on any code path. This is the route most of this page takes.

A string search that finds nothing is only as good as its ability to find something, so the searches behind this page are checked against labels that *are* read. Absence of `NumWords` means something because the same search does turn up `VO_ResRef` beside it.

**Where it fails**: when the name exists for some other reason. A field the engine writes, or syncs, or reads under a different concept, puts its own label in the binary and the search comes back inconclusive.

### By reach: nothing can get to the value

Trace outward from the value instead of inward from the name. Enumerate every function that can hand out a pointer to the structure holding it, then enumerate their callers. If that set closes and no member reads the field, no reader can exist, whatever the name search says.

The journal's `Picture` is the worked example, and it is exactly the case the name test cannot settle. The engine reads the field, keeps it, and syncs it from the server side to the client through a handler of its own, so the label is unmissable in the binary. But only two functions in the whole executable can return a journal entry pointer, and between them they have a single caller, which reads four other fields and not this one. See [JRL](../formats/gff/jrl.md#picture-is-kept-up-to-date-and-never-read-back).

**Where it fails**: when the accessors are numerous, or reached through a virtual call or a function-pointer table, so the set never closes. The name test does not care how a reader would have been reached, which is why the two complement each other rather than ranking.

A field is worth the strong claim under either route. Say which one you used, because the next reader's field may only be reachable by the other.

## DLG: `NumWords`, `VO_ID`, `IsChild`, `Comment`, `LinkComment`

A scan of every `.dlg` in `chitin.key` and the module RIM archives turns up five fields present and carrying real values that no loader function ever reads. This isn't inferred from tracing every call site -- it's confirmed directly: `CResGFF::ReadField*` always takes the field's name as a literal string argument, and none of these five label strings, `NumWords`, `VO_ID`, `IsChild`, `Comment`, `LinkComment`, exist anywhere in the compiled binary at all (verified against a working string search that does find neighboring labels like `VO_ResRef` and `DisplayInactive`). A field whose name string doesn't exist in the binary cannot be read by any code path, so this is a stronger result than "untraced" -- these fields are structurally inert at runtime, full stop.

Because none of the five is ever handed to a reader, the usual "what happens when the field is absent" question doesn't apply to them the way it does to fields the engine actually reads: there's no default-substitution logic and no carried-over-value behavior to describe, because there's no reader code path to hit in the first place. Presence or absence in the file makes no difference to engine state.

Measured over every `.dlg` in `chitin.key` and the module RIM archives, which is where all of them live -- the static ERFs and the save corpus contain none. Prevalence is given per distinct resref, since a handful of dialogues ship in more than one archive.

| Field | Struct | Carried by |
|---|---|---|
| `NumWords` | Entries and replies | **Every dialogue**, without exception |
| `Comment` | Nodes | **Every dialogue**, without exception |
| `VO_ID` | Nodes | Every dialogue |
| `IsChild` | Links | About nine in ten |
| `LinkComment` | Links | About half |

`NumWords` and `Comment` are on every single file rather than "most", which is worth stating plainly: a reader will meet them universally, and a writer that drops them produces something no shipped dialogue resembles.

What each field appears to be, going by name and by the patterns already documented for other formats in this codebase:

- **`NumWords`**: reads like toolset-computed word-count metadata (translation/VO-scheduling bookkeeping), never read back by the engine. No word-counting logic over `Text` exists anywhere in the binary either, so it isn't silently recomputed and re-verified on load -- it's pure dead round-trip data.
- **`VO_ID`**: reads like an authoring-side lookup key into an external voice-over production database, distinct from the engine's own `VO_ResRef` playback resref. Never consumed by the runtime.
- **`Comment`**: the same dead-authoring-metadata pattern already documented for UTC and UTD's `Comment` fields, just more absolute here -- those formats at least read the field into an unused struct member; DLG's loader doesn't reference the string at all.
- **`IsChild`** and **`LinkComment`**: the two are **set-equal**, and that is the strongest correlation in this document. `LinkComment` is present in exactly the dialogues where `IsChild` is **non-zero** -- checked in both directions, with no dialogue carrying one without the other, in every population and whether counted per file or per distinct resref. The non-zero part is load-bearing rather than incidental phrasing: `IsChild` is *present* far more often than it is non-zero, and the several hundred dialogues carrying an `IsChild` of `0` carry no `LinkComment` either. A correlation stated against presence would be false. It suggests the two are one editor-side subsystem rather than independent fields. This can't be confirmed or refuted from the compiled engine, though, because the runtime loader never parses either field on any struct -- not the node, not the link-entry struct, nowhere. Whatever relationship they have is entirely a property of the original toolset's `.dlg` authoring format, invisible to and unenforced by the shipped game.

None of the five is modelled by [`rakata_generics::Dlg`](/rakata/api/rakata_generics/dlg/), which is the projection rule working as intended: a typed view carries what the engine reads at that path, so a field with no reader has nothing to project. The consequence for tooling is that a Rakata round trip drops all five.

**So: is it safe to drop them?** For the engine, yes, without qualification. These are not fixed-position bytes and nothing reads them, so a file without them loads identically to one with them. That is the question this page opened by naming, and it has an answer.

For anything else, no. Dropping them produces a diff against vanilla on every dialogue in the game, which makes real changes harder to spot in a review and harder to find in a bug report. `NumWords` and `Comment` are on every shipped dialogue without exception, so a file lacking them resembles nothing BioWare emitted. And an authoring tool that reads them -- which is what they exist for -- loses whatever its user put there.

The recommendation is therefore to **preserve them on round trip and not to invent them on creation**. Rakata does the second and not the first, which is a limitation of the typed view rather than a judgement that the fields do not matter.

The `IsChild` and `LinkComment` pairing is the one genuinely open question here, and it is not one the executable can answer. Neither field is reachable from it, so the relationship lives in the authoring toolchain rather than the runtime, and settling it would mean finding the toolset rather than reading more of the game.

## Related

- [DLG Format](../formats/gff/dlg.md) for the rest of the dialogue format, including the fields the engine very much does read.
- [Testing](../testing.md) for why "no vanilla file exercises this" is a statement about the corpus and not about the engine.
