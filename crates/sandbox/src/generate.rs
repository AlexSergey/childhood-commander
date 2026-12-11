//! The generator: writes a case file into a folder, a fresh sandbox or the top-up of one it made before. It never
//! removes, never overwrites and never writes through a link.

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use commander_core::{SANDBOX_MARKER, SANDBOX_MARKER_LIMIT, SandboxMarker, Timestamp};

use crate::careful_fs::{Content, Made, lock, make_fifo, make_folders, make_link, set_mode, set_time, write_file};
use crate::case_file::{Case, CaseFile, hex_bytes};
use crate::case_path::{HOME, TRASH, moment};
use crate::checklist::checklist;

const EXPECTED: &str = "EXPECTED.md";

/// What a run of the generator did; every path is relative to the sandbox's folder.
#[derive(Debug, PartialEq, Eq)]
pub struct Generated {
    /// The folder was empty or missing.
    pub fresh: bool,
    /// What was made, in the order written.
    pub written: Vec<PathBuf>,
    /// What was already there and was left as it was (a changed `EXPECTED.md` included).
    pub kept: Vec<PathBuf>,
}

/// Why nothing, or no more, was written.
#[derive(Debug, thiserror::Error)]
pub enum GenerateError {
    /// A folder that is not empty and holds no marker of ours.
    #[error("{folder} is not empty and holds no sandbox marker; nothing was written")]
    NotASandbox {
        /// The folder.
        folder: PathBuf,
    },
    /// The marker does not parse.
    #[error("the marker of {folder} is damaged: {error}")]
    Marker {
        /// The folder.
        folder: PathBuf,
        /// What is wrong with it.
        error: commander_core::MarkerError,
    },
    /// A sandbox made from other case files only.
    #[error("{folder} was made from {features:?}, not `{feature}`")]
    OtherFeature {
        /// The folder.
        folder: PathBuf,
        /// The feature asked for.
        feature: String,
        /// The features the marker names.
        features: Vec<String>,
    },
    /// A link on the way.
    #[error("{path} is a link; nothing is written through it")]
    ThroughLink {
        /// The link.
        path: PathBuf,
    },
    /// A file where a folder goes.
    #[error("{path} is in the way: it is not a folder")]
    NotAFolder {
        /// The entry in the way.
        path: PathBuf,
    },
    /// Any other failure of the disk.
    #[error("cannot write {path}: {source}")]
    Write {
        /// What was written.
        path: PathBuf,
        /// The reason.
        source: io::Error,
    },
}

/// Writes `case_file` into `folder`: makes a new sandbox or tops up one it made before. Never removes, never
/// overwrites, never writes through a link.
pub fn generate(case_file: &CaseFile, folder: &Path, now: Timestamp) -> Result<Generated, GenerateError> {
    let (root, fresh) = open_folder(folder)?;
    let now = if fresh { now } else { marker_now(&root, &case_file.feature)? };
    let mut run = Run { root, written: Vec::new(), kept: Vec::new(), links: Vec::new() };

    if fresh {
        let marker = SandboxMarker::new(now, [case_file.feature.clone()])
            .map_err(|error| GenerateError::Marker { folder: run.root.clone(), error })?;
        run.file(Path::new(SANDBOX_MARKER), Content::Text(&marker.render()))?;
    }
    run.folder(Path::new(HOME))?;
    run.folder(Path::new(TRASH))?;
    run.file(Path::new(EXPECTED), Content::Text(&checklist(case_file)))?;
    for case in &case_file.cases {
        run.case(case)?;
    }
    run.finish(case_file, now, fresh)
}

/// The sandbox's folder, canonical, made if missing, and whether it was fresh (missing or empty).
fn open_folder(folder: &Path) -> Result<(PathBuf, bool), GenerateError> {
    let mut existing = folder;
    let mut missing = Vec::new();
    loop {
        let probe = if existing.as_os_str().is_empty() { Path::new(".") } else { existing };
        match fs::symlink_metadata(probe) {
            Ok(meta) if meta.is_symlink() && existing == folder => {
                return Err(GenerateError::ThroughLink { path: folder.to_path_buf() });
            }
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(GenerateError::Write { path: probe.to_path_buf(), source }),
        }
        match (existing.file_name(), existing.parent()) {
            (Some(name), Some(parent)) => {
                missing.push(name.to_owned());
                existing = parent;
            }
            _ => return Err(GenerateError::NotAFolder { path: folder.to_path_buf() }),
        }
    }
    let probe = if existing.as_os_str().is_empty() { Path::new(".") } else { existing };
    let canonical =
        fs::canonicalize(probe).map_err(|source| GenerateError::Write { path: probe.to_path_buf(), source })?;
    if !canonical.is_dir() {
        return Err(GenerateError::NotAFolder { path: existing.to_path_buf() });
    }
    if missing.is_empty() {
        let mut entries =
            fs::read_dir(&canonical).map_err(|source| GenerateError::Write { path: canonical.clone(), source })?;
        let empty = entries.next().is_none();
        return Ok((canonical, empty));
    }
    let relative: PathBuf = missing.iter().rev().collect();
    make_folders(&canonical, &relative, &mut Vec::new())?;
    Ok((canonical.join(relative), true))
}

