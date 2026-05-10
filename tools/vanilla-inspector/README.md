# vanilla-inspector

Corpus validation CLI for the K1 binary asset pipeline.

## Scope

Runs `rakata-formats` reader/writer code against the actual vanilla game corpus to verify byte-for-byte roundtrip behavior, surface format quirks that only show up at scale, and pull authoritative reference data out of a real install for engine-audit and decoder work. Currently covers MDL/MDX models and 2DA table inspection; structured to grow additional format subcommands as they're needed.

## Usage

The CLI groups subcommands by format.

### MDL/MDX

```bash
# Pull a single MDL+MDX pair out of game archives
vanilla-inspector mdl extract <GAME_DIR> <RESREF> [--output <DIR>]

# Roundtrip a single model and emit a byte-level diff
vanilla-inspector mdl inspect <GAME_DIR> <RESREF> [--output <DIR>]

# Binary roundtrip across the full vanilla model corpus
vanilla-inspector mdl corpus <GAME_DIR>

# ASCII roundtrip across the full vanilla model corpus
vanilla-inspector mdl ascii-corpus <GAME_DIR>

# Rewrite every MDL+MDX through the reader/writer pipeline into an output directory
vanilla-inspector mdl rewrite-all <GAME_DIR> <OUTPUT_DIR>
```

### 2DA tables

```bash
# Print a named 2DA as tab-separated values (header row first)
vanilla-inspector twoda dump <GAME_DIR> <TABLE_NAME>

# Look up a single cell by row index and column name
vanilla-inspector twoda cell <GAME_DIR> <TABLE_NAME> <ROW> <COLUMN>
```

`<GAME_DIR>` is the K1 installation root (the directory holding `chitin.key`, `data/`, `modules/`, etc.). `<TABLE_NAME>` is the bare 2DA name without the `.2da` extension (e.g. `itempropdef`, `baseitems`, `iprp_abilities`). `<COLUMN>` is the case-sensitive column header as the engine API reads it.

## Why It Lives Here

Tooling that touches the vanilla corpus stays out of the test suite proper -- per the contributing policy, real game assets never enter the repository. This binary lets developers run those checks locally against their own legally-obtained installation.
