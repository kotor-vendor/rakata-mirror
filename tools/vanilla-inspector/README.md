# vanilla-inspector

Corpus validation CLI for the K1 binary asset pipeline.

## Scope

Runs `rakata-formats` reader/writer code against the actual vanilla game corpus to verify byte-for-byte roundtrip behavior, exercise edge cases the synthetic test fixtures don't reach, and surface format quirks that only show up at scale. Currently focused on MDL/MDX models; structured to grow additional format subcommands as they're needed.

## Usage

The CLI groups subcommands by format. Today only MDL is wired up:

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

`<GAME_DIR>` is the K1 installation root (the directory holding `chitin.key`, `data/`, `modules/`, etc.).

## Why It Lives Here

Tooling that touches the vanilla corpus stays out of the test suite proper -- per the contributing policy, real game assets never enter the repository. This binary lets developers run those checks locally against their own legally-obtained installation.
