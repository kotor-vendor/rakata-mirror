# Rakata Documentation

This directory contains the source files for the Rakata documentation, built using [mdBook](https://rust-lang.github.io/mdBook/). 

This documentation serves as both a developer reference for the internal Rakata software API as well as an exhaustive, offline-capable evidence log charting the Odyssey engine's file formats and execution behaviors.

## Building and Viewing Locally

To view the documentation locally, you will need to install `mdbook`:

```bash
cargo install mdbook
```

Once installed, you can start a local development server from this directory:

```bash
mdbook serve --open
```

Or you can build the static HTML files directly into the `book/` directory:

```bash
mdbook build
```

## Directory Structure

All markdown content is located in the `src/` directory. The structure is broken down by intent:

*   **[Rakata Library Overview](src/index.md)**: High-level architectural goals, roadway, contributing guidelines, and software structure.
*   **[Format Specifications](src/formats/index.md)**: Strict byte-level layouts and structural requirements for working with KOTOR binaries (GFF, MDL, MDX, 2DA, textures, etc).
*   **[Engine Internals](src/internals/index.md)**: Long-form research notes, execution pipeline tracking (via Ghidra), and case-studies on structural engine/tooling bugs. Serves as the foundational rationale for the `rakata-lint` framework.

> Note: The overarching table of contents is managed strictly within `src/SUMMARY.md`. Do not break links mapped within this file without updating the summary accordingly.
