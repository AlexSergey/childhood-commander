//! What a run came to, as facts in words: two runs are compared fact by fact, and what differs is said exactly.

use std::collections::BTreeMap;
use std::fs::{self, Permissions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use commander_core::{
    ByteSize, OperationError, OperationProgress, OperationReport, Question, QuestionBody, QuestionId, QuestionView,
    Text, TextArg,
};

use crate::copying::flags;
use crate::support::{Ran, Sandbox};

/// A date from here on is the moment of the test: what a test gives a date is older.
const NOW: i64 = 1_750_000_000;

/// The longest text of a file that is said in full; of another one its length and its hash.
const SAID: usize = 32;

/// In words, and whole: what the words leave out is compared too.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fact {
    words: String,
    whole: String,
}

impl Fact {
    /// Words that leave nothing out.
    fn of(words: String) -> Fact {
        Fact { whole: words.clone(), words }
    }
}

/// What a run came to: how it ended, the last it told, each question, and each item of `home`; by the name of each.
pub(super) struct Facts(BTreeMap<String, Vec<Fact>>);

impl Facts {
    /// Every path said from `home`, which is `~`.
    pub(super) fn of(sandbox: &Sandbox, ran: &Ran, questions: &[Question]) -> Facts {
        let home = sandbox.home("");
        let mut all = BTreeMap::new();
        all.insert("end".to_owned(), ended(&ran.result));
        if ran.result.is_ok() {
            all.insert("last told".to_owned(), ran.progress.last().map(told).unwrap_or_default());
        }
        for (number, question) in questions.iter().enumerate() {
            all.insert(format!("question {number}"), asked(question.view(QuestionId::new(1))));
        }
        for path in all_below(&home) {
            all.insert(path.to_string_lossy().into_owned(), item(&path));
        }
        let root = home.to_string_lossy().into_owned();
        let said = |text: &str| text.replace(&root, "~");
        let fact = |Fact { words, whole }: &Fact| Fact { words: said(words), whole: said(whole) };
        Facts(all.iter().map(|(name, facts)| (said(name), facts.iter().map(fact).collect())).collect())
    }

    /// How the run ended, with its report, in one line.
    pub(super) fn end(&self) -> String {
        in_words(&self.0["end"])
    }

    /// Each fact of this run that `other` has not (`-`) and each that it has instead (`+`).
    pub(super) fn unlike(&self, other: &Facts) -> Vec<String> {
        let mut unlike = Vec::new();
        let names = self.0.keys().chain(other.0.keys().filter(|name| !self.0.contains_key(*name)));
        for name in names {
            let (ours, theirs) = match (self.0.get(name), other.0.get(name)) {
                (Some(ours), Some(theirs)) => (only_in(ours, theirs), only_in(theirs, ours)),
                (ours, theirs) => (ours.map(|facts| in_words(facts)), theirs.map(|facts| in_words(facts))),
            };
            unlike.extend(ours.map(|words| format!("- {name}: {words}")));
            unlike.extend(theirs.map(|words| format!("+ {name}: {words}")));
        }
        unlike
    }
}

fn in_words(facts: &[Fact]) -> String {
    facts.iter().map(|fact| fact.words.as_str()).collect::<Vec<_>>().join(", ")
}

/// The facts of `one` that `other` lacks; `None` when it has them all.
fn only_in(one: &[Fact], other: &[Fact]) -> Option<String> {
    let only: Vec<Fact> = one.iter().filter(|fact| !other.contains(fact)).cloned().collect();
    // The same facts in another order are not the same.
    let moved = || one != other && other.iter().all(|fact| one.contains(fact));
    if only.is_empty() { moved().then(|| "in another order".to_owned()) } else { Some(in_words(&only)) }
}

/// The key without `core.` and the arguments.
fn text(text: &Text) -> String {
    let key = text.key().as_str().trim_start_matches("core.");
    let args = text.args().values().map(|arg| match arg {
        TextArg::Text(words) | TextArg::Path(words) => words.clone(),
        other => format!("{other:?}"),
    });
    [key.to_owned()].into_iter().chain(args).collect::<Vec<_>>().join(" ")
}

fn ended(result: &Result<OperationReport, OperationError>) -> Vec<Fact> {
    let of = |how: String, report: Option<&OperationReport>| {
        [vec![Fact::of(how)], report.map(reported).unwrap_or_default()].concat()
    };
    match result {
        Ok(report) => of("done".to_owned(), Some(report)),
        Err(OperationError::Cancelled { report }) => of("cancelled".to_owned(), Some(report)),
        Err(OperationError::Failed { reason, report }) => of(format!("failed {}", text(reason)), Some(report)),
        Err(OperationError::Refused { reason }) => of(format!("refused {}", text(reason)), None),
        Err(other) => of(format!("{other:?}"), None),
    }
}

