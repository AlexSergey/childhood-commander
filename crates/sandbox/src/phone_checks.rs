//! The checks of a case's phones, and of the steps and expectations about them.

use std::collections::HashSet;

use crate::case_file::{Case, CaseFile, CaseFileError, Step};
use crate::case_path::plain_name;
use crate::phone_spec::{PhoneExpected, PhoneSpec, PhoneState, StorageSpec};

/// Each phone can be simulated as it is written.
pub(crate) fn check_phones(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        let mut names = HashSet::new();
        for phone in &case.phones {
            let wrong = if names.insert(&phone.name) {
                wrong_phone(phone)
            } else {
                Some("two phones have this name".to_owned())
            };
            if let Some(reason) = wrong {
                return Err(bad_phone(case, &phone.name, reason));
            }
        }
    }
    Ok(())
}

/// Each step about a phone names one of the case, or a zone one of them shows.
pub(crate) fn check_phone_steps(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for step in &case.steps {
            match step {
                Step::Unplug { phone }
                | Step::Plug { phone }
                | Step::Unlock { phone }
                | Step::AllowAccess { phone }
                    if case.phones.iter().all(|known| known.name != *phone) =>
                {
                    return Err(CaseFileError::UnknownPhone { case: case.name.clone(), phone: phone.clone() });
                }
                Step::OpenZone { zone, .. } if !case.phones.iter().any(|phone| phone.shows(zone)) => {
                    return Err(CaseFileError::UnknownZone { case: case.name.clone(), zone: zone.clone() });
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Each expectation names a storage's zone and a path in it, and says one thing.
pub(crate) fn check_phone_expectations(file: &CaseFile) -> Result<(), CaseFileError> {
    for case in &file.cases {
        for expected in &case.expect.phone {
            let (case_name, path) = (case.name.clone(), expected.path.clone());
            let Some(phone) = case.phones.iter().find(|phone| phone.storage_of(&expected.zone).is_some()) else {
                return Err(CaseFileError::UnknownZone { case: case_name, zone: expected.zone.clone() });
            };
            if let Some(reason) = wrong_path(&path) {
                return Err(bad_phone(case, &phone.name, reason));
            }
            match said(expected) {
                Some(1) => {}
                Some(0) => return Err(CaseFileError::NothingToCheck { case: case_name, path }),
                _ => return Err(CaseFileError::ExpectationShape { case: case_name, path }),
            }
        }
    }
    Ok(())
}

fn bad_phone(case: &Case, phone: &str, reason: String) -> CaseFileError {
    CaseFileError::BadPhone { case: case.name.clone(), phone: phone.to_owned(), reason }
}

fn wrong_phone(phone: &PhoneSpec) -> Option<String> {
    if let Some(reason) = wrong_name(&phone.name) {
        return Some(reason);
    }
    match (phone.state, phone.storages.is_empty()) {
        (Some(PhoneState::Charging), false) => return Some("a phone that only charges has no storage".to_owned()),
        (None, true) => return Some("a phone that is ready has a storage".to_owned()),
        _ => {}
    }
    let mut names = HashSet::new();
    phone.storages.iter().find_map(|storage| {
        wrong_name(&storage.name)
            .or_else(|| (!names.insert(&storage.name)).then(|| format!("two storages are named `{}`", storage.name)))
            .or_else(|| wrong_items(storage))
            .or_else(|| wrong_second_entry(phone, storage))
    })
}

fn wrong_name(name: &str) -> Option<String> {
    (!plain_name(name)).then(|| format!("`{name}` is not a plain name"))
}

fn wrong_path(path: &str) -> Option<String> {
    (!path.split('/').all(plain_name)).then(|| format!("`{path}` is not a relative path of plain names"))
}

/// The folders above `path`.
fn above(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').filter_map(|(end, _)| path.get(..end))
}

fn wrong_items(storage: &StorageSpec) -> Option<String> {
    let files: Vec<&str> = storage.files.iter().map(|file| file.path.as_str()).collect();
    let mut named = HashSet::new();
    for folder in &storage.folders {
        if !named.insert(folder.as_str()) {
            return Some(format!("the folder `{folder}` is named twice"));
        }
    }
    let paths = || files.iter().copied().chain(storage.folders.iter().map(String::as_str));
    if let Some(reason) = paths().find_map(wrong_path) {
        return Some(reason);
    }
    let folders: HashSet<&str> = paths().flat_map(above).chain(named).collect();
    files.iter().find(|file| folders.contains(*file)).map(|file| format!("`{file}` is a file and a folder"))
}

fn wrong_second_entry(phone: &PhoneSpec, storage: &StorageSpec) -> Option<String> {
    let mut taken: HashSet<String> = storage.files.iter().map(|file| file.path.clone()).collect();
    taken.extend(storage.folders.iter().cloned());
    for entry in &storage.second_entries {
        let (path, name) = (&entry.path, &entry.name);
        if !phone.ignores_case {
            return Some("a second entry needs `ignores-case`".to_owned());
        }
        if storage.files.iter().all(|file| file.path != *path) {
            return Some(format!("the second entry of `{path}` has no file there"));
        }
        let (folder, own) = path.rsplit_once('/').map_or(("", path.as_str()), |(folder, own)| (folder, own));
        if !plain_name(name) || own == name || own.to_lowercase() != name.to_lowercase() {
            return Some(format!("`{name}` is not another case of the name of `{path}`"));
        }
        let beside = if folder.is_empty() { name.clone() } else { format!("{folder}/{name}") };
        if !taken.insert(beside) {
            return Some(format!("`{name}` beside `{path}` is taken"));
        }
    }
    None
}

/// How many of the checks an expectation says; `folder` and `absent` say something only when `true`.
fn said(expected: &PhoneExpected) -> Option<usize> {
    if expected.folder == Some(false) || expected.absent == Some(false) {
        return None;
    }
    let said = [expected.size.is_some(), expected.text.is_some(), expected.folder.is_some(), expected.absent.is_some()];
    Some(said.into_iter().filter(|said| *said).count())
}