/// The marker's moment of a folder that is not empty, after the marker has been checked.
fn marker_now(root: &Path, feature: &str) -> Result<Timestamp, GenerateError> {
    let path = root.join(SANDBOX_MARKER);
    let not_a_sandbox = || GenerateError::NotASandbox { folder: root.to_path_buf() };
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(not_a_sandbox()),
        Err(source) => return Err(GenerateError::Write { path, source }),
    };
    if !meta.is_file() || meta.len() > SANDBOX_MARKER_LIMIT {
        return Err(not_a_sandbox());
    }
    let bytes = fs::read(&path).map_err(|source| GenerateError::Write { path, source })?;
    let text = String::from_utf8(bytes).map_err(|_| not_a_sandbox())?;
    let marker =
        SandboxMarker::parse(&text).map_err(|error| GenerateError::Marker { folder: root.to_path_buf(), error })?;
    if !marker.features().any(|name| name == feature) {
        return Err(GenerateError::OtherFeature {
            folder: root.to_path_buf(),
            feature: feature.to_owned(),
            features: marker.features().map(str::to_owned).collect(),
        });
    }
    Ok(marker.now())
}

/// One run: what has been written and kept so far, relative to `root`.
struct Run {
    root: PathBuf,
    written: Vec<PathBuf>,
    kept: Vec<PathBuf>,
    /// The written paths that are links or FIFOs; they get no time and no mode, and are never opened.
    links: Vec<PathBuf>,
}

impl Run {
    fn case(&mut self, case: &Case) -> Result<(), GenerateError> {
        for dir in &case.dirs {
            self.folder(Path::new(&dir.path))?;
        }
        for file in &case.files {
            let bytes = file.hex.as_deref().and_then(hex_bytes);
            let content = match (&file.text, file.size, &bytes) {
                (Some(text), ..) => Content::Text(text),
                (None, Some(size), _) => Content::Size(size),
                (None, None, Some(bytes)) => Content::Bytes(bytes),
                (None, None, None) => Content::Empty,
            };
            self.file(Path::new(&file.path), content)?;
        }
        for link in &case.links {
            self.parents(Path::new(&link.path))?;
            let made = make_link(&self.root.join(&link.path), &link.target)?;
            self.record(Path::new(&link.path), made, true);
        }
        for fifo in &case.fifos {
            self.parents(Path::new(&fifo.path))?;
            let made = make_fifo(&self.root.join(&fifo.path))?;
            self.record(Path::new(&fifo.path), made, true);
        }
        Ok(())
    }

    /// Makes a folder that the layout or the case file names; one already there is listed in `kept`.
    fn folder(&mut self, relative: &Path) -> Result<(), GenerateError> {
        let mut made = Vec::new();
        make_folders(&self.root, relative, &mut made)?;
        for (path, how) in made {
            let relative_path = self.relative(&path);
            if how == Made::Written || relative_path == relative {
                self.record(&relative_path, how, false);
            }
        }
        Ok(())
    }

    /// Makes the folders above `relative`; one already there is not listed.
    fn parents(&mut self, relative: &Path) -> Result<(), GenerateError> {
        let Some(parent) = relative.parent() else { return Ok(()) };
        let mut made = Vec::new();
        make_folders(&self.root, parent, &mut made)?;
        for (path, how) in made {
            if how == Made::Written {
                let relative_path = self.relative(&path);
                self.record(&relative_path, how, false);
            }
        }
        Ok(())
    }

    fn file(&mut self, relative: &Path, content: Content<'_>) -> Result<(), GenerateError> {
        self.parents(relative)?;
        let made = write_file(&self.root.join(relative), content)?;
        self.record(relative, made, false);
        Ok(())
    }

    fn relative(&self, path: &Path) -> PathBuf {
        path.strip_prefix(&self.root).unwrap_or(path).to_path_buf()
    }

    fn record(&mut self, relative: &Path, made: Made, link: bool) {
        match made {
            Made::Written => {
                self.written.push(relative.to_path_buf());
                if link {
                    self.links.push(relative.to_path_buf());
                }
            }
            Made::Kept => self.kept.push(relative.to_path_buf()),
        }
    }

    /// The times, then the modes, both deepest first; then the locks; then the report.
    fn finish(self, case_file: &CaseFile, now: Timestamp, fresh: bool) -> Result<Generated, GenerateError> {
        let mut specs: HashMap<&str, (Option<&str>, Option<u32>)> = HashMap::new();
        for case in &case_file.cases {
            for dir in &case.dirs {
                specs.insert(&dir.path, (dir.age.as_deref(), dir.mode));
            }
            for file in &case.files {
                specs.insert(&file.path, (file.age.as_deref(), file.mode));
            }
        }
        let spec_of = |path: &Path| path.to_str().and_then(|name| specs.get(name)).copied().unwrap_or((None, None));

        let mut deepest_first: Vec<&PathBuf> = self.written.iter().filter(|path| !self.links.contains(path)).collect();
        deepest_first.sort_by_key(|path| Reverse(path.components().count()));
        for path in &deepest_first {
            set_time(&self.root.join(path), moment(now, spec_of(path).0))?;
        }
        for path in &deepest_first {
            if let Some(mode) = spec_of(path).1 {
                set_mode(&self.root.join(path), mode)?;
            }
        }
        let locked = case_file.cases.iter().flat_map(|case| &case.files).filter(|file| file.locked == Some(true));
        for file in locked {
            if self.written.iter().any(|path| path == Path::new(&file.path)) {
                lock(&self.root.join(&file.path))?;
            }
        }
        Ok(Generated { fresh, written: self.written, kept: self.kept })
    }
}

#[cfg(test)]
mod tests;
