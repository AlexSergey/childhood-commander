//! The executor's port on the volumes: what a volume is, and what its file system accepts as a name or a size.

use std::path::Path;

use crate::size::{ByteSize, Timestamp};
use crate::text::{Text, TextArg};
use crate::texts::{self, core_text};

/// What the executor needs to know about the volume holding a path; implemented by `LocalVolumes` and the fakes.
pub trait Volumes: Send + Sync {
    /// The facts of the volume holding the folder `path`.
    fn facts(&self, path: &Path) -> Result<VolumeFacts, VolumeError>;
    /// The device of the folder `path` and `VolumeFacts::sidecars` of its volume, both from one look at the folder, by
    /// the same rule, nothing else asked of it: never its free space, which may wait for the disk. Of the facts where
    /// nothing cheaper is there.
    fn sidecars(&self, path: &Path) -> Result<(u64, bool), VolumeError> {
        self.facts(path).map(|facts| (facts.device, facts.sidecars))
    }
    /// The device of the folder `path` and `VolumeFacts::read_only` of its volume, both from one look at the folder,
    /// nothing else asked of it: never its free space nor its limits. Of the facts where nothing cheaper is there.
    fn read_only(&self, path: &Path) -> Result<(u64, bool), VolumeError> {
        self.facts(path).map(|facts| (facts.device, facts.read_only))
    }
    /// The device of the folder `path` now, never through a link, nothing else asked of its volume.
    fn device(&self, path: &Path) -> Result<u64, VolumeError>;
    /// The epoch of the listed volume mounted on `device` now, from the disks' table in memory: another one at each
    /// mount, where the device number may come again with the next disk. Never asks the system. `None` where no table
    /// is kept, or it lists no volume on that device (the startup disk's data, a hidden mount).
    fn epoch(&self, device: u64) -> Option<u64> {
        let _ = device;
        None
    }
    /// Whether another volume is mounted at `folder`, which is on `device` and lies in a folder on `above`. Folders
    /// that the system joins are no other volume. What cannot be told is one.
    fn is_mounted_at(&self, folder: &Path, device: u64, above: u64) -> bool;
}

/// What a volume is and what it takes.
#[derive(Clone, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one fact the system reports of the volume, apart from the others"
)]
pub struct VolumeFacts {
    /// The device: two paths with one device make a move a rename.
    pub device: u64,
    /// The file system's name (`apfs`, `msdos`, `exfat`, ...).
    pub file_system: String,
    /// Whether the volume refuses writes.
    pub read_only: bool,
    /// Whether the file system clones a file without copying its data.
    pub clones: bool,
    /// Whether the volume has a Trash.
    pub trash: bool,
    /// The space an ordinary user may still take; `None` when unknown.
    pub free: Option<ByteSize>,
    /// The names and sizes the volume accepts.
    pub limits: DestinationLimits,
    /// What it keeps of a file beside its bytes.
    pub keeps: VolumeKeeps,
    /// The marks of `x` lie in a file `._x` beside it.
    pub sidecars: bool,
}

/// What a volume keeps of a file beside its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeKeeps {
    /// Permissions, the owner, the ACL and the flags (a lock): FAT and exFAT keep none of them.
    pub permissions: bool,
    /// The seconds a date is rounded down to.
    pub date_step: u8,
}

impl VolumeKeeps {
    /// All of it, to the second.
    pub const ALL: VolumeKeeps = VolumeKeeps { permissions: true, date_step: 1 };

    /// Whether `copy` is the date `source` as this volume keeps it: no later, and earlier by less than the step. A
    /// date that is not known is kept only by another that is not known.
    pub(crate) fn keeps_date(self, source: Option<Timestamp>, copy: Option<Timestamp>) -> bool {
        match (source, copy) {
            (Some(source), Some(copy)) => {
                source.secs().checked_sub(copy.secs()).is_some_and(|earlier| earlier < u64::from(self.date_step))
            }
            (source, copy) => source == copy,
        }
    }
}

