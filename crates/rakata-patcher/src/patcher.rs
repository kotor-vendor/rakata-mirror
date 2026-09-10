//! Telling a mod an installer runs from one that is copied into place.
//!
//! # Two kinds of mod, and only one of them is loose files
//!
//! A patcher mod ships an executable and a folder of instructions. What it does
//! is read the installation, merge rows into `.2da` files that are already
//! there, append entries to the talk table, and write into module archives.
//! None of that is copying a file to a path, and doing the copying part alone
//! produces a broken install rather than a partial one.
//!
//! # What actually marks one
//!
//! Across the mods measured, every patcher carries a `tslpatchdata` folder and
//! no loose mod does. The executable beside it is named whatever the author
//! felt like: `install.exe` outnumbers `tslpatcher.exe`, and there are
//! one-offs carrying the mod's own name. So the folder and its instruction
//! files are what this keys on, with the two executables that do have fixed
//! names as a second way in.
//!
//! # A bare executable is not enough on its own
//!
//! Nothing in the corpus ships one without the instruction folder beside it,
//! and a mod bundling a modder's tool would be refused for carrying it.

use std::fmt;
use std::path::{Path, PathBuf};

/// The folder a patcher reads its instructions from.
const INSTRUCTION_FOLDER: &str = "tslpatchdata";

/// The files that folder is recognised by, when it has been renamed.
const INSTRUCTION_FILES: [&str; 2] = ["changes.ini", "namespaces.ini"];

/// The patcher executables whose names are fixed.
///
/// `holopatcher` has no extension on Linux and macOS, which is the form most
/// of the measured bundles ship.
const PATCHER_NAMES: [&str; 3] = ["tslpatcher.exe", "holopatcher", "holopatcher.exe"];

/// What in a payload shows an installer puts it in place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Patcher {
    /// The instructions an installer reads.
    Instructions(PathBuf),
    /// The installer itself.
    Executable(PathBuf),
    /// A module archive, which only a patcher merges into.
    Module(PathBuf),
}

impl Patcher {
    /// The file or folder this was recognised by.
    pub fn found(&self) -> &Path {
        match self {
            Self::Instructions(path) | Self::Executable(path) | Self::Module(path) => path,
        }
    }
}

impl fmt::Display for Patcher {
    /// Names the evidence and says what to do instead.
    ///
    /// Never points at where the payload was unpacked to. That folder is this
    /// tool's and goes away, and running an installer out of it would write an
    /// uninstaller into somewhere that no longer exists.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self
            .found()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("this");
        let what = match self {
            Self::Instructions(_) => {
                format!("`{name}` is here, so an installer puts this mod in place")
            }
            Self::Executable(_) => format!("`{name}` is an installer this mod runs"),
            Self::Module(_) => {
                format!("`{name}` is a module archive, which only an installer merges into")
            }
        };
        write!(
            f,
            "{what}. This copies loose files and cannot do that. Extract the \
             download yourself and run its installer from the extracted folder."
        )
    }
}

/// What shows a payload is installed by a patcher, if anything does.
///
/// Reads no file: every test here is on the path. Answers the first thing found
/// in the order the evidence is worth quoting, so a mod carrying all three is
/// described by its instruction folder rather than by whichever file the walk
/// happened to reach first.
pub fn patcher_in(files: &[PathBuf]) -> Option<Patcher> {
    let named = |path: &Path, against: &[&str]| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| against.iter().any(|one| name.eq_ignore_ascii_case(one)))
    };

    if let Some(path) = files.iter().find(|path| in_instruction_folder(path)) {
        // The folder rather than the file inside it, which is what somebody
        // recognises and what the guides name.
        return Some(Patcher::Instructions(instruction_folder(path)));
    }
    if let Some(path) = files.iter().find(|path| named(path, &INSTRUCTION_FILES)) {
        return Some(Patcher::Instructions(path.clone()));
    }
    if let Some(path) = files.iter().find(|path| named(path, &PATCHER_NAMES)) {
        return Some(Patcher::Executable(path.clone()));
    }
    files
        .iter()
        .find(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    extension.eq_ignore_ascii_case("mod") || extension.eq_ignore_ascii_case("rim")
                })
        })
        .cloned()
        .map(Patcher::Module)
}

/// Whether a path passes through the instruction folder.
fn in_instruction_folder(path: &Path) -> bool {
    path.components().any(|part| {
        part.as_os_str()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(INSTRUCTION_FOLDER))
    })
}

