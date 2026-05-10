# vanilla-inspector

Corpus validation CLI for the K1 binary asset pipeline.

## Scope

Runs `rakata-formats` reader/writer code against the actual vanilla game corpus to verify byte-for-byte roundtrip behavior, surface format quirks that only show up at scale, and pull authoritative reference data out of a real install for engine-audit and decoder work. Currently covers MDL/MDX models and 2DA table inspection; structured to grow additional format subcommands as they're needed.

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
vanilla-inspector mdl corpus

# ASCII roundtrip across the full vanilla model corpus
vanilla-inspector mdl ascii-corpus

# Rewrite every MDL+MDX through the reader/writer pipeline into an output directory
vanilla-inspector mdl rewrite-all <OUTPUT_DIR>
```

### 2DA tables

```bash
# Print a named 2DA as a column-aligned table (header row first)
vanilla-inspector twoda dump <TABLE_NAME>

# Look up a single cell by row index and column name
vanilla-inspector twoda cell <TABLE_NAME> <ROW> <COLUMN>
```

`<TABLE_NAME>` is the bare 2DA name without the `.2da` extension (e.g. `itempropdef`, `baseitems`, `iprp_abilities`). `<COLUMN>` is the case-sensitive column header as the engine API reads it.

## Why It Lives Here

Tooling that touches the vanilla corpus stays out of the test suite proper -- per the contributing policy, real game assets never enter the repository. This binary lets developers run those checks locally against their own legally-obtained installation.
