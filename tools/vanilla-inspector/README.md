# vanilla-inspector

Corpus validation CLI for the K1 binary asset pipeline.

## Scope

Runs `rakata-formats` reader/writer code and `rakata-generics` typed views against the actual vanilla game corpus to verify byte-for-byte roundtrip behaviour, surface format quirks that only show up at scale, and pull authoritative reference data out of a real install for engine-audit and decoder work. Covers MDL/MDX models, UTC/UTI typed-view surveys, 2DA table inspection, module catalogue inspection, and save-game tier resolution; structured to grow additional format subcommands as they're needed.

Corpus-walking subcommands (anything that visits every resource of a given type) parallelise per-resource work across cores via a streaming pipeline and emit a per-source-group heartbeat to stderr so long runs don't look hung.

## Usage

Every subcommand needs a path to the K1 installation root (the directory holding `chitin.key`, `data/`, `modules/`, etc.). Pass it as a global `--game-dir` flag, or set the `RAKATA_K1_GAME_DIR` environment variable once and omit the flag.

```bash
# Either form works:
vanilla-inspector --game-dir /path/to/kotor twoda dump itempropdef
RAKATA_K1_GAME_DIR=/path/to/kotor vanilla-inspector twoda dump itempropdef
```

### Corpus commands: `validate` and `survey`

Anything that walks the whole corpus lives under one of two verbs. `validate` asks whether the corpus round-trips; `survey` asks what vanilla actually uses. Everything else is single-resource or catalogue inspection and stays grouped by format.

The dividing line is whether a command walks the corpus at all, which is why `--threads` applies to these two and to nothing else.

```bash
# Binary roundtrip across the full vanilla model corpus
vanilla-inspector validate mdl [--quick]

# ASCII roundtrip across the same corpus
vanilla-inspector validate mdl --ascii
```

```bash
# Every list's element struct ids, against what its schema declares
vanilla-inspector validate struct-ids
```

`validate struct-ids` exists because nothing else can see this class. A struct id is read as a discriminator by several formats and by no label search, so a writer inventing one changes the file and every other check still passes: the round trip compares labels and values, and recursing through a pair of structs never looks at the structs. A disagreement is either a wrong declaration or a wrong writer, and the report says which value each side holds so you can tell them apart.

`validate mdl --quick` skips the write + re-read + structural diff steps and reports parse coverage only. Use when iterating on a reader change; drop the flag when iterating on a writer change, since the write path is exactly what it skips.

Surveys walk every resource of a format, decode the typed view, and tally which 2DA rows the corpus references. Output is joined against the relevant 2DA for labels and sorted by item-count descending, so the most load-bearing rows surface first. Used to prioritise which ids need typed decoded-view variants: an id no vanilla resource references does not need one.

```bash
# UTC.classes frequencies, joined against classes.2da
vanilla-inspector survey utc classes

# UTC.feats frequencies, joined against feat.2da
vanilla-inspector survey utc feats

# UTC.special_abilities (spell_id) frequencies, joined against spells.2da
vanilla-inspector survey utc special-abilities

# UTI.properties (property_name) frequencies, joined against itempropdef.2da
vanilla-inspector survey uti properties

# The same walk per resource instead of aggregated
vanilla-inspector survey utc classes --detail
```

`--detail` is the survey you want once an aggregate number looks wrong and you need to know which resources produced it.

`survey labels` is the odd one out: it decodes no typed view and tallies raw GFF labels instead, keyed by path rather than by leaf name. It emits JSON Lines for piping into whatever asks the question.

```bash
# Every GFF label the corpus carries, install only
vanilla-inspector survey labels > census.jsonl

# Folding in a directory of saves, which is what you usually want
vanilla-inspector survey labels --saves ~/path/to/saves > census.jsonl
```

Pass `--saves` unless you have a reason not to. An installed `.git` carries placement stubs where a saved one carries full object state, so without saves most of a `GIT`'s paths read as absent from the corpus when the truth is that the corpus was the wrong place to look. On this install the committed save fixtures add 86 files and roughly double the paths the census sees.

### MDL/MDX

```bash
# Pull a single MDL+MDX pair out of game archives
vanilla-inspector mdl extract <RESREF> [--output <DIR>]

# Roundtrip a single model and emit a byte-level diff
vanilla-inspector mdl inspect <RESREF> [--output <DIR>]
```

### 2DA tables

```bash
# Print a named 2DA as a column-aligned table (header row first)
vanilla-inspector twoda dump <TABLE_NAME>

# Look up a single cell by row index and column name
vanilla-inspector twoda cell <TABLE_NAME> <ROW> <COLUMN>
```

`<TABLE_NAME>` is the bare 2DA name without the `.2da` extension (e.g. `itempropdef`, `baseitems`, `iprp_abilities`). `<COLUMN>` is the case-sensitive column header as the engine API reads it.

### Modules

Catalogue inspection of the install's `modules/` directory. Dogfoods the `GameVfs` catalogue API (`list_modules`, `module_files`, `open_module`, `has_module`) without mounting any module as active.

```bash
# Enumerate every module root discoverable under <game_root>/modules/
vanilla-inspector modules list

# Print the archive files (in engine precedence order) and per-source
# resource composition for one module
vanilla-inspector modules show <NAME>
```

### Save games

Mounts a save over the install and reports which tier each resource actually resolves from. Dogfoods the `GameVfs` save tier (`mount_save`, the tier-0 resolution walk, `enumeration_exclusions`), which only does anything observable when a real save and a real install are both present.

```bash
# Mount a save, load the first module it holds state for, and show
# what shadows the install and what falls through
vanilla-inspector save inspect --save "/path/to/Saves/000000 - QUICKSAVE/SAVEGAME.sav"

# Pick which module to load instead of taking the save's first
vanilla-inspector save inspect --save <SAVEGAME.sav> --module tar_m02aa
```

`--save` points at the `SAVEGAME.sav` itself, not the folder holding it. The output has four parts: the loaded module's saved `ARE`/`GIT`/`IFO` (which shadow the install's static copies), one resource the save does not store (which falls through to the module), the flat session resources (`REPUTE`, `AVAILNPCn`, `INVENTORY`, plus anything else the engine swept in), and what enumeration leaves out.

That last part is not a defect. A save holds state for every module the player visited, but only the loaded module's copies are in play, so enumeration reports only those. The rest are named so you can tell "the save has nothing for that module" from "enumeration did not look".

## Why It Lives Here

Tooling that touches the vanilla corpus stays out of the test suite proper -- per the contributing policy, real game assets never enter the repository. This binary lets developers run those checks locally against their own legally-obtained installation.
