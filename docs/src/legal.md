# Legal & Compliance

**Disclaimer:** The maintainers of this project are not lawyers. The following information references specific legal statutes regarding interoperability and reverse engineering to demonstrate this project's commitment to lawful development.

## 1. Project Intent
**rakata-rs** is an open-source research project and software library designed to facilitate **interoperability** with the data formats used by the game *Star Wars: Knights of the Old Republic* (KOTOR).

* **Goal:** To allow users to access, read, and modify their own legally purchased game files on modern operating systems (Linux/Windows) using open-source tools.
* **No Pyramiding:** This project does **not** bypass, strip, or defeat any Digital Rights Management (DRM) or encryption intended to control access to the game's executable. It solely parses static data files (e.g., `.rim`, `.bif`, `.mdl`) for the purpose of compatibility.
* **No Assets:** This repository does **not** contain, distribute, or host any copyrighted assets (art, sound, proprietary code, or binaries) owned by the original rights holders. Users must provide their own legally obtained copy of the game to use this software.

## 2. Legal Basis for Reverse Engineering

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

## 3. Acknowledgements
Portions of the file format logic were originally derived from research by the [PyKotor](https://github.com/PyKotor/PyKotor) project (licensed under LGPLv3) and verified against original game binaries using clean-room reverse engineering techniques (Ghidra/ret-sync).

* This project is licensed under **GPLv3**.
* *Star Wars: Knights of the Old Republic* is a trademark of its respective owners. This project is not affiliated with, endorsed by, or connected to Bioware, LucasArts, or Disney.
