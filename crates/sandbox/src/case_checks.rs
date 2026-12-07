//! The checks a case file passes after it is parsed, each over the whole file, in the order of `CaseFileError`.

use std::collections::{HashMap, HashSet};

use commander_core::{AnswerKey, is_feature_name};
use serde::Deserialize;
use serde::de::value::StrDeserializer;

use crate::case_file::{Case, CaseFile, CaseFileError, CaseKind, Expected, Step};
use crate::case_path::{age_seconds, in_trash, link_stays_inside, plain_path};

const MAX_MODE: u32 = 0o777;

pub(crate) fn check(feature: &str, file: &CaseFile) -> Result<(), CaseFileError> {
    check_feature(feature, file)?;
    check_cases(file)?;
    check_paths(file)?;
    check_trash(file)?;
    check_path_twice(file)?;
    check_under_a_file(file)?;
    check_text_and_size(file)?;
    check_ages(file)?;
    check_modes(file)?;
    check_links(file)?;
    check_answers(file)?;
    check_expectations(file)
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
    dirs.chain(files).chain(links)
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
            case.files.iter().map(|file| file.path.as_str()).chain(case.links.iter().map(|l| l.path.as_str()))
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

fn check_text_and_size(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        if let Some(spec) = case.files.iter().find(|spec| spec.text.is_some() && spec.size.is_some()) {
            return Err(CaseFileError::TextAndSize { case: case.name.clone(), path: spec.path.clone() });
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
        let dirs = case.dirs.iter().filter_map(|dir| dir.mode);
        let files = case.files.iter().filter_map(|file| file.mode);
        if let Some(mode) = dirs.chain(files).find(|mode| *mode > MAX_MODE) {
            return Err(CaseFileError::BadMode { case: case.name.clone(), mode });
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

/// Exactly one of the five is set; `folder` and `absent` say something only when `true`.
fn says_one_thing(expected: &Expected) -> bool {
    let said = [
        expected.text.is_some(),
        expected.size.is_some(),
        expected.folder.is_some(),
        expected.link.is_some(),
        expected.absent.is_some(),
    ];
    said.into_iter().filter(|said| *said).count() == 1
        && expected.folder != Some(false)
        && expected.absent != Some(false)
}

fn check_expectations(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        if let Some(expected) = case.expect.after.iter().find(|expected| !says_one_thing(expected)) {
            return Err(CaseFileError::ExpectationShape { case: case.name.clone(), path: expected.path.clone() });
        }
    }
    Ok(())
}
