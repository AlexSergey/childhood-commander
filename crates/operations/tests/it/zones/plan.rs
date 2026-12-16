//! The plan of a copy between two zones and its question: what is refused before it, what it lists, and the destination
//! typed in it. Nothing is written, on either side.

use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use commander_core::{
    AnswerKey, ByteSize, CancelToken, EntryKind, FieldAnswer, FieldId, FieldValue, LeftOut, LimitProblem, LineKind,
    NewFile, OPERATION_REFUSED_DEVELOPMENT, OPERATION_REFUSED_INTO_ITSELF, OPERATION_REFUSED_NOT_PLAIN,
    OPERATION_REFUSED_READ_ONLY, OPERATION_REFUSED_READ_ONLY_ZONE, OPERATION_REFUSED_SAME_FOLDER, OPERATION_ZONE_GONE,
    Operation, OperationError, OperationReport, Phase, Placing, Question, REPORT_FAILED_SPECIAL, REPORT_REFUSED_LINK,
    RefusedView, ReportLine, SourceError, Text, TextArg, Transfer, TransferFacts, VolumeFacts, WriteFailure, ZoneError,
    ZoneFacts, ZoneFiles, ZoneItem, conflicts_note, core_text, no_room, space_note, transfer_fields, transfer_question,
    zone_note,
};
use commander_testing::{
    MemoryNode, MemoryZoneFiles, Node, ScriptedQuestions, ScriptedReply, ZoneCall, ZoneCallKind, apfs_volume,
};

use super::doubled_folder::refusal;
use super::support::{
    SERVER_NAME, Sides, copy_of, copy_to_server, fat, file, key_of, mac, missing, on_phone, problems, renaming, server,
    sides, the_phone, the_server, typed, volume,
};

const KIB: &[u8] = &[7; 1024];

/// `/DCIM/a.jpg` of 3 bytes, `/DCIM/Camera/b.jpg` of 1024 and `/DCIM/Camera/empty.jpg`.
fn pictures() -> MemoryZoneFiles {
    MemoryZoneFiles::new(&[("/DCIM/a.jpg", b"abc"), ("/DCIM/Camera/b.jpg", KIB), ("/DCIM/Camera/empty.jpg", b"")])
}

fn no_replies() -> ScriptedQuestions {
    ScriptedQuestions::new(Vec::new())
}

fn cancel() -> ScriptedReply {
    ScriptedReply::key(AnswerKey::Cancel)
}

/// The transfer question answered with `destination` typed and the verify on.
fn typed_and_verified(destination: &str) -> ScriptedReply {
    let ScriptedReply::Answer { answer, for_all, mut values } = typed(destination) else { unreachable!() };
    values.push(FieldAnswer { field: FieldId::new("verify").unwrap(), value: FieldValue::Check(true) });
    ScriptedReply::Answer { answer, for_all, values }
}

fn refused<T>(reason: Text) -> Result<T, OperationError> {
    Err(OperationError::Refused { reason })
}

fn failed<T>(reason: Text) -> Result<T, OperationError> {
    Err(OperationError::Failed { reason, report: Box::default() })
}

fn cancelled<T>() -> Result<T, OperationError> {
    Err(OperationError::Cancelled { report: OperationReport::default() })
}

fn named(key: commander_core::CoreKey, name: &str) -> Text {
    core_text(key).with("name", TextArg::Text(name.to_owned()))
}

fn view(name: &str, reason: Text) -> RefusedView {
    RefusedView { name: name.to_owned(), reason, left_out: LeftOut::Refused }
}

fn limit(name: &str, problem: &LimitProblem) -> RefusedView {
    view(name, problem.text(name))
}

/// The question of a copy of `names` with `bytes` in all, `shown` as its destination.
fn question(names: &[&str], bytes: u64, shown: &Path, facts: TransferFacts) -> Question {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let fields = transfer_fields(&shown.to_string_lossy());
    let count = names.len() as u64;
    transfer_question(Transfer::Copy, count, Some(ByteSize::new(bytes)), names, fields, facts).unwrap()
}

/// What `operation` ends with, refused before any question; neither side changed.
#[track_caller]
fn refused_unasked(sides: &Sides, operation: &Operation) -> Result<OperationReport, OperationError> {
    let questions = no_replies();
    let ran = sides.run(operation, &questions);
    assert_eq!(questions.questions(), []);
    sides.nothing_changed();
    ran.result
}

