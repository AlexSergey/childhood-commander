//! The reading probe: what this Mac says of its disks, run by hand (docs/testing.md, "Measurements").
//!
//! Nothing here asks the Mac unless the environment says so, and a line holds fixed words and numbers alone: no name,
//! server, maker or model of a disk.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;
use std::{fmt, fs};

use commander_core::{DiskDescription, Disks, VolumeKind};

use super::table::{Table, has, is_hidden, is_startup, kind_of, whole_of};
use super::{MacDisks, Started, locked};
use crate::ffi::disks::{Described, Hear, Mount, Notice, hear_disks, mounts};
use crate::ffi::volume_name;

const WORD: &str = "COMMANDER_DISKS_PROBE";
/// How to run it, said when the word is missing.
const HOW: &str = "this test reads this Mac's disks and changes nothing. Run it by hand with COMMANDER_DISKS_PROBE=now, \
    or =watch to hear disks come and go too (docs/testing.md, \"Measurements\")";
/// The start is over when the session said nothing for so long.
const QUIET: Duration = Duration::from_secs(3);
/// `watch` ends when nothing was heard for so long.
const WATCHED: Duration = Duration::from_secs(60);
/// `watch` ends after so many changes of the list.
const CHANGES: usize = 4;
const CLOSING: Duration = Duration::from_secs(5);

/// The protocols with a word of their own: the probe's and the system's.
const PROTOCOLS: [(&str, &str); 8] = [
    ("apple-fabric", "Apple Fabric"),
    ("pci-express", "PCI-Express"),
    ("nvme", "NVMe"),
    ("sata", "SATA"),
    ("usb", "USB"),
    ("thunderbolt", "Thunderbolt"),
    ("secure-digital", "Secure Digital"),
    ("virtual-interface", "Virtual Interface"),
];
/// The file systems with a word of their own.
const FILE_SYSTEMS: [&str; 7] = ["apfs", "hfs", "msdos", "exfat", "ntfs", "smbfs", "webdav"];
const IMAGE_MODEL: &str = "Disk Image";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Now,
    Watch,
}

impl Asked {
    fn of(word: Option<&str>) -> Result<Self, &'static str> {
        match word {
            Some("now") => Ok(Self::Now),
            Some("watch") => Ok(Self::Watch),
            _ => Err(HOW),
        }
    }
}

fn protocol_word(protocol: Option<&str>) -> &'static str {
    let Some(protocol) = protocol else { return "none" };
    let known = PROTOCOLS.iter().find(|(_, system)| system.eq_ignore_ascii_case(protocol));
    known.map_or("another", |(word, _)| word)
}

fn file_system_word(file_system: &str) -> &'static str {
    FILE_SYSTEMS.into_iter().find(|known| *known == file_system).unwrap_or("another")
}

fn said(answer: Option<bool>) -> &'static str {
    match answer {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unsaid",
    }
}

fn kind_word(kind: VolumeKind) -> &'static str {
    match kind {
        VolumeKind::Internal => "internal",
        VolumeKind::External => "external",
        VolumeKind::Removable => "removable",
        VolumeKind::Network => "network",
        VolumeKind::DiskImage => "disk-image",
    }
}

