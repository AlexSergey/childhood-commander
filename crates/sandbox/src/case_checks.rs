//! The checks a case file passes after it is parsed, each over the whole file, in the order of `CaseFileError`.

use std::collections::{HashMap, HashSet};

use commander_core::{AnswerKey, Output, ViewerMode, core_commands, is_feature_name};
use serde::Deserialize;
use serde::de::value::StrDeserializer;

use crate::case_file::{Case, CaseFile, CaseFileError, CaseKind, Expected, Step, ViewerExpected, hex_bytes};
use crate::case_path::{age_seconds, in_trash, link_stays_inside, plain_path};
use crate::disk_checks::{check_disk_steps, check_disks};
use crate::phone_checks::{check_phone_expectations, check_phone_steps, check_phones};

const MAX_MODE: u32 = 0o777;
const MAX_NAME: u32 = 1024;
const MIN_SIZE_BITS: u32 = 32;
const MAX_SIZE_BITS: u32 = 64;

pub(crate) fn check(feature: &str, file: &CaseFile) -> Result<(), CaseFileError> {
    check_feature(feature, file)?;
    check_cases(file)?;
    check_paths(file)?;
    check_trash(file)?;
    check_path_twice(file)?;
    check_under_a_file(file)?;
    check_contents(file)?;
    check_ages(file)?;
    check_modes(file)?;
    check_volumes(file)?;
    check_phones(file)?;
    check_phone_steps(file)?;
    check_disks(file)?;
    check_disk_steps(file)?;
    check_links(file)?;
    check_answers(file)?;
    check_outputs(file)?;
    check_commands(file)?;
    check_expectations(file)?;
    check_viewers(file)?;
    check_phone_expectations(file)
}

fn check_feature(feature: &str, file: &CaseFile) -> Result<(), CaseFileError> {
    if !is_feature_name(feature) {
        return Err(CaseFileError::BadFeature { feature: feature.to_owned() });
    }
    if file.feature != feature {
        return Err(CaseFileError::FeatureMismatch { file: feature.to_owned(), feature: file.feature.clone() });
    }
    Ok(())
}

fn check_cases(file: &CaseFile) -> Result<(), CaseFileError> {
    if file.cases.is_empty() {
        return Err(CaseFileError::NoCases);
    }
    let mut names = HashSet::new();
    let mut positive_seen = false;
    for case in &file.cases {
        if !names.insert(case.name.as_str()) {
            return Err(CaseFileError::DuplicateName { name: case.name.clone() });
        }
        match case.kind {
            CaseKind::Positive => positive_seen = true,
            CaseKind::Negative if positive_seen => {
                return Err(CaseFileError::NegativeAfterPositive { name: case.name.clone() });
            }
            CaseKind::Negative => {}
        }
    }
    Ok(())
}

/// Every path the case lays out: its folders, files and links, in that order.
fn laid_out(case: &Case) -> impl Iterator<Item = &str> {
    let dirs = case.dirs.iter().map(|dir| dir.path.as_str());
    let files = case.files.iter().map(|file| file.path.as_str());
    let links = case.links.iter().map(|link| link.path.as_str());
    let fifos = case.fifos.iter().map(|fifo| fifo.path.as_str());
    dirs.chain(files).chain(links).chain(fifos)
}

fn check_paths(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let expected = case.expect.after.iter().map(|expected| expected.path.as_str());
        if let Some(path) = laid_out(case).chain(expected).find(|path| !plain_path(path)) {
            return Err(CaseFileError::BadPath { case: case.name.clone(), path: path.to_owned() });
        }
    }
    Ok(())
}

fn check_trash(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        if let Some(path) = laid_out(case).find(|path| in_trash(path)) {
            return Err(CaseFileError::InTrash { case: case.name.clone(), path: path.to_owned() });
        }
    }
    Ok(())
}

/// A path and each folder above it down from `home/`, never `home` itself, the path last.
fn with_parents(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').skip(1).filter_map(|(end, _)| path.get(..end)).chain(std::iter::once(path))
}