/// Why a volume could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VolumeError {
    /// The system did not answer for the path.
    #[error("the volume could not be read")]
    Unreadable,
}

/// The units a file system counts a name's length in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameUnits {
    /// UTF-8 bytes.
    Utf8Bytes,
    /// UTF-16 code units.
    Utf16Units,
}

/// Whether names differing only in case are different names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseRule {
    /// They are different.
    Sensitive,
    /// They are one name.
    Insensitive,
}

/// The characters a file system refuses in a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharacterRule {
    /// `/` and NUL.
    Unix,
    /// A Windows-named file system: also `\ : * ? " < > |`, control characters, a trailing dot or space.
    Windows,
}

/// What a destination file system accepts, a pure check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DestinationLimits {
    /// The longest name, in `name_units`.
    pub name_max: u32,
    /// The units the length is counted in.
    pub name_units: NameUnits,
    /// Whether case matters.
    pub case: CaseRule,
    /// The refused characters.
    pub characters: CharacterRule,
    /// The largest file; `None` when the volume sets no limit.
    pub max_file_size: Option<ByteSize>,
}

/// Why a name or a size is refused by the destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LimitProblem {
    /// The name holds a character the file system refuses.
    InvalidCharacter {
        /// The first such character.
        character: char,
    },
    /// The name is longer than the file system takes.
    NameTooLong {
        /// The longest name, in the file system's units.
        max: u32,
    },
    /// The name is the same as another one's on a case-insensitive volume.
    CaseClash {
        /// The other name.
        with: String,
    },
    /// The file is larger than the file system takes.
    TooLarge {
        /// The largest file.
        max: ByteSize,
    },
}

const NAME_MAX_DEFAULT: u32 = 255;
const WINDOWS_REFUSED: &[char] = &['\\', ':', '*', '?', '"', '<', '>', '|'];

impl DestinationLimits {
    /// The limits of a volume from what the system reports: a missing value takes the safe default (255 bytes, case
    /// insensitive, no size limit). A reported size of fewer than 64 bits is a limit of `2^bits - 1`.
    pub fn of(
        file_system: &str,
        name_max: Option<u32>,
        case_sensitive: Option<bool>,
        file_size_bits: Option<u32>,
    ) -> DestinationLimits {
        let lowered = file_system.to_lowercase();
        let windows = matches!(lowered.as_str(), "msdos" | "exfat") || lowered.contains("ntfs");
        DestinationLimits {
            name_max: name_max.unwrap_or(NAME_MAX_DEFAULT),
            name_units: if windows { NameUnits::Utf16Units } else { NameUnits::Utf8Bytes },
            case: if case_sensitive == Some(true) { CaseRule::Sensitive } else { CaseRule::Insensitive },
            characters: if windows { CharacterRule::Windows } else { CharacterRule::Unix },
            max_file_size: file_size_bits.filter(|bits| *bits < 64).map(|bits| ByteSize::new((1u64 << bits) - 1)),
        }
    }

    /// Whether the file system takes `name`: its characters first, then its length.
    pub fn check_name(&self, name: &str) -> Result<(), LimitProblem> {
        if let Some(character) = name.chars().find(|character| self.refuses(*character)) {
            return Err(LimitProblem::InvalidCharacter { character });
        }
        if self.characters == CharacterRule::Windows
            && let Some(character) = name.chars().last().filter(|last| matches!(last, '.' | ' '))
        {
            return Err(LimitProblem::InvalidCharacter { character });
        }
        let length = match self.name_units {
            NameUnits::Utf8Bytes => name.len(),
            NameUnits::Utf16Units => name.encode_utf16().count(),
        };
        if u32::try_from(length).map_or(true, |length| length > self.name_max) {
            return Err(LimitProblem::NameTooLong { max: self.name_max });
        }
        Ok(())
    }

    /// Whether the file system takes a file of `size`.
    pub fn check_size(&self, size: ByteSize) -> Result<(), LimitProblem> {
        match self.max_file_size {
            Some(max) if size > max => Err(LimitProblem::TooLarge { max }),
            _ => Ok(()),
        }
    }