/// What the probe says: no variant and no field takes a text that is not fixed, so nothing of a disk can be printed.
enum Said {
    Word(&'static str),
    Count(&'static str, usize),
    Heard(Option<Line>),
    Line(Line),
}

/// A mount or a disk: its number in the run, the fixed words, and the number of the first line of its whole disk.
struct Line {
    number: usize,
    words: [(&'static str, &'static str); 14],
    first: usize,
}

impl fmt::Display for Line {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:", self.number)?;
        for (label, word) in self.words {
            write!(formatter, " {label} {word},")?;
        }
        write!(formatter, " disk-of {}", self.first)
    }
}

fn say(said: &Said) {
    match said {
        Said::Word(word) => println!("{word}"),
        Said::Count(label, count) => println!("{label}: {count}"),
        Said::Heard(None) => println!("heard there"),
        Said::Heard(Some(line)) => println!("heard there, {line}"),
        Said::Line(line) => println!("{line}"),
    }
}

/// The numbers the run gave to the lines and to the whole disks, by their names, which are never shown.
#[derive(Default)]
struct Numbers {
    lines: BTreeMap<String, usize>,
    wholes: BTreeMap<String, usize>,
}

impl Numbers {
    /// The line of a mount, of a disk not mounted, or of a mount with what is said of it.
    fn line(&mut self, mount: Option<&Mount>, disk: Option<&Described>) -> Line {
        let root = mount.map(|mount| mount.root.to_string_lossy().into_owned());
        let name = disk.map(|disk| disk.id.clone()).or(root).unwrap_or_default();
        let next = self.lines.len() + 1;
        let number = *self.lines.entry(name.clone()).or_insert(next);
        let first = *self.wholes.entry(disk.map_or(name, whole_of)).or_insert(number);

        let kind = match (mount, disk) {
            (Some(mount), disk) => Some(kind_of(mount, disk)),
            (None, disk) => disk.map(|disk| disk.description.kind()),
        };
        let about = disk.map(|disk| &disk.description);
        let flag = |flag| said(mount.map(|mount| has(mount, flag)));
        let file_system = mount.map(|mount| mount.file_system.as_str());
        let file_system = file_system.or(disk.and_then(|disk| disk.file_system.as_deref()));
        let joined = match (mount, disk) {
            (Some(mount), Some(disk)) if disk.path.as_ref() == Some(&mount.root) => "path",
            (Some(_), Some(_)) => "name",
            _ => "nothing",
        };
        let words = [
            ("kind", kind.map_or("unsaid", kind_word)),
            ("protocol", protocol_word(about.and_then(|about| about.protocol.as_deref()))),
            ("image-model", said(about.and_then(|about| about.model.as_deref()).map(|model| model == IMAGE_MODEL))),
            ("removable", said(about.and_then(|about| about.removable))),
            ("ejectable", said(about.and_then(|about| about.ejectable))),
            ("internal", said(about.and_then(|about| about.internal))),
            ("network", said(about.map(|about| about.network))),
            ("mountable", said(disk.map(|disk| disk.mountable))),
            ("mounted", said(Some(mount.is_some()))),
            ("read-only", flag(libc::MNT_RDONLY)),
            ("startup", said(mount.map(is_startup))),
            ("hidden", said(mount.map(is_hidden))),
            ("file-system", file_system.map_or("unsaid", file_system_word)),
            ("joined-by", joined),
        ];
        Line { number, words, first }
    }

    /// A line for each mount, then for each disk not mounted.
    fn all(&mut self, table: &Table) -> Vec<Line> {
        let mut joined = BTreeSet::new();
        let mut lines = Vec::new();
        for mount in table.mounts() {
            let disk = table.described_at(mount);
            joined.extend(disk.map(|disk| &disk.id));
            lines.push(self.line(Some(mount), disk));
        }
        let others = table.described().filter(|disk| !joined.contains(&disk.id));
        lines.extend(others.map(|disk| self.line(None, Some(disk))));
        lines
    }

    /// The line of the disk `id` alone.
    fn one(&mut self, table: &Table, id: &str) -> Option<Line> {
        let disk = table.described().find(|disk| disk.id == id)?;
        let is_its = |mount: &&Mount| table.described_at(mount).is_some_and(|joined| joined.id == id);
        Some(self.line(table.mounts().iter().find(is_its), Some(disk)))
    }
}

/// What the probe is told, after the list took it in.
enum Told {
    There(String),
    Left,
    Deaf,
}

fn say_all(disks: &MacDisks, numbers: &mut Numbers) {
    let lines = numbers.all(&locked(&disks.shared.table));
    for line in lines {
        say(&Said::Line(line));
    }
}

/// The Mac's own disks, with each notice told here too.
fn heard_disks(tells: Sender<Told>) -> MacDisks {
    let deaf = tells.clone();
    let listen = move |started: Started, hear: &mut Hear<'_>| {
        let mut both = |notice: Option<Notice>| {
            let told = match &notice {
                Some(Notice::There(disk)) => Some(Told::There(disk.id.clone())),
                Some(Notice::Left { .. }) => Some(Told::Left),
                None => None,
            };
            let wait = hear(notice);
            if let Some(told) = told {
                let _ = tells.send(told);
            }
            wait
        };
        hear_disks(|stop| started(Box::new(move || stop.stop())), &mut both)
    };
    let deaf = move |_| drop(deaf.send(Told::Deaf));
    MacDisks::start(mounts, volume_name(Path::new("/")), super::SETTLE, listen, deaf).unwrap()
}

/// Waits until the session is quiet; how many disks it told of by itself.
fn the_start(told: &Receiver<Told>) -> usize {
    let mut there = BTreeSet::new();
    while let Ok(word) = told.recv_timeout(QUIET) {
        match word {
            Told::There(id) => drop(there.insert(id)),
            Told::Left => {}
            Told::Deaf => say(&Said::Word("deaf")),
        }
    }
    there.len()
}