fn check_path_twice(file: &CaseFile) -> Result<(), CaseFileError> {
    let mut owners: HashMap<&str, &str> = HashMap::new();
    for case in &file.cases {
        let mut named = HashSet::new();
        for path in laid_out(case) {
            if !named.insert(path) {
                return Err(path_twice(path, &case.name, &case.name));
            }
            for each in with_parents(path) {
                let owner = *owners.entry(each).or_insert(case.name.as_str());
                if owner != case.name {
                    return Err(path_twice(each, owner, &case.name));
                }
            }
        }
    }
    Ok(())
}

fn path_twice(path: &str, first: &str, second: &str) -> CaseFileError {
    CaseFileError::PathTwice { path: path.to_owned(), first: first.to_owned(), second: second.to_owned() }
}

fn check_under_a_file(file: &CaseFile) -> Result<(), CaseFileError> {
    let leaves: Vec<&str> = file
        .cases
        .iter()
        .flat_map(|case| {
            let fifos = case.fifos.iter().map(|fifo| fifo.path.as_str());
            case.files
                .iter()
                .map(|file| file.path.as_str())
                .chain(case.links.iter().map(|l| l.path.as_str()))
                .chain(fifos)
        })
        .collect();
    for case in &file.cases {
        for path in laid_out(case) {
            let below = leaves.iter().find(|leaf| path.strip_prefix(*leaf).is_some_and(|rest| rest.starts_with('/')));
            if let Some(leaf) = below {
                return Err(CaseFileError::UnderAFile {
                    case: case.name.clone(),
                    path: path.to_owned(),
                    file: (*leaf).to_owned(),
                });
            }
        }
    }
    Ok(())
}

fn check_contents(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for spec in &case.files {
            let given = [spec.text.is_some(), spec.size.is_some(), spec.hex.is_some()];
            if given.into_iter().filter(|given| *given).count() > 1 {
                return Err(CaseFileError::TwoContents { case: case.name.clone(), path: spec.path.clone() });
            }
            if spec.hex.as_deref().is_some_and(|hex| hex_bytes(hex).is_none()) {
                return Err(CaseFileError::BadHex { case: case.name.clone(), path: spec.path.clone() });
            }
        }
    }
    Ok(())
}

fn check_ages(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let dirs = case.dirs.iter().filter_map(|dir| dir.age.as_deref());
        let files = case.files.iter().filter_map(|file| file.age.as_deref());
        if let Some(age) = dirs.chain(files).find(|age| age_seconds(age).is_none()) {
            return Err(CaseFileError::BadAge { case: case.name.clone(), age: age.to_owned() });
        }
    }
    Ok(())
}

fn check_modes(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let dirs = case.dirs.iter().map(|dir| (dir.path.as_str(), dir.mode));
        let files = case.files.iter().map(|file| (file.path.as_str(), file.mode));
        let expected = case.expect.after.iter().map(|expected| (expected.path.as_str(), expected.mode));
        let over = dirs
            .chain(files)
            .chain(expected)
            .find_map(|(path, mode)| mode.filter(|mode| *mode > MAX_MODE).map(|mode| (path, mode)));
        if let Some((path, mode)) = over {
            return Err(CaseFileError::ModeOutOfRange { case: case.name.clone(), path: path.to_owned(), mode });
        }
    }
    Ok(())
}

fn check_volumes(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let Some(volume) = &case.volume else { continue };
        let reason = if volume.name_max.is_some_and(|max| !(1..=MAX_NAME).contains(&max)) {
            Some("name-max is 1 to 1024")
        } else if volume.file_size_bits.is_some_and(|bits| !(MIN_SIZE_BITS..=MAX_SIZE_BITS).contains(&bits)) {
            Some("file-size-bits is 32 to 64")
        } else if volume.file_system.as_deref().is_some_and(str::is_empty) {
            Some("file-system is empty")
        } else {
            None
        };
        if let Some(reason) = reason {
            return Err(CaseFileError::BadVolume { case: case.name.clone(), reason: reason.to_owned() });
        }
    }
    Ok(())
}

