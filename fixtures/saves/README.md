# Save Game Fixtures

Unlike the rest of `fixtures/`, these are **real save games** produced by the
retail K1 engine. No writer of ours can generate them yet, and the whole point
of the corpus is to test against what the engine actually emits, so they are
committed verbatim: folder names, filename casing, and bytes untouched.

## Provenance

Two separate installs, both belonging to the same person and contributed
deliberately as test data.

| Fixture | Source install |
|---|---|
| `000007 - Game6` | GOG install, manual save from a full playthrough |
| `000008 - Game7` | GOG install, manual save from a full playthrough |
| `000000 - QUICKSAVE` | Steam install |
| `000001 - AUTOSAVE` | Steam install |

**Neither install is pristine vanilla.** Both have mods applied (the Steam one
carries a populated `Override`). That is fine for what this corpus is for:
byte fidelity, container structure, and field presence are all engine-written
regardless of what mods put into the game. Do not use these saves to make
claims about vanilla *content* (a creature's stats here are not evidence of
what vanilla ships).

## Why these four

Coverage was counted, not estimated, by indexing the real archives:

| Fixture | Size | Entries | Modules (type 2057) | `AVAILNPC` | Nested entries |
|---|---|---|---|---|---|
| `000007 - Game6` | 412K | 5 | 1 | 2 | 3 |
| `000008 - Game7` | 1.9M | 7 | 3 | 2 | 9 |
| `000000 - QUICKSAVE` | 3.8M | 8 | 4 | 2 | 12 |
| `000001 - AUTOSAVE` | 6.1M | 26 | 14 | 9 | 42 |

Game6 is the floor case (one visited module). The autosave is the ceiling: it
is late-game, so it carries the widest module set and the fullest companion
pool of anything available.

A larger 8.8M manual save was considered and dropped. It is the biggest file
in the source corpus but the autosave beats it on every axis that matters
while being 2.7 MB smaller. Worth remembering if this corpus is ever re-picked:
**file size is a poor proxy for coverage, so count rather than infer.**

## What the layout encodes

- **Slot numbers are reserved.** Every save folder is `%06d - %s`. Slot
  `000000` is the quicksave and `000001` is the autosave, so manual saves
  start at `000002`. There is no literal `QUICKSAVE` directory; the name after
  the dash is just the display name the engine happened to write.
- **The mixed filename casing is engine output, not an artifact.** It is
  `SAVEGAME.sav`, `savenfo.res`, `PARTYTABLE.res`, `GLOBALVARS.res`,
  `Screen.tga`. Both installs agree, across saves written months apart, so
  our writer reproduces exactly this casing and our readers match
  case-insensitively.
- **Autosaves are shaped differently.** `000001 - AUTOSAVE` has a `pifo.ifo`
  and no `Screen.tga`; the other three are the reverse. Its `savenfo.res`
  carries the autosave-only fields. A quicksave's `savenfo.res` is otherwise
  field-identical to a manual save's, which is why save kind cannot be read
  off file contents alone.

## Maintenance

These are not generated. `cargo test --test gen_fixtures -- --ignored`
regenerates everything else in `fixtures/`; it does not touch this directory
and must not start to. If a fixture here is ever replaced, the coverage counts
above are replaced with it.