fn watch(disks: &MacDisks, told: &Receiver<Told>, numbers: &mut Numbers) {
    say(&Said::Word("watching"));
    let mut list = disks.list();
    let mut changes = 0;
    while changes < CHANGES {
        match told.recv_timeout(WATCHED) {
            Ok(Told::There(id)) => {
                let line = numbers.one(&locked(&disks.shared.table), &id);
                say(&Said::Heard(line));
            }
            Ok(Told::Left) => say(&Said::Word("heard left")),
            Ok(Told::Deaf) => return say(&Said::Word("deaf")),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return say(&Said::Word("nothing more")),
        }
        let now = disks.list();
        if now != list {
            list = now;
            changes += 1;
            say(&Said::Word("the list changed"));
            say_all(disks, numbers);
        }
    }
}

#[test]
#[ignore = "reads this Mac's disks; run by hand"]
fn reads_the_disks() {
    let asked = Asked::of(std::env::var(WORD).ok().as_deref()).unwrap();
    let (tells, told) = mpsc::channel();
    let disks = heard_disks(tells);
    let at_start = the_start(&told);
    let mut numbers = Numbers::default();
    say_all(&disks, &mut numbers);
    say(&Said::Count("told-at-start", at_start));
    if asked == Asked::Watch {
        watch(&disks, &told, &mut numbers);
    }
    disks.close(CLOSING);
}

/// A recorded description and the kind it has, in the probe's words.
fn recorded(text: &str) -> (DiskDescription, String) {
    let table: toml::Table = text.parse().unwrap();
    let word = |key: &str| table[key].as_str().unwrap().to_owned();
    let answer = |key: &str| match word(key).as_str() {
        "yes" => Some(true),
        "no" => Some(false),
        "unsaid" => None,
        other => unreachable!("{key} is {other}"),
    };
    let protocol = word("protocol");
    let known = PROTOCOLS.iter().find(|(known, _)| *known == protocol);
    assert!(known.is_some() || protocol == "none", "{protocol} has no word");
    let description = DiskDescription {
        label: Some(word("label")),
        network: answer("network").unwrap(),
        removable: answer("removable"),
        ejectable: answer("ejectable"),
        internal: answer("internal"),
        protocol: known.map(|(_, system)| (*system).to_owned()),
        model: (answer("image-model") == Some(true)).then(|| IMAGE_MODEL.to_owned()),
    };
    (description, word("kind"))
}

mod negative {
    use super::*;

    #[test]
    fn without_its_word_the_probe_reads_nothing() {
        for word in [None, Some(""), Some("yes"), Some("NOW")] {
            assert_eq!(Asked::of(word), Err(HOW));
        }
    }

    #[test]
    fn an_unknown_protocol_is_another() {
        assert_eq!(protocol_word(Some("a maker's own")), "another");
        assert_eq!(protocol_word(None), "none");
        assert_eq!(file_system_word("a maker's own"), "another");
    }

    #[test]
    fn no_text_of_a_disk_is_in_its_line() {
        let description = DiskDescription {
            label: Some("SECRET".to_owned()),
            protocol: Some("SECRET".to_owned()),
            model: Some("SECRET".to_owned()),
            ..DiskDescription::default()
        };
        let disk = Described {
            id: "SECRET".to_owned(),
            whole: Some("SECRET".to_owned()),
            description,
            path: Some("/Volumes/SECRET".into()),
            mountable: true,
            content: Some("SECRET".to_owned()),
            file_system: Some("SECRET".to_owned()),
            on_device: Some(1),
            uuid: None,
        };
        let mount = Mount {
            root: "/Volumes/SECRET".into(),
            disk: Some("SECRET".to_owned()),
            file_system: "SECRET".to_owned(),
            device: 1,
            flags: 0,
        };
        let mut numbers = Numbers::default();

        for line in
            [numbers.line(Some(&mount), Some(&disk)), numbers.line(None, Some(&disk)), numbers.line(Some(&mount), None)]
        {
            assert!(!line.to_string().contains("SECRET"), "{line}");
        }
    }
}

mod positive {
    use super::*;

    #[test]
    fn every_recorded_description_has_its_kind() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/disks");
        let mut seen = 0;
        for file in fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let (description, kind) = recorded(&fs::read_to_string(&path).unwrap());
            assert_eq!(kind_word(description.kind()), kind, "{}", path.display());
            seen += 1;
        }
        assert!(seen >= 2);
    }
}