fn reported(report: &OperationReport) -> Vec<Fact> {
    let OperationReport {
        items_done,
        bytes_done,
        lines,
        failed_again: _,
        partly,
        dry_run,
        land_on,
        written_to,
        done,
        kept_both,
        moved_inside,
    } = report;
    let mut facts = vec![format!("{items_done} items"), format!("{} bytes", bytes_done.get())];
    facts.extend(lines.iter().map(|line| format!("{:?} {}", line.kind, text(&line.text))));
    facts.extend(written_to.iter().map(|folder| format!("written to {}", folder.display())));
    let mut facts: Vec<Fact> = facts.into_iter().map(Fact::of).collect();
    if !done.is_empty() {
        let names = done.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        facts.push(Fact::of(format!("whole {names}")));
    }
    if !kept_both.is_empty() {
        let names = kept_both.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        facts.push(Fact::of(format!("kept beside {names}")));
    }
    if !moved_inside.is_empty() {
        let names = moved_inside.iter().map(|path| path.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        facts.push(Fact::of(format!("moved inside {names}")));
    }
    if *partly {
        facts.push(Fact::of("partly".to_owned()));
    }
    if *dry_run || land_on.is_some() {
        facts.push(Fact::of(format!("dry run {dry_run}, lands on {land_on:?}")));
    }
    facts
}

fn told(last: &OperationProgress) -> Vec<Fact> {
    let OperationProgress {
        phase,
        items_done,
        items_total,
        bytes_done,
        bytes_total,
        current,
        seconds_left,
        written_to,
    } = last;
    let total = |total: Option<u64>| total.map_or_else(|| "unknown".to_owned(), |total| total.to_string());
    vec![
        Fact::of(format!(
            "{phase:?} {current:?} {seconds_left:?}{}",
            if written_to.is_some() { ", a typed folder" } else { "" }
        )),
        Fact::of(format!("{items_done} of {} items", total(*items_total))),
        Fact::of(format!("{} of {} bytes", bytes_done.get(), total(bytes_total.map(ByteSize::get)))),
    ]
}

/// A question taken apart, every part of it in one fact.
fn asked(view: QuestionView) -> Vec<Fact> {
    let QuestionView { id: _, body, title, message, danger, answers, cancel, default, for_all, fields, problems } =
        view;
    let frame = format!("{title:?} {message:?} {danger:?} {cancel:?} {for_all:?}");
    let mut facts = vec![Fact { words: text(&title), whole: frame }, Fact::of(format!("default {default:?}"))];
    match body {
        QuestionBody::Transfer { transfer, count, size, names, more, refused, more_refused, notes } => {
            let whole = format!("{transfer:?} {count} {size:?} {names:?} {more:?} {more_refused:?}");
            facts.push(Fact { words: format!("{transfer:?} {count}"), whole });
            let refusal =
                |view: &commander_core::RefusedView| Fact::of(format!("not {}: {}", view.name, text(&view.reason)));
            facts.extend(refused.iter().map(refusal));
            facts.extend(notes.iter().map(|note| Fact::of(format!("note {}", text(note)))));
        }
        QuestionBody::Conflict { existing, incoming, newer } => {
            for (which, item) in [("existing", existing), ("incoming", incoming)] {
                let secs = item.modified.map(commander_core::Timestamp::secs);
                // The two runs may fall into two seconds.
                assert!(secs.is_none_or(|secs| secs < NOW.unsigned_abs()), "{} has no date of the row's", item.name);
                let date = secs.map_or_else(|| "unknown".to_owned(), |secs| secs.to_string());
                facts.push(Fact::of(format!("{which} date {date}")));
                facts.push(Fact::of(format!("{which} {} {:?} {:?}", item.name, item.kind, item.size)));
            }
            facts.push(Fact::of(format!("newer {newer:?}")));
        }
        QuestionBody::Error { item, reason } => {
            facts.extend([Fact::of(format!("of {item}")), Fact::of(text(&reason))]);
        }
        other => facts.push(Fact::of(format!("{other:?}"))),
    }
    let answer = |answer: &commander_core::Answer| Fact {
        words: format!("answer {:?}", answer.key),
        whole: format!("{answer:?}"),
    };
    facts.extend(answers.iter().map(answer));
    facts.extend(fields.iter().map(|field| Fact { words: field.id.as_str().to_owned(), whole: format!("{field:?}") }));
    let problem =
        |problem: &commander_core::FieldProblem| format!("under {}: {}", problem.field.as_str(), text(&problem.text));
    facts.extend(problems.iter().map(|one| Fact::of(problem(one))));
    facts
}

/// Everything below `folder`, itself too.
fn all_below(folder: &Path) -> Vec<PathBuf> {
    let mut all = vec![folder.to_path_buf()];
    let mut next = 0;
    while let Some(path) = all.get(next).cloned() {
        next += 1;
        if fs::symlink_metadata(&path).unwrap().is_dir() {
            all.extend(fs::read_dir(&path).unwrap().map(|entry| entry.unwrap().path()));
        }
    }
    all
}

/// What is at `path`: its kind with its content, its permissions, its date, and whether it is locked.
fn item(path: &Path) -> Vec<Fact> {
    let metadata = fs::symlink_metadata(path).unwrap();
    let mode = metadata.permissions().mode() & 0o7777;
    let mut facts = vec![if metadata.is_symlink() {
        Fact::of(format!("link to {}", fs::read_link(path).unwrap().display()))
    } else if metadata.is_dir() {
        Fact::of("folder".to_owned())
    } else if metadata.is_file() {
        if mode & 0o400 == 0 {
            // Its permissions are known already.
            fs::set_permissions(path, Permissions::from_mode(0o600)).unwrap();
        }
        Fact::of(content(&fs::read(path).unwrap()))
    } else {
        Fact::of("special".to_owned())
    }];
    facts.push(Fact::of(format!("mode {mode:o}")));
    facts.push(Fact::of(match metadata.mtime() {
        NOW.. => "date now".to_owned(),
        secs => format!("date {secs}.{:09}", metadata.mtime_nsec()),
    }));
    if metadata.is_file() && flags(path) & commander_macos::UF_IMMUTABLE != 0 {
        facts.push(Fact::of("locked".to_owned()));
    }
    facts
}

fn content(bytes: &[u8]) -> String {
    if bytes.len() <= SAID {
        return format!("file {:?}", String::from_utf8_lossy(bytes));
    }
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("file of {} bytes {:x}", bytes.len(), hasher.finish())
}