fn check_links(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let links = case.links.iter().map(|link| (link.path.as_str(), link.target.as_str()));
        let expected =
            case.expect.after.iter().filter_map(|e| e.link.as_deref().map(|target| (e.path.as_str(), target)));
        if let Some((path, _)) = links.chain(expected).find(|(path, target)| !link_stays_inside(path, target)) {
            return Err(CaseFileError::LinkOutside { case: case.name.clone(), path: path.to_owned() });
        }
    }
    Ok(())
}

fn check_answers(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for step in &case.steps {
            let Step::Answer { answer, .. } = step else { continue };
            if AnswerKey::deserialize(StrDeserializer::<serde::de::value::Error>::new(answer)).is_err() {
                return Err(CaseFileError::BadAnswer { case: case.name.clone(), answer: answer.clone() });
            }
        }
    }
    Ok(())
}

fn check_outputs(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for step in &case.steps {
            let Step::SaveCommand { output, .. } = step else { continue };
            if Output::deserialize(StrDeserializer::<serde::de::value::Error>::new(output)).is_err() {
                return Err(CaseFileError::BadOutput { case: case.name.clone(), output: output.clone() });
            }
        }
    }
    Ok(())
}

fn check_commands(file: &CaseFile) -> Result<(), CaseFileError> {
    let commands = core_commands();
    for case in &file.cases {
        for step in &case.steps {
            let Step::Command { command, .. } = step else { continue };
            if !commands.iter().any(|core| core.id == command) {
                return Err(CaseFileError::BadCommand { case: case.name.clone(), command: command.clone() });
            }
        }
    }
    Ok(())
}

/// How many of the checks an expectation says; `folder` and `absent` say something only when `true`.
fn said(expected: &Expected) -> Option<usize> {
    if expected.folder == Some(false) || expected.absent == Some(false) {
        return None;
    }
    let said = [
        expected.text.is_some(),
        expected.size.is_some(),
        expected.folder.is_some(),
        expected.link.is_some(),
        expected.absent.is_some(),
        expected.mode.is_some(),
        expected.locked.is_some(),
    ];
    Some(said.into_iter().filter(|said| *said).count())
}

fn check_expectations(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for expected in &case.expect.after {
            let path = expected.path.clone();
            match said(expected) {
                Some(1) => {}
                Some(0) => return Err(CaseFileError::NothingToCheck { case: case.name.clone(), path }),
                _ => return Err(CaseFileError::ExpectationShape { case: case.name.clone(), path }),
            }
        }
    }
    Ok(())
}

/// What is wrong with an expectation of a viewer: `closed` stands alone, something is said, and each mode is one.
fn wrong_with(expected: &ViewerExpected) -> Option<String> {
    let ViewerExpected { closed, name, mode, modes, notes, failed, at, of } = expected;
    let says_more = name.is_some()
        || mode.is_some()
        || modes.is_some()
        || notes.is_some()
        || failed.is_some()
        || at.is_some()
        || of.is_some();
    match closed {
        Some(true) if says_more => return Some("`closed` is said alone".to_owned()),
        Some(false) => return Some("only `closed = true` says something".to_owned()),
        None if !says_more => return Some("the expectation says nothing".to_owned()),
        _ => {}
    }
    let words = mode.iter().chain(modes.iter().flatten());
    let is_mode =
        |word: &&String| ViewerMode::deserialize(StrDeserializer::<serde::de::value::Error>::new(word)).is_ok();
    words.filter(|word| !is_mode(word)).map(|word| format!("`{word}` is no mode")).next()
}

fn check_viewers(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let expected = [("viewer", &case.expect.viewer), ("quick-view", &case.expect.quick_view)];
        for (viewer, expected) in expected {
            if let Some(reason) = expected.as_ref().and_then(wrong_with) {
                let reason = format!("{viewer}: {reason}");
                return Err(CaseFileError::ViewerExpectation { case: case.name.clone(), reason });
            }
        }
    }
    Ok(())
}