    /// The names that would be one name with an earlier one on a case-insensitive volume, each with that earlier name,
    /// in input order.
    pub fn case_clashes<'a>(&self, names: &[&'a str]) -> Vec<(&'a str, &'a str)> {
        if self.case == CaseRule::Sensitive {
            return Vec::new();
        }
        let lowered: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
        let mut clashes = Vec::new();
        for (index, name) in names.iter().enumerate() {
            if let Some(earlier) = lowered[..index].iter().position(|earlier| *earlier == lowered[index]) {
                clashes.push((*name, names[earlier]));
            }
        }
        clashes
    }

    fn refuses(&self, character: char) -> bool {
        match self.characters {
            CharacterRule::Unix => matches!(character, '/' | '\0'),
            CharacterRule::Windows => character == '/' || WINDOWS_REFUSED.contains(&character) || character < '\u{20}',
        }
    }
}

impl LimitProblem {
    /// The report's words for the item `name`: one `core.report.refused.*` key.
    pub fn text(&self, name: &str) -> Text {
        let name = TextArg::Text(name.to_owned());
        match self {
            Self::InvalidCharacter { character } => core_text(texts::REPORT_REFUSED_INVALID_CHARACTER)
                .with("name", name)
                .with("character", TextArg::Text(character.to_string())),
            Self::NameTooLong { max } => core_text(texts::REPORT_REFUSED_NAME_TOO_LONG)
                .with("name", name)
                .with("max", TextArg::Count(u64::from(*max))),
            Self::CaseClash { with } => {
                core_text(texts::REPORT_REFUSED_CASE_CLASH).with("name", name).with("with", TextArg::Text(with.clone()))
            }
            Self::TooLarge { max } => {
                core_text(texts::REPORT_REFUSED_TOO_LARGE).with("name", name).with("max", TextArg::Size(*max))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{ByteSize, CaseRule, CharacterRule, DestinationLimits, LimitProblem, NameUnits};

    fn limits(file_system: &str) -> DestinationLimits {
        DestinationLimits::of(file_system, Some(255), Some(false), None)
    }

    mod negative {
        use super::*;

        #[test]
        fn fat_refuses_a_colon() {
            assert_eq!(limits("msdos").check_name("a:b.txt"), Err(LimitProblem::InvalidCharacter { character: ':' }));
        }

        #[test]
        fn ntfs_refuses_a_trailing_dot() {
            assert_eq!(limits("ntfs").check_name("a."), Err(LimitProblem::InvalidCharacter { character: '.' }));
            assert_eq!(limits("ntfs").check_name("a "), Err(LimitProblem::InvalidCharacter { character: ' ' }));
        }

        #[test]
        fn ntfs_refuses_a_question_mark() {
            assert_eq!(limits("ntfs").check_name("CON?"), Err(LimitProblem::InvalidCharacter { character: '?' }));
        }

        #[test]
        fn a_long_name_counts_utf16_units_on_exfat() {
            let name = "𝄞".repeat(128);

            assert_eq!(name.len(), 512);
            assert_eq!(limits("exfat").check_name(&name), Err(LimitProblem::NameTooLong { max: 255 }));
            assert_eq!(limits("exfat").check_name(&"𝄞".repeat(127)), Ok(()));
        }

        #[test]
        fn a_long_name_counts_bytes_on_apfs() {
            assert_eq!(limits("apfs").check_name(&"é".repeat(128)), Err(LimitProblem::NameTooLong { max: 255 }));
        }

        #[test]
        fn a_case_clash_is_found_case_insensitive() {
            let limits = DestinationLimits::of("exfat", None, None, None);

            assert_eq!(limits.case_clashes(&["Photo", "other", "photo"]), [("photo", "Photo")]);
        }

        #[test]
        fn fat32_refuses_4_gib() {
            let limits = DestinationLimits::of("msdos", None, None, Some(32));

            let four_gib = 4 * 1024 * 1024 * 1024;
            assert_eq!(
                limits.check_size(ByteSize::new(four_gib)),
                Err(LimitProblem::TooLarge { max: ByteSize::new(four_gib - 1) })
            );
            assert_eq!(limits.check_size(ByteSize::new(four_gib - 1)), Ok(()));
        }

        #[test]
        fn a_control_character_is_refused_on_windows_names() {
            assert_eq!(
                limits("msdos").check_name("a\u{1}b"),
                Err(LimitProblem::InvalidCharacter { character: '\u{1}' })
            );
        }

        #[test]
        fn a_slash_and_a_nul_are_refused_everywhere() {
            assert_eq!(limits("apfs").check_name("a/b"), Err(LimitProblem::InvalidCharacter { character: '/' }));
            assert_eq!(limits("apfs").check_name("a\0b"), Err(LimitProblem::InvalidCharacter { character: '\0' }));
        }
    }

    mod positive {
        use super::*;
        use crate::{Text, TextArg};

        #[test]
        fn apfs_takes_any_name_but_a_slash() {
            assert_eq!(limits("apfs").check_name("a:b?.txt"), Ok(()));
            assert_eq!(limits("apfs").check_name("a."), Ok(()));
        }

        #[test]
        fn a_driver_named_ntfs_takes_windows_rules() {
            for name in ["fusefs_ntfs", "ufsd_NTFS"] {
                let limits = limits(name);

                assert_eq!(limits.characters, CharacterRule::Windows);
                assert_eq!(limits.name_units, NameUnits::Utf16Units);
            }
        }

        #[test]
        fn unknown_values_take_the_safe_defaults() {
            let limits = DestinationLimits::of("apfs", None, None, None);

            assert_eq!(limits.name_max, 255);
            assert_eq!(limits.case, CaseRule::Insensitive);
            assert_eq!(limits.max_file_size, None);
            assert_eq!(limits.characters, CharacterRule::Unix);
            assert_eq!(limits.name_units, NameUnits::Utf8Bytes);
        }

        #[test]
        fn sixty_four_or_more_bits_set_no_limit() {
            assert_eq!(DestinationLimits::of("apfs", None, None, Some(64)).max_file_size, None);
            assert_eq!(
                DestinationLimits::of("apfs", None, None, Some(56)).max_file_size,
                Some(ByteSize::new((1 << 56) - 1))
            );
            assert_eq!(
                DestinationLimits::of("msdos", None, None, Some(33)).max_file_size,
                Some(ByteSize::new((1 << 33) - 1))
            );
        }

        #[test]
        fn a_case_sensitive_volume_has_no_clash() {
            let limits = DestinationLimits::of("apfs", None, Some(true), None);

            assert_eq!(limits.case_clashes(&["Photo", "photo"]), Vec::<(&str, &str)>::new());
        }

        #[test]
        fn each_problem_has_its_text() {
            let keys = |problem: LimitProblem| problem.text("a").key().as_str().to_owned();

            assert_eq!(
                keys(LimitProblem::InvalidCharacter { character: ':' }),
                "core.report.refused.invalid-character"
            );
            assert_eq!(keys(LimitProblem::NameTooLong { max: 255 }), "core.report.refused.name-too-long");
            assert_eq!(keys(LimitProblem::CaseClash { with: "b".to_owned() }), "core.report.refused.case-clash");
            assert_eq!(keys(LimitProblem::TooLarge { max: ByteSize::new(1) }), "core.report.refused.too-large");
            let text: Text = LimitProblem::CaseClash { with: "B".to_owned() }.text("a");
            assert_eq!(text.args().get("with"), Some(&TextArg::Text("B".to_owned())));
            assert_eq!(text.args().get("name"), Some(&TextArg::Text("a".to_owned())));
        }

        #[test]
        fn a_reserved_windows_name_is_accepted() {
            assert_eq!(limits("ntfs").check_name("CON"), Ok(()));
            assert_eq!(limits("ntfs").check_name("nul.txt"), Ok(()));
        }
    }
}
