# Rakata

Rakata is a high-performance, memory-safe toolkit for parsing, manipulating, and validating the proprietary file formats of the Odyssey engine (specifically tailored for *Star Wars: Knights of the Old Republic* and *The Sith Lords*). 

This Wiki serves as the definitive reference manual for **KOTOR Formats and Engine Behaviors**, designed to decouple format knowledge from the underlying rust source code.

## Documentation Domains

Rakata's documentation operates on two tiers: the **Software API** and the **Format Specifications**.

### 1. The Rustdoc (Code API)
If you are developing *against* the `rakata-core` or `rakata-lint` crates and need to know the semantic layout of types, functions, and the AST:
> 🔗 **[View Rakata Rustdocs (Coming Soon)](/)**

### 2. Format Specifications (This Wiki)
If you need to understand the binary structure, the historical context of a format, or how the original `swkotor.exe` engine interprets bytes under the hood, you are in the right place!

Navigate through the sidebar to explore:
* **[Archive Formats](formats/archive_formats.md)** – Detailed overviews of ERF, RIM, and KEY/BIF encapsulation.
* **[GFF Structure](formats/gff.md)** – The bedrock of KOTOR's data, including **[13 distinct Engine Audits](formats/engine_audits/intro.md)** derived directly from Ghidra tracing of the game executable.
* **[3D Models & Mesh](formats/mdl_mdx.md)** – MDL/MDX structures and binary walkmesh topologies.
* **[Textures & Audio](formats/texture_formats.md)** – Graphic compression and audio packaging standards.

---
*Ready to dive in? Head over to the [Goals & Roadmap](roadmap.md) to see where the project is heading, or look into the [Architecture](architecture.md) logic that powers the Rakata suite.*
