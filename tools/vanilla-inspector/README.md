# vanilla-inspector

Corpus validation CLI for the K1 binary asset pipeline.

## Scope

Runs `rakata-formats` reader/writer code and `rakata-generics` typed views against the actual vanilla game corpus to verify byte-for-byte roundtrip behaviour, surface format quirks that only show up at scale, and pull authoritative reference data out of a real install for engine-audit and decoder work. Covers MDL/MDX models, UTC/UTI typed-view surveys, 2DA table inspection, and module catalogue inspection; structured to grow additional format subcommands as they're needed.

Corpus-walking subcommands (anything that visits every resource of a given type) parallelise per-resource work across cores via a streaming pipeline and emit a per-source-group heartbeat to stderr so long runs don't look hung.

## Usage

Every subcommand needs a path to the K1 installation root (the directory holding `chitin.key`, `data/`, `modules/`, etc.). Pass it as a global `--game-dir` flag, or set the `RAKATA_K1_GAME_DIR` environment variable once and omit the flag.

```bash
# Either form works:
vanilla-inspector --game-dir /path/to/kotor twoda dump itempropdef
RAKATA_K1_GAME_DIR=/path/to/kotor vanilla-inspector twoda dump itempropdef
```

### MDL/MDX

```bash
# Pull a single MDL+MDX pair out of game archives
vanilla-inspector mdl extract <RESREF> [--output <DIR>]

# Roundtrip a single model and emit a byte-level diff
vanilla-inspector mdl inspect <RESREF> [--output <DIR>]

# Binary roundtrip across the full vanilla model corpus
vanilla-inspector mdl corpus [--quick]

# ASCII roundtrip across the full vanilla model corpus
vanilla-inspector mdl ascii-corpus
```

`mdl corpus --quick` skips the write + re-read + structural diff steps and reports parse coverage only. Use when iterating on a reader change; drop the flag when iterating on a writer change.

### UTC/UTI surveys

Corpus-wide field-frequency surveys. Each command walks every UTC (or UTI) resource, decodes the typed view, and tallies which 2DA rows the corpus references. Output is cross-referenced against the relevant 2DA for labels and sorted by item-count descending so the most load-bearing rows surface first. Used to prioritise which ids need typed decoded-view variants.

```bash
# UTC.classes frequencies, joined against classes.2da
vanilla-inspector utc class-stats

# UTC.feats frequencies, joined against feat.2da
vanilla-inspector utc feat-stats

# UTC.special_abilities (spell_id) frequencies, joined against spells.2da
vanilla-inspector utc special-ability-stats

# UTI.properties (property_name) frequencies, joined against itempropdef.2da
vanilla-inspector uti property-stats

# Inverse of the *-stats surveys: per-resource breakdown of one UTC list field
vanilla-inspector utc detail <classes|feats|special-abilities>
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

## Why It Lives Here

Tooling that touches the vanilla corpus stays out of the test suite proper -- per the contributing policy, real game assets never enter the repository. This binary lets developers run those checks locally against their own legally-obtained installation.