/// The questions of `operation`, answered with `replies`, then cancelled; neither side changed.
#[track_caller]
fn asked(sides: &Sides, operation: &Operation, replies: Vec<ScriptedReply>) -> Vec<Question> {
    let questions = ScriptedQuestions::new(replies);
    assert_eq!(sides.run(operation, &questions).result, cancelled());
    sides.nothing_changed();
    questions.questions()
}

/// A phone that says of some folders what can not be: the closure gives what is in a folder, `None` for what is there.
pub(super) struct Says<F>(pub(super) Arc<MemoryZoneFiles>, pub(super) F);

/// `/DCIM/loop` holds itself. A plan that does not see the circle ends here all the same, and its test fails.
pub(super) fn holding_itself(folder: &ZoneItem) -> Option<Vec<ZoneItem>> {
    const DEPTH: usize = 40;
    let name = OsStr::new("loop");
    let inside = || ZoneItem { path: folder.path.join(name), ..folder.clone() };
    let is_deep = folder.path.components().count() > DEPTH;
    (folder.path.file_name() == Some(name)).then(|| if is_deep { Vec::new() } else { vec![inside()] })
}

/// `/DCIM/Camera` gives its file as one of `/DCIM`.
fn misplacing(folder: &ZoneItem) -> Option<Vec<ZoneItem>> {
    let misplaced = || ZoneItem { path: "/DCIM/b.jpg".into(), kind: EntryKind::File, ..folder.clone() };
    (folder.path == Path::new("/DCIM/Camera")).then(|| vec![misplaced()])
}

fn unsupported<T>() -> Result<T, ZoneError> {
    Err(ZoneError::Unsupported)
}

impl<F: Fn(&ZoneItem) -> Option<Vec<ZoneItem>> + Send + Sync> ZoneFiles for Says<F> {
    fn facts(&self) -> Result<ZoneFacts, ZoneError> {
        self.0.facts()
    }

    fn look(&self, path: &Path, cancel: &CancelToken) -> Result<Option<ZoneItem>, ZoneError> {
        self.0.look(path, cancel)
    }

    fn children(&self, folder: &ZoneItem, cancel: &CancelToken) -> Result<Vec<ZoneItem>, ZoneError> {
        (self.1)(folder).map_or_else(|| self.0.children(folder, cancel), Ok)
    }

    fn open<'a>(&'a self, _: &ZoneItem, _: &'a CancelToken) -> Result<Box<dyn Read + Send + 'a>, ZoneError> {
        unsupported()
    }

    fn write_new(
        &self,
        _: &Path,
        _: &NewFile,
        _: &mut dyn Read,
        _: &CancelToken,
        _: &mut dyn FnMut(u64),
    ) -> Result<ZoneItem, WriteFailure> {
        Err(WriteFailure { error: ZoneError::Unsupported, left: commander_core::Leftover::Nothing })
    }

    fn make_folder(&self, _: &Path) -> Result<ZoneItem, ZoneError> {
        unsupported()
    }

    fn rename(&self, _: &ZoneItem, _: &OsStr) -> Result<ZoneItem, ZoneError> {
        unsupported()
    }

    fn move_to(&self, _: &ZoneItem, _: &ZoneItem) -> Result<ZoneItem, ZoneError> {
        unsupported()
    }

    fn remove(&self, _: &ZoneItem) -> Result<(), ZoneError> {
        unsupported()
    }
}

mod negative {
    use super::*;

    #[test]
    fn a_copy_that_cannot_fit_is_refused_before_anything_is_written() {
        let full = VolumeFacts { free: Some(ByteSize::new(2)), ..apfs_volume(1) };
        let sides = sides(&[Node::Folder("dst")], pictures()).on_volume("dst", full);

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"));

        let reason = no_room(ByteSize::new(3), Some(ByteSize::new(2))).unwrap();
        assert_eq!(ended, Err(OperationError::Refused { reason }));
    }

    #[test]
    fn a_missing_source_is_refused() {
        let sides = sides(&[Node::Folder("dst")], pictures());

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM/a.jpg", "/DCIM/gone.jpg"], "dst"));

        assert_eq!(ended, refused(missing("/DCIM/gone.jpg")));
    }

    #[test]
    fn a_missing_destination_and_one_that_is_no_folder_are_refused() {
        let sides = sides(&[Node::File("file", 1)], pictures());

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM/a.jpg"], "nowhere"));
        assert_eq!(ended, refused(missing(&sides.sandbox.home("nowhere").to_string_lossy())));

        let Err(OperationError::Refused { reason }) = refused_unasked(&sides, &sides.copy(&["/DCIM/a.jpg"], "file"))
        else {
            unreachable!("a file is no destination")
        };
        assert_eq!(reason.key().as_str(), "core.operation.refused.unreadable");
    }

