# Legal & Compliance

**Disclaimer:** We aren't lawyers! The following information references specific legal statutes regarding software interoperability and reverse engineering simply to clearly demonstrate our commitment to strictly lawful development.

## Project Intent

**Rakata** is an open-source research project and software library strictly designed to build **interoperability** with the data formats used by *Star Wars: Knights of the Old Republic* (KOTOR).

* **Our Goal:** We want to empower users to access, read, edit, and safely modify their own legally purchased game files on modern operating systems using open-source tools.
* **No DRM Circumvention:** This project completely avoids the game executable. We do **not** bypass, strip, or defeat any Digital Rights Management (DRM) or software encryption. We solely parse static data files (like `.rim`, `.bif`, and `.mdl` files) for the pure purpose of compatibility.
* **No Pirated Assets:** This repository does **not** contain, distribute, or host any copyrighted game assets (art, sound, proprietary code, or binaries) owned by the original rights holders. You must supply your own legally obtained copy of the game to do anything useful with this software.

## Legal Basis for Reverse Engineering

This project operates under the specific "Interoperability" exceptions provided by copyright law in major jurisdictions:

### 🇨🇦 Canada (Jurisdiction of Maintainer)
Under the **Copyright Act (R.S.C., 1985, c. C-42)**, this project relies on **Section 30.61**, which permits the reproduction of a computer program for the purpose of:
> * (a) obtaining information that is necessary to allow the computer program to be compatible with another computer program; or
> * (b) correcting errors in the computer program.

### 🇺🇸 United States
Under the **Digital Millennium Copyright Act (DMCA)**, this project operates under the **17 U.S.C. § 1201(f)** exception for **Reverse Engineering**, which states:
> * (1) ... a person who has lawfully obtained the right to use a copy of a computer program may circumvent a technological measure... for the sole purpose of identifying and analyzing those elements of the program that are necessary to achieve interoperability of an independently created computer program with other programs...

### 🇪🇺 European Union (Host Jurisdiction - Codeberg)
Under **Directive 2009/24/EC** (Legal Protection of Computer Programs), this project adheres to **Article 6 (Decompilation)**, which allows for the reproduction of code and translation of its form when:
> * (a) these acts are performed by the licensee or by another person having a right to use a copy of a program...
> * (b) the information necessary to achieve interoperability has not previously been readily available...
> * (c) these acts are confined to the parts of the original program which are necessary to achieve interoperability.

## Acknowledgements

Portions of the initial file format logic were originally derived from research by the awesome [PyKotor](https://github.com/PyKotor/PyKotor) project (licensed under LGPL-3.0-or-later) and verified against original game binaries using clean-room reverse engineering techniques (via Ghidra and ret-sync).

The MDL ASCII controller tables have a second origin worth naming specifically. The controller name strings and their numeric type codes were initially transcribed from the **mdledit** project (by bead-v, [source](https://bitbucket.org/bead-v/mdledit/src/master/)), specifically its `MDL.h` and `ReturnControllerName` routine, rather than being observed from behaviour the way the rest of our MDL handling was. That is a different kind of borrowing than the behavioural referencing described in [Contributing](contributing.md#clean-room-implementation), so it gets said plainly rather than folded into the paragraph above.

We make no claim about mdledit's licensing, because the project does not state one: its published tree carries no licence file and no licence text in any source header. We are not treating that silence as a grant, and the question cannot be settled upstream either, as the author has been out of contact for years. The values in question are facts about the KotOR MDL format rather than anything mdledit invented, but we would rather remove the dependency than reason our way to a comfortable conclusion about someone else's work. Independent re-derivation of those tables from `swkotor.exe` is therefore the only remedy available and it is the plan, flagged in the code at the point of use. This note stays until that lands.

Elsewhere in the MDL writer, mdledit and kotorblender are referenced only for output compatibility -- matching what those tools emit so our ASCII round-trips through them -- which is ordinary behavioural referencing and needs no special mention.

* This project is open-source and licensed under **GPL-3.0-or-later**.
* *Star Wars: Knights of the Old Republic* is a trademark of its respective owners. This passion project is not affiliated with, endorsed by, or connected to Bioware, LucasArts, or Disney in any way.
