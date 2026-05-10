# Rakata Documentation

The mdBook source for the Rakata project documentation. Serves as both a developer reference for the workspace API and an offline-readable evidence log of the Odyssey engine's file formats and runtime behavior.

## Building and Viewing Locally

You will need `mdbook`:

```bash
cargo install mdbook
```

From this directory, run a local development server:

```bash
mdbook serve --open
```

Or build static HTML into `book/`:

```bash
mdbook build
```

## Directory Structure

All markdown content lives in `src/`. The structure breaks down by intent:

- **[Rakata Library Overview](src/index.md)**: High-level architectural goals, roadmap, contributing guidelines, and software structure.
- **[Format Specifications](src/formats/index.md)**: Byte-level layouts and structural requirements for K1 binaries (GFF, MDL, MDX, 2DA, textures, etc.).
- **[Engine Internals](src/internals/index.md)**: Long-form research notes, Ghidra-driven execution traces, and case studies of structural engine / tooling bugs. The foundational rationale behind `rakata-lint`'s rules.

> Note: the table of contents lives in `src/SUMMARY.md`. Keep it in sync when adding or moving pages.