    #[test]
    fn a_read_only_volume_is_refused_before_the_question() {
        let facts = VolumeFacts { read_only: true, ..apfs_volume(2) };
        let sides = sides(&[Node::Folder("dst")], pictures()).on_volume("dst", facts);

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"));

        assert_eq!(ended, refused(core_text(OPERATION_REFUSED_READ_ONLY)));
        // Nor was the phone asked for anything.
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn a_read_only_zone_off_the_disk_is_refused_by_its_name() {
        let zone = Arc::new(renaming(&[]).with_facts(|facts| facts.read_only = true));
        let sides = sides(&[], pictures()).with_server(&zone);

        let ended = refused_unasked(&sides, &copy_to_server(&["/DCIM/a.jpg"]));

        let name = TextArg::Text(SERVER_NAME.to_owned());
        let by = |name| refused(core_text(OPERATION_REFUSED_READ_ONLY_ZONE).with("zone", name));
        assert_eq!(ended, by(name));
        assert_eq!(zone.acts(), []);
        zone.assert_kept();

        // Nor a phone, from the Mac.
        let phone = pictures().with_facts(|facts| facts.read_only = true);
        let sides = super::super::support::sides(&[Node::File("b.txt", 1)], phone);
        let ended = refused_unasked(&sides, &copy_of(vec![sides.sandbox.at("b.txt")], on_phone("/DCIM")));
        assert_eq!(ended, by(TextArg::Text(super::super::support::PHONE_NAME.to_owned())));
    }

    #[test]
    fn a_folder_that_holds_itself_ends_the_plan() {
        let sides = sides(&[Node::Folder("dst")], pictures().with_node("/DCIM/loop", MemoryNode::Folder));
        let files = Says(Arc::clone(&sides.phone), holding_itself);
        let sides = sides.through(Arc::new(files));

        for item in ["/DCIM/loop", "/DCIM"] {
            let ended = refused_unasked(&sides, &sides.copy(&[item], "dst"));

            let malformed = ZoneError::Failed { kind: "malformed".to_owned() };
            assert_eq!(ended, refused(malformed.text("loop", "any")), "{item}");
        }
    }

    #[test]
    fn an_entry_that_lies_elsewhere_than_in_its_folder_ends_the_plan() {
        let sides = sides(&[Node::Folder("dst")], pictures());
        let files = Says(Arc::clone(&sides.phone), misplacing);
        let sides = sides.through(Arc::new(files));

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM"], "dst"));

        let malformed = ZoneError::Failed { kind: "malformed".to_owned() };
        assert_eq!(ended, refused(malformed.text("b.jpg", "any")));
    }

    #[test]
    fn a_bad_second_item_is_refused_before_the_first_is_walked() {
        let missing_one = sides(&[Node::Folder("dst")], pictures());
        let ended = refused_unasked(&missing_one, &missing_one.copy(&["/DCIM", "/gone.jpg"], "dst"));
        assert_eq!(ended, refused(missing("/gone.jpg")));

        let phone = pictures().with_node("/big/x.jpg", file(b"1")).with_facts(|facts| facts.placing = Placing::Swap);
        let into_itself = sides(&[], phone);
        let operation = copy_of(vec![on_phone("/big"), on_phone("/DCIM")], on_phone("/DCIM/Camera"));
        assert_eq!(refused_unasked(&into_itself, &operation), refused(named(OPERATION_REFUSED_INTO_ITSELF, "DCIM")));

        for sides in [missing_one, into_itself] {
            assert!(sides.phone.calls().iter().all(|call| !matches!(call, ZoneCall::Children(_))));
        }
    }

    #[test]
    fn a_destination_lost_while_its_targets_are_looked_at_ends_the_run() {
        // Its own look, then the target's.
        let server = Arc::new(server(&[]).unplugged_at(ZoneCallKind::Look, 2));
        let sides = sides(&[], pictures()).with_server(&server);

        let ended = refused_unasked(&sides, &copy_to_server(&["/DCIM/a.jpg"]));

        assert_eq!(ended, failed(core_text(OPERATION_ZONE_GONE)));
        assert_eq!(server.acts(), []);
        server.assert_kept();
    }

    #[test]
    fn what_cannot_be_looked_at_is_not_counted_as_a_conflict() {
        struct Closed(PathBuf);
        impl Drop for Closed {
            fn drop(&mut self) {
                fs::set_permissions(&self.0, Permissions::from_mode(0o755)).unwrap();
            }
        }
        let sides = sides(&[Node::File("dst/DCIM/a.jpg", 1)], pictures());
        let questions = ScriptedQuestions::new(vec![cancel()]);
        let closed = Closed(sides.sandbox.home("dst/DCIM"));
        fs::set_permissions(&closed.0, Permissions::from_mode(0o000)).unwrap();

        let ended = sides.run(&sides.copy(&["/DCIM"], "dst"), &questions).result;

        drop(closed);
        assert_eq!(ended, cancelled());
        let shown = question(&["DCIM"], 1027, &sides.sandbox.home("dst"), TransferFacts::default());
        assert_eq!(questions.questions(), [shown]);
        sides.nothing_changed();
    }

    #[test]
    fn a_typed_path_on_the_disk_never_climbs_out_of_what_is_no_folder() {
        // For the system `link/..` is the folder that holds `far/away`, not the one that holds the link.
        let nodes = [Node::Folder("dst/sub"), Node::Folder("far/away"), Node::File("file", 1)];
        let sides = sides(&nodes, pictures());
        symlink(sides.sandbox.home("far/away"), sides.sandbox.home("link")).unwrap();
        let typed_one = |path: &str| typed(&sides.sandbox.home(path).to_string_lossy());
        let replies = ["link/../dst", "nowhere/../dst", "file/../dst", "dst/sub/../../link"].map(typed_one);
        let questions = ScriptedQuestions::new([replies.to_vec(), vec![typed_one("dst/sub/.."), cancel()]].concat());

        let ended = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result;

        assert_eq!(ended, cancelled());
        let asked = questions.questions();
        let under = |key: &str| vec![format!("destination: core.operation.refused.{key}")];
        let said: Vec<_> = asked.iter().map(problems).collect();
        let not_plain = || under("not-plain");
        assert_eq!(said[1..5], [not_plain(), not_plain(), not_plain(), under("through-link")]);
        assert_eq!(asked[5], asked[0], "a real folder is climbed out of by the words");
        sides.the_phone_is_untouched();
    }

    #[test]
    fn neither_of_two_entries_of_one_folder_is_a_destination() {
        let placing_at_once = |phone: MemoryZoneFiles| phone.with_facts(|facts| facts.placing = Placing::Swap);
        let second =
            placing_at_once(pictures().with_node("/DCIM/sub", MemoryNode::Folder)).with_second_entry("/DCIM", "dcim");
        let twin = placing_at_once(pictures().with_twin("/DCIM", "DCIM (2)", MemoryNode::Folder))
            .with_node("/DCIM (2)/sub", MemoryNode::Folder);

        for (phone, other) in [(second, "/dcim"), (twin, "/DCIM (2)")] {
            let sides = sides(&[], phone);
            let copy = |item: &str, to: &str| copy_of(vec![on_phone(item)], on_phone(to));
            let doubled = refused(refusal(other.trim_start_matches('/'), "DCIM"));
            for (item, to) in [("/DCIM/a.jpg", other), ("/DCIM", other), ("/DCIM", &format!("{other}/sub"))] {
                assert_eq!(refused_unasked(&sides, &copy(item, to)), doubled, "{item} {to}");
            }
        }
    }

    #[test]
    fn a_folder_of_the_disk_is_one_place_in_every_case_of_its_name() {
        // The ids of the disk, the tests' own volume ignoring case; the two zones are one disk.
        let sides = sides(&[Node::File("Src/a.txt", 1), Node::Folder("Src/inner")], pictures());
        let mut to = sides.sandbox.at("src");
        to.zone = volume();

        let ended = refused_unasked(&sides, &copy_of(vec![sides.sandbox.at("Src/a.txt")], to));
        assert_eq!(ended, refused(core_text(OPERATION_REFUSED_SAME_FOLDER)));

        let inner = copy_of(vec![sides.sandbox.at("Src")], sides.sandbox.at("src/inner"));
        assert_eq!(refused_unasked(&sides, &inner), refused(named(OPERATION_REFUSED_INTO_ITSELF, "Src")));
    }

    #[test]
    fn a_name_the_disk_refuses_is_listed() {
        let phone = pictures().with_node("/DCIM/Camera/12:30.jpg", file(b"1")).with_node("/DCIM/b?/c.jpg", file(b"2"));
        let sides = sides(&[Node::Folder("fat")], phone).on_volume("fat", fat());

        let asked = asked(&sides, &sides.copy(&["/DCIM"], "fat"), vec![cancel()]);

        // What is in a folder that is left out is left out with it, without a line.
        let refused = vec![
            limit("12:30.jpg", &LimitProblem::InvalidCharacter { character: ':' }),
            limit("b?", &LimitProblem::InvalidCharacter { character: '?' }),
        ];
        let facts = TransferFacts { refused, notes: Vec::new() };
        assert_eq!(asked, [question(&["DCIM"], 1027, &sides.sandbox.home("fat"), facts)]);
    }

    #[test]
    fn two_names_that_differ_in_case_clash() {
        let phone = pictures().with_node("/DCIM/A.jpg", file(b"12")).with_node("/DCIM/CAMERA/b.jpg", file(b"3"));
        let sides = sides(&[Node::Folder("dst")], phone);

        let asked = asked(&sides, &sides.copy(&["/DCIM"], "dst"), vec![cancel()]);

        let clash = |name: &str, with: &str| limit(name, &LimitProblem::CaseClash { with: with.to_owned() });
        let facts = TransferFacts { refused: vec![clash("Camera", "CAMERA"), clash("a.jpg", "A.jpg")], notes: vec![] };
        assert_eq!(asked, [question(&["DCIM"], 3, &sides.sandbox.home("dst"), facts)]);
    }

    #[test]
    fn cancel_on_the_question_changes_nothing() {
        let sides = sides(&[Node::Folder("dst")], pictures());

        let asked = asked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"), vec![cancel()]);

        assert_eq!(asked.len(), 1);
        assert_eq!(sides.phone.reads().len(), 0);
    }

    #[test]
    fn a_cancel_stops_the_walk() {
        let sides = sides(&[Node::Folder("dst")], pictures());
        let questions = no_replies();

        // Told: the plan, the item, then each entry as it is walked: `DCIM`, `Camera` and its first file. At a file
        // the zone is asked nothing that would see the token.
        let ran = sides.run_cancelled_at(4, &sides.copy(&["/DCIM"], "dst"), &questions);

        assert_eq!(ran.result, cancelled());
        assert_eq!(ran.progress.last().unwrap().current.as_deref(), Some("b.jpg"));
        assert!(ran.progress.iter().all(|progress| progress.phase == Phase::Planning));
        assert_eq!(questions.questions(), []);
        sides.nothing_changed();
    }

    #[test]
    fn a_gone_zone_is_refused() {
        let gone = || refused(core_text(OPERATION_ZONE_GONE));
        let without_files = sides(&[Node::Folder("dst")], pictures()).without_the_phone();
        assert_eq!(refused_unasked(&without_files, &without_files.copy(&["/DCIM/a.jpg"], "dst")), gone());

        for zone in [the_phone(), mac()] {
            let unknown = sides(&[Node::Folder("dst")], pictures()).without_the_place(zone);
            assert_eq!(refused_unasked(&unknown, &unknown.copy(&["/DCIM/a.jpg"], "dst")), gone(), "{zone:?}");
        }
    }

    #[test]
    fn a_phone_lost_in_the_plan_ends_the_run_with_its_words() {
        let source = |error: SourceError| Text::new(error.text());
        for (error, words) in [
            (ZoneError::Gone, core_text(OPERATION_ZONE_GONE)),
            (ZoneError::Silent, source(SourceError::Silent)),
            (ZoneError::Busy, source(SourceError::Busy)),
            (ZoneError::Locked, source(SourceError::Locked)),
        ] {
            for kind in [ZoneCallKind::Look, ZoneCallKind::Children] {
                let sides = sides(&[Node::Folder("dst")], pictures().failing(kind, error.clone()));

                let ended = refused_unasked(&sides, &sides.copy(&["/DCIM"], "dst"));

                assert_eq!(ended, failed(words.clone()), "{error:?} at {kind:?}");
            }
        }
    }

    #[test]
    fn items_of_two_zones_are_not_plain() {
        let sides = sides(&[Node::File("b.txt", 1), Node::Folder("dst")], pictures());
        let items = vec![on_phone("/DCIM/a.jpg"), sides.sandbox.at("b.txt")];

        let ended = refused_unasked(&sides, &copy_of(items, sides.sandbox.at("dst")));

        let path = TextArg::Path(sides.sandbox.home("b.txt").to_string_lossy().into_owned());
        assert_eq!(ended, refused(core_text(OPERATION_REFUSED_NOT_PLAIN).with("path", path)));
        assert_eq!(sides.phone.calls(), []);
    }

    #[test]
    fn a_zone_this_build_does_not_change_is_refused_before_the_plan() {
        let phone = pictures().with_facts(|facts| facts.placing = Placing::Swap);
        let sides = sides(&[Node::File("b.txt", 1)], phone).read_only();

        let ended = refused_unasked(&sides, &copy_of(vec![sides.sandbox.at("b.txt")], on_phone("/DCIM")));

        let zone = TextArg::Text(super::super::support::PHONE_NAME.to_owned());
        assert_eq!(ended, refused(core_text(OPERATION_REFUSED_DEVELOPMENT).with("zone", zone)));
        assert_eq!(sides.phone.calls(), [], "it is asked nothing");
    }

    #[test]
    fn a_link_is_refused_and_its_target_never_read() {
        // Only the Mac has links: both sides are on the disk.
        let sides =
            sides(&[Node::File("src/ok.txt", 1), Node::File("other/big.bin", 9), Node::Folder("dst")], pictures());
        symlink(sides.sandbox.home("other"), sides.sandbox.home("src/link")).unwrap();
        sides.sandbox.tree.fifo("sandbox/home/src/pipe").unwrap();
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let operation = copy_of(vec![sides.sandbox.at("src")], sides.sandbox.at("dst"));
        assert_eq!(sides.run(&operation, &questions).result, cancelled());

        let link = named(REPORT_REFUSED_LINK, "link").with("zone", TextArg::Text("Mac".to_owned()));
        let refused = vec![view("link", link), view("pipe", named(REPORT_FAILED_SPECIAL, "pipe"))];
        let facts = TransferFacts { refused, notes: Vec::new() };
        assert_eq!(questions.questions(), [question(&["src"], 1, &sides.sandbox.home("dst"), facts)]);
        assert_eq!(fs::read_dir(sides.sandbox.home("dst")).unwrap().count(), 0);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_plan_that_keeps_nothing_is_done_with_its_refused_lines_and_asks_nothing() {
        let phone = pictures().with_node("/DCIM/12:30.jpg", file(b"1"));
        let sides = sides(&[Node::Folder("fat")], phone).on_volume("fat", fat());

        let ended = refused_unasked(&sides, &sides.copy(&["/DCIM/12:30.jpg"], "fat"));

        let text = limit("12:30.jpg", &LimitProblem::InvalidCharacter { character: ':' }).reason;
        let lines = vec![ReportLine { kind: LineKind::Refused, text }];
        assert_eq!(ended, Ok(OperationReport { lines, ..OperationReport::default() }));
    }

    #[test]
    fn a_typed_destination_outside_the_sandbox_is_asked_again_under_its_field() {
        let sides = sides(&[Node::Folder("dst"), Node::File("file", 1)], pictures());
        symlink(sides.sandbox.home("dst"), sides.sandbox.home("link")).unwrap();
        let home = |path: &str| sides.sandbox.home(path).to_string_lossy().into_owned();
        let outside = sides.sandbox.tree.root().to_string_lossy().into_owned();
        let replies = [&outside, &home("link"), &home("nowhere"), &home("file")];
        let mut replies: Vec<_> = replies.into_iter().map(|path| typed(path)).collect();
        replies.push(cancel());
        let questions = ScriptedQuestions::new(replies);

        let ended = sides.run(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions).result;

        assert_eq!(ended, cancelled());
        let said: Vec<_> = questions.questions().iter().map(problems).collect();
        let under = |key: &str| vec![format!("destination: {key}")];
        assert_eq!(
            said,
            [
                Vec::new(),
                under("core.operation.refused.outside-sandbox"),
                under("core.operation.refused.through-link"),
                under("core.field.problem.destination.missing"),
                under("core.field.problem.destination.not-a-folder"),
            ]
        );
        sides.the_phone_is_untouched();
    }
}

mod positive {
    use super::*;

    #[test]
    fn the_question_says_the_items_the_bytes_and_the_conflicts() {
        // Two folders are merged, also in another case of their name; only the file in both is a conflict.
        let nodes = [Node::File("dst/dcim/a.jpg", 1), Node::File("dst/b.jpg/x", 1)];
        let sides = sides(&nodes, pictures().with_node("/b.jpg", file(b"12")));
        let questions = ScriptedQuestions::new(vec![cancel()]);

        let ran = sides.run(&sides.copy(&["/DCIM", "/b.jpg"], "dst"), &questions);

        assert_eq!(ran.result, cancelled());
        let facts = TransferFacts { refused: Vec::new(), notes: vec![conflicts_note(2)] };
        assert_eq!(questions.questions(), [question(&["DCIM", "b.jpg"], 1029, &sides.sandbox.home("dst"), facts)]);
        let last = ran.progress.last().unwrap();
        assert_eq!((last.phase, last.items_total), (Phase::Confirming, Some(2)));
        assert_eq!(last.bytes_total, Some(ByteSize::new(1029)));
        let walked: Vec<_> = ran.progress.iter().filter_map(|progress| progress.current.as_deref()).collect();
        assert_eq!(walked, ["DCIM", "b.jpg", "DCIM", "Camera", "b.jpg", "empty.jpg", "a.jpg", "b.jpg"]);
        assert_eq!(sides.phone.reads().len(), 0);
        sides.nothing_changed();
    }

    #[test]
    fn a_relative_destination_is_below_the_proposed_one() {
        let sides = sides(&[Node::Folder("dst/sub")], pictures());

        let asked = asked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"), vec![typed("sub"), cancel()]);

        let shown = |path: &str| question(&["a.jpg"], 3, &sides.sandbox.home(path), TransferFacts::default());
        assert_eq!(asked, [shown("dst"), shown("dst/sub")]);
    }

    #[test]
    fn a_relative_destination_within_one_zone_is_below_the_sources_folder() {
        let sides = sides(
            &[Node::File("src/a.txt", 1), Node::Folder("src/x"), Node::Folder("src/sub"), Node::Folder("dst")],
            pictures(),
        );
        let operation = copy_of(vec![sides.sandbox.at("src/a.txt")], sides.sandbox.at("dst"));

        let asked = asked(&sides, &operation, vec![typed("./x/../sub"), cancel()]);

        let shown = |path: &str| question(&["a.txt"], 1, &sides.sandbox.home(path), TransferFacts::default());
        assert_eq!(asked, [shown("dst"), shown("src/sub")]);
    }

    #[test]
    fn a_typed_path_of_a_phone_is_resolved_by_its_words() {
        // It has no links, so no folder of the way is asked for.
        let server = Arc::new(server(&[]).with_node("/dst/sub", MemoryNode::Folder));
        let sides = sides(&[], pictures()).with_server(&server);
        let replies = vec![typed("/nowhere/../dst/./sub"), typed("/../dst"), cancel()];

        let asked = asked(&sides, &copy_to_server(&["/DCIM/a.jpg"]), replies);

        let facts = TransferFacts { notes: vec![zone_note(SERVER_NAME)], ..Default::default() };
        let shown = |path: &str| question(&["a.jpg"], 3, Path::new(path), facts.clone());
        assert_eq!(asked, [shown("/dst"), shown("/dst/sub"), shown("/dst")]);
        let looked = |path: &str| server.calls().contains(&ZoneCall::Look(path.into()));
        assert!(looked("/dst/sub") && !looked("/nowhere"));
        assert_eq!(server.acts(), []);
    }

    #[test]
    fn each_side_of_a_run_is_asked_for_its_files_once() {
        let server = Arc::new(server(&[("/dst/a.jpg", b"old")]).with_node("/dst/sub", MemoryNode::Folder));
        let sides = sides(&[], pictures()).with_server(&server);
        // Another folder is typed, then the first one again, then two files are copied, one over another, and read back.
        let confirmed = typed_and_verified("/dst");
        let replies = vec![typed("/dst/sub"), confirmed.clone(), confirmed, ScriptedReply::key(AnswerKey::Replace)];
        let questions = ScriptedQuestions::new(replies);

        let report = sides.run(&copy_to_server(&["/DCIM/a.jpg", "/DCIM/Camera"]), &questions).result.unwrap();

        assert_eq!((report.items_done, report.lines), (2, Vec::new()));
        assert_eq!(questions.questions().len(), 4);
        assert_eq!(sides.files_asked_for(), [key_of(the_phone()), key_of(the_server())]);
        sides.the_phone_is_untouched();
    }

    #[test]
    fn a_typed_destination_is_written_to() {
        // The typed volume takes nothing of it, so the run ends there without a second question.
        let phone = pictures().with_node("/DCIM/12:30.jpg", file(b"1"));
        let sides = sides(&[Node::Folder("dst"), Node::Folder("fat")], phone).on_volume("fat", fat());
        let fat = sides.sandbox.home("fat");
        let questions = ScriptedQuestions::new(vec![typed(&fat.to_string_lossy())]);

        let report = sides.run(&sides.copy(&["/DCIM/12:30.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.written_to, Some(fat));
        assert_eq!(report.lines.len(), 1);
        assert_eq!(questions.questions().len(), 1);
        sides.nothing_changed();
    }

    #[test]
    fn the_typed_folder_is_told_before_the_first_act() {
        let sides = sides(&[Node::Folder("dst"), Node::Folder("other")], pictures());
        let other = sides.sandbox.home("other");
        let questions = ScriptedQuestions::new(vec![typed(&other.to_string_lossy()), typed(&other.to_string_lossy())]);

        // Stopped at the first progress that tells the typed folder: nothing may have been written by then.
        let ran = sides.run_told(&sides.copy(&["/DCIM/a.jpg"], "dst"), &questions, |progress, token| {
            if progress.written_to.is_some() {
                token.cancel();
            }
        });

        let told = ran.progress.iter().find(|progress| progress.written_to.is_some()).unwrap();
        assert_eq!((told.phase, told.written_to.clone()), (Phase::Acting, Some(other)));
        assert!(
            ran.progress.iter().take_while(|progress| progress.written_to.is_none()).all(|p| p.phase != Phase::Acting)
        );
        assert!(matches!(ran.result, Err(OperationError::Cancelled { .. })), "{:?}", ran.result);
        sides.nothing_changed();
    }

    #[test]
    fn the_proposed_destination_in_another_case_is_the_same_folder() {
        let phone = pictures().with_node("/DCIM/12:30.jpg", file(b"1"));
        let sides = sides(&[Node::Folder("dst")], phone).on_volume("DST", fat());
        let questions = ScriptedQuestions::new(vec![typed(&sides.sandbox.home("DST").to_string_lossy())]);

        let report = sides.run(&sides.copy(&["/DCIM/12:30.jpg"], "dst"), &questions).result.unwrap();

        assert_eq!(report.written_to, None);
        sides.nothing_changed();
    }

    #[test]
    fn a_copy_that_fits_once_its_conflicts_are_skipped_is_asked_with_the_note() {
        let full = VolumeFacts { free: Some(ByteSize::new(2)), ..apfs_volume(1) };
        let sides = sides(&[Node::File("dst/a.jpg", 3)], pictures()).on_volume("dst", full);

        let asked = asked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"), vec![cancel()]);

        let commander_core::QuestionBody::Transfer { notes, .. } = asked[0].body() else {
            unreachable!("{:?}", asked[0].body())
        };
        assert!(notes.contains(&space_note(ByteSize::new(3), ByteSize::new(2))), "{notes:?}");
    }

    #[test]
    fn a_folder_over_a_file_of_its_name_counts_nothing_of_it_at_the_least() {
        // Skipped, `/P/t` writes none of its 3 bytes; `/P/b.jpg` is 1 byte in 2 free.
        let phone = MemoryZoneFiles::new(&[("/P/t/a.jpg", b"abc"), ("/P/b.jpg", b"d")]);
        let full = VolumeFacts { free: Some(ByteSize::new(2)), ..apfs_volume(1) };
        let sides = sides(&[Node::File("dst/t", 1)], phone).on_volume("dst", full);

        let asked = asked(&sides, &sides.copy(&["/P/t", "/P/b.jpg"], "dst"), vec![cancel()]);

        let commander_core::QuestionBody::Transfer { notes, .. } = asked[0].body() else { unreachable!() };
        assert!(notes.contains(&space_note(ByteSize::new(4), ByteSize::new(2))), "{notes:?}");
    }

    #[test]
    fn the_verify_is_kept_when_the_question_is_asked_again() {
        let sides = sides(&[Node::Folder("dst/sub")], pictures());
        let replies = vec![typed_and_verified("sub"), cancel()];
        let asked = asked(&sides, &sides.copy(&["/DCIM/a.jpg"], "dst"), replies);

        let checked = |question: &Question| {
            let fields = question.view(commander_core::QuestionId::new(1)).fields;
            fields.iter().any(|field| matches!(field.kind, commander_core::FieldViewKind::Check { on: true }))
        };
        assert_eq!(asked.iter().map(checked).collect::<Vec<_>>(), [false, true]);
    }
}