/// The instruction folder itself, from a path inside it.
fn instruction_folder(path: &Path) -> PathBuf {
    let mut folder = PathBuf::new();
    for part in path.components() {
        folder.push(part);
        if part
            .as_os_str()
            .to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(INSTRUCTION_FOLDER))
        {
            break;
        }
    }
    folder
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Paths as a payload walk would hand them over.
    fn payload(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    /// The instruction folder is what marks most of them.
    ///
    /// Every patcher in the corpus measured carries one, and no loose mod does.
    #[test]
    fn the_instruction_folder_is_recognised() {
        let files = payload(&[
            "/mods/thing/readme.txt",
            "/mods/thing/tslpatchdata/changes.ini",
            "/mods/thing/tslpatchdata/appearance.2da",
        ]);

        let found = patcher_in(&files).expect("a patcher mod was not spotted");

        assert_eq!(
            found,
            Patcher::Instructions(PathBuf::from("/mods/thing/tslpatchdata"))
        );
    }

    /// An installer is named whatever its author felt like.
    ///
    /// `install.exe` outnumbers `tslpatcher.exe` in the corpus, and there are
    /// one-offs carrying the mod's own name. Keying on the executable would
    /// miss most of them, so the folder beside it is what answers.
    #[test]
    fn an_installer_under_any_name_is_caught_by_the_folder_beside_it() {
        for installer in [
            "install.exe",
            "tslpatcher.exe",
            "jedi_tailor_k1.exe",
            "holopatcher",
        ] {
            let files = payload(&[
                &format!("/mods/thing/{installer}"),
                "/mods/thing/tslpatchdata/changes.ini",
            ]);
            assert!(
                matches!(patcher_in(&files), Some(Patcher::Instructions(_))),
                "{installer} was not refused"
            );
        }
    }

    /// The two installers with fixed names are caught without the folder.
    #[test]
    fn a_named_installer_is_caught_on_its_own() {
        for installer in ["TSLPatcher.exe", "holopatcher", "HoloPatcher.exe"] {
            let files = payload(&[
                "/mods/thing/readme.txt",
                &format!("/mods/thing/{installer}"),
            ]);
            let found = patcher_in(&files)
                .unwrap_or_else(|| panic!("{installer} on its own was not refused"));
            assert!(matches!(found, Patcher::Executable(_)), "{found:?}");
        }
    }

    /// A renamed instruction folder is still recognised by what is in it.
    #[test]
    fn the_instruction_files_are_recognised_outside_the_folder() {
        for one in ["changes.ini", "namespaces.ini"] {
            let files = payload(&[&format!("/mods/thing/data/{one}")]);
            assert!(
                matches!(patcher_in(&files), Some(Patcher::Instructions(_))),
                "{one} was not refused"
            );
        }
    }

    /// A module archive is refused, since only a patcher merges into one.
    #[test]
    fn a_module_archive_is_refused() {
        for one in ["danm13.mod", "tar_m02aa.rim", "DANM13.MOD"] {
            let files = payload(&["/mods/thing/readme.txt", &format!("/mods/thing/{one}")]);
            assert!(
                matches!(patcher_in(&files), Some(Patcher::Module(_))),
                "{one} was not refused"
            );
        }
    }

    /// An ordinary loose payload is not refused.
    ///
    /// Including one shipping a modder's tool. Nothing in the corpus ships an
    /// executable without the instruction folder, and refusing on the
    /// executable alone would decline a mod for carrying a compiler.
    #[test]
    fn a_loose_payload_is_not_refused() {
        let files = payload(&[
            "/mods/thing/appearance.2da",
            "/mods/thing/override/n_bastila.tpc",
            "/mods/thing/readme.txt",
            "/mods/thing/screenshot.png",
            "/mods/thing/tools/nwnnsscomp.exe",
        ]);
        assert_eq!(patcher_in(&files), None);
    }

    /// Every reason says what was found and what to do about it.
    #[test]
    fn each_refusal_names_its_evidence() {
        let said = [
            Patcher::Instructions(PathBuf::from("/mods/thing/tslpatchdata")),
            Patcher::Executable(PathBuf::from("/mods/thing/holopatcher")),
            Patcher::Module(PathBuf::from("/mods/thing/danm13.mod")),
        ];
        for one in &said {
            let text = one.to_string();
            let name = one
                .found()
                .file_name()
                .and_then(|name| name.to_str())
                .expect("a name");
            assert!(text.contains(name), "{text}");
            assert!(
                text.contains("Extract the download yourself"),
                "no way forward: {text}"
            );
        }
        // The three read differently, so somebody meeting one learns which.
        let texts: Vec<String> = said.iter().map(ToString::to_string).collect();
        for (at, one) in texts.iter().enumerate() {
            assert!(!texts[at + 1..].contains(one), "two refusals read alike");
        }
    }
}
