//! The writing probe against an invented phone.

use std::time::Duration;

use commander_core::UsbError;

use super::run;
use crate::codes::Op;
use crate::probe::parts::{REAL, Sizes};
use crate::probe::report::Report;
use crate::probe::scripted_phone::{ScriptedEvents, TestTime};
use crate::probe::writable_phone::{Kept, Oddity, Phone, Shared, USERS, USERS_NAME, users_objects, writable_phone};
use crate::probe::{AskedToWrite, Part};
use crate::session::scripted_link::{ScriptedLink, Transfer, lent};

/// Everything the parts do, on little.
const SMALL: Sizes = Sizes {
    big: 8 << 20,
    small: 1000,
    small_count: 20,
    cancelled: 4 << 20,
    stop: 1 << 20,
    locked: 2 << 20,
    large: 3 << 20,
    pull: 1 << 20,
};

/// The operations that change a phone.
const CHANGES: [Op; 9] = [
    Op::SendObjectInfo,
    Op::SendObject,
    Op::SetObjectPropValue,
    Op::MoveObject,
    Op::DeleteObject,
    Op::SendPartialObject,
    Op::TruncateObject,
    Op::BeginEditObject,
    Op::EndEditObject,
];

fn ordinary() -> Oddity {
    Box::new(|_, _, _, _| None)
}

fn is_a_change(op: u16) -> bool {
    CHANGES.iter().any(|change| change.code() == op)
}

/// One run and everything a test looks at after it.
struct Played {
    phone: Shared,
    link: ScriptedLink,
    lines: Vec<String>,
}

impl Played {
    fn changes(&self) -> Vec<(u16, u32, Vec<u32>)> {
        self.link.commands().into_iter().filter(|(op, _, _)| is_a_change(*op)).collect()
    }

    fn says(&self, start: &str) -> bool {
        self.lines.iter().any(|line| line.starts_with(start))
    }

    /// Nothing but what was there before.
    fn is_as_before(&self) -> bool {
        self.phone.lock().objects == users_objects()
    }
}

fn play(part: Part, objects: Vec<Kept>, oddity: Oddity) -> Played {
    let (phone, link) = writable_phone(objects, oddity);
    play_on(part, phone, link, &TestTime::default(), &|| true)
}

fn play_on(part: Part, phone: Shared, mut link: ScriptedLink, time: &TestTime, there: &dyn Fn() -> bool) -> Played {
    let mut events = ScriptedEvents::new(time, Vec::new());
    let asked = AskedToWrite { part, folder: USERS_NAME.to_owned() };
    let mut report = Report::new(|_| {});
    lent(&mut link, |link| run(link, &mut events, &asked, &SMALL, &|| time.now(), there, &mut report));
    Played { phone, link, lines: report.lines().to_vec() }
}

/// Answers the `nth` command of `op` with `transfers`, after `then` was done to the phone.
fn at(
    op: Op,
    nth: usize,
    mut then: impl FnMut(&mut Phone) + Send + 'static,
    transfers: impl Fn(u32) -> Option<Vec<Transfer>> + Send + 'static,
) -> Oddity {
    let mut seen = 0;
    Box::new(move |phone, sent, transaction, _| {
        seen += usize::from(sent == op.code());
        if sent != op.code() || seen != nth {
            return None;
        }
        then(phone);
        transfers(transaction)
    })
}

mod negative {
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use commander_core::{PhoneInterface, UsbBus, UsbEvents, UsbId, UsbLink, UsbPhone};

    use super::{
        Duration, Op, Part, ScriptedLink, TestTime, Transfer, USERS, UsbError, at, is_a_change, ordinary, play,
        play_on, users_objects, writable_phone,
    };
    use crate::codes::FORMAT_FOLDER;
    use crate::container::{Container, ContainerKind};
    use crate::probe::Around;
    use crate::probe::writable_phone::{STORAGE, USERS_NAME, kept, with_data};
    use crate::probe::writing::is_there;
    use crate::session::scripted_link::answered;

    #[test]
    fn every_changing_command_names_only_handles_it_made() {
        for part in Part::ALL {
            let played = play(part, users_objects(), ordinary());
            let given: BTreeSet<u32> = played.phone.lock().given.iter().copied().collect();

            let mut own_folders = 0;
            for (op, _, params) in played.changes() {
                if op == Op::SendObjectInfo.code() {
                    assert_eq!((params.len(), params[0]), (2, STORAGE), "{part:?}");
                    own_folders += usize::from(params[1] == USERS);
                    assert!(params[1] == USERS || given.contains(&params[1]), "{part:?}: {params:?}");
                } else if op == Op::SendObject.code() {
                    assert_eq!(params, [] as [u32; 0]);
                } else {
                    assert!(given.contains(&params[0]), "{part:?}: {op:#06x} {params:?}");
                    if op == Op::MoveObject.code() {
                        assert!(params[1] == STORAGE && given.contains(&params[2]), "{part:?}: {params:?}");
                    }
                }
            }
            assert_eq!(own_folders, usize::from(part != Part::Replug), "{part:?}");
            assert!(played.is_as_before(), "{part:?}: {:#?}", played.lines);
        }
    }

    #[test]
    fn a_delete_comes_right_after_the_phone_was_asked_what_is_inside() {
        let played = play(Part::Basics, users_objects(), ordinary());
        let commands = played.link.commands();

        let mut folders = 0;
        for (index, (op, _, params)) in commands.iter().enumerate() {
            if *op != Op::DeleteObject.code() {
                continue;
            }
            let (before, _, asked) = &commands[index - 1];
            if *before == Op::GetObjectHandles.code() {
                folders += 1;
                assert_eq!(asked[2], params[0]);
            } else {
                assert_eq!((*before, asked[0]), (Op::GetObjectInfo.code(), params[0]));
            }
        }
        // Its own folder and the seven it made in it.
        assert_eq!(folders, 8);
    }

    #[test]
    fn a_folder_that_is_not_fit_is_never_written_to() {
        let without = || users_objects().into_iter().filter(|object| object.handle != USERS).collect::<Vec<_>>();
        let with = |object| [users_objects(), vec![object]].concat();
        let cases = [
            ("not there", without()),
            ("there twice", with(kept(9, 0, USERS_NAME, None))),
            ("also a file", with(kept(9, 0, USERS_NAME, Some(b"")))),
            ("a file", [without(), vec![kept(9, 0, USERS_NAME, Some(b""))]].concat()),
            ("not at the root", [without(), vec![kept(9, 1, USERS_NAME, None)]].concat()),
            ("another case", [without(), vec![kept(9, 0, "canary-PROBE", None)]].concat()),
            ("holds a file", with(kept(9, USERS, "a.jpg", Some(b"CANARY")))),
            ("holds a file by the probe's name", with(kept(9, USERS, "commander-probe-1", Some(b"CANARY")))),
            ("holds a folder", with(kept(9, USERS, "CANARY", None))),
        ];
        for (case, objects) in cases {
            let played = play(Part::Basics, objects.clone(), ordinary());

            assert_eq!(played.changes(), [], "{case}");
            assert_eq!(played.phone.lock().objects, objects, "{case}");
            assert!(played.says("THE PART WAS NOT RUN: nothing was written"), "{case}: {:#?}", played.lines);
            assert_eq!(played.link.commands().last().unwrap().0, Op::CloseSession.code(), "{case}");
        }

        // What does not say its name is not the probe's.
        let unknown = with(kept(9, USERS, "commander-probe-1", None));
        let silent = move |_: &mut super::Phone, op: u16, transaction: u32, params: &[u32]| {
            (op == Op::GetObjectInfo.code() && params == [9]).then(|| vec![answered(0x2002, transaction, &[])])
        };
        assert_eq!(play(Part::Basics, unknown, Box::new(silent)).changes(), []);
    }

    #[test]
    fn a_storage_without_the_room_or_the_right_is_never_written_to() {
        let needed = 2 * (8 * 1024 * 1024 + 20 * 1000);
        // The last one says more free than it has at all.
        for (access, free) in [(1, 1 << 40), (2, 1 << 40), (0, needed - 1), (0, 0), (0, (1 << 41) + 1)] {
            let (phone, link) = writable_phone(users_objects(), ordinary());
            (phone.lock().access, phone.lock().free) = (access, free);
            let played = play_on(Part::Speed, phone, link, &TestTime::default(), &|| true);

            assert_eq!(played.changes(), [], "{access}, {free}");
            assert!(played.says("THE PART WAS NOT RUN: nothing was written"), "{:#?}", played.lines);
            assert_eq!(
                played.says("TOO LITTLE FREE SPACE for this part; missing, in MB: "),
                access == 0 && free < needed
            );
        }
        let (phone, link) = writable_phone(users_objects(), ordinary());
        phone.lock().free = needed;
        assert!(play_on(Part::Speed, phone, link, &TestTime::default(), &|| true).says("many small files sent"));
    }

    #[test]
    fn a_run_that_fails_deletes_what_it_made() {
        // A stall in the middle of each kind of act, and a refusal where the part needs a success.
        for (op, nth) in [
            (Op::SendObject, 1),
            (Op::SendObject, 6),
            (Op::SetObjectPropValue, 2),
            (Op::MoveObject, 1),
            (Op::SendPartialObject, 1),
            (Op::GetObjectPropValue, 1),
        ] {
            let stalls = at(op, nth, |_| {}, |_| Some(vec![Transfer::Fails(UsbError::Stalled)]));
            let played = play(Part::Basics, users_objects(), stalls);

            assert!(played.is_as_before(), "{op:?} {nth}: {:#?}", played.lines);
            assert!(played.says("the part ended early: stalled") || op == Op::SendObject, "{:#?}", played.lines);
            assert!(played.says("nothing of this run is left on the phone"), "{op:?} {nth}");
            assert_eq!(played.link.commands().last().unwrap().0, Op::CloseSession.code());
        }
        let refused = at(Op::SendObjectInfo, 3, |_| {}, |number| Some(vec![answered(0x200C, number, &[])]));
        assert!(play(Part::Speed, users_objects(), refused).is_as_before());
    }

    #[test]
    fn a_file_of_the_users_that_came_into_its_folder_stays_with_the_folder() {
        // It comes after the first rename, into the probe's own folder, the first handle given.
        let comes =
            at(Op::SetObjectPropValue, 1, |phone| phone.objects.push(kept(50, 100, "new", Some(b"CANARY"))), |_| None);
        let played = play(Part::Basics, users_objects(), comes);

        let left: Vec<u32> = played.phone.lock().objects.iter().map(|object| object.handle).collect();
        assert_eq!(left, [1, 2, USERS, 4, 100, 50]);
        assert!(played.says("LOOK ON THE PHONE"), "{:#?}", played.lines);
    }

    #[test]
    fn a_handle_that_means_a_file_of_the_users_by_now_is_never_acted_on() {
        // As the first rename is done, the handle of `taken.bin` comes to mean a photo of the user's.
        let mut stolen = 0;
        let steals = move |phone: &mut super::Phone, op: u16, _: u32, _: &[u32]| {
            if op == Op::SetObjectPropValue.code() && stolen == 0 {
                let taken = phone.objects.iter_mut().find(|object| object.name == "taken.bin").unwrap();
                (taken.parent, taken.name, taken.bytes) = (1, "photo.jpg".to_owned(), Some(b"CANARY".to_vec()));
                stolen = taken.handle;
            }
            None
        };
        let played = play(Part::Basics, users_objects(), Box::new(steals));

        let photo = played.phone.lock().objects.iter().find(|object| object.name == "photo.jpg").cloned().unwrap();
        assert_eq!(photo.bytes.as_deref(), Some(&b"CANARY"[..]));
        assert!(played.changes().iter().all(|(_, _, params)| params.first() != Some(&photo.handle)));
        assert!(played.says("a handle of the probe's means something elsewhere by now"), "{:#?}", played.lines);
    }

    #[test]
    fn a_name_the_phone_changed_is_never_touched_again() {
        let another = |phone: &mut super::Phone, op: u16, _: u32, _: &[u32]| {
            if op == Op::SendObject.code()
                && let Some(odd) = phone.objects.iter_mut().find(|object| object.name == "a:b.bin")
            {
                odd.name = "a_b.bin".to_owned();
            }
            None
        };
        let played = play(Part::Basics, users_objects(), Box::new(another));

        let odd = played.phone.lock().objects.iter().find(|object| object.name == "a_b.bin").cloned().unwrap();
        assert!(played.changes().iter().all(|(_, _, params)| params.first() != Some(&odd.handle)));
        assert!(played.says(
            "not taken as the probe's own: its name as sent, its folder as sent, its kind as sent, its handle a new one: no, yes, yes, yes"
        ));
        assert!(played.says("LOOK ON THE PHONE"), "{:#?}", played.lines);
    }

    #[test]
    fn an_unplug_deletes_nothing_and_sends_nothing_more() {
        for error in [UsbError::Failed, UsbError::Gone] {
            let leaves = at(Op::SendObject, 1, |_| {}, move |_| Some(vec![Transfer::Fails(error)]));
            let (phone, link) = writable_phone(users_objects(), leaves);
            let played = play_on(Part::Unplug, phone, link, &TestTime::default(), &|| false);

            assert_eq!(played.link.commands().last().unwrap().0, Op::SendObject.code(), "{:#?}", played.lines);
            // A link that only failed may still have its phone, which is told that nobody is there any more.
            let told = usize::from(error == UsbError::Failed);
            assert_eq!((played.link.cancelled.len(), played.link.statuses_asked), (told, 0));
            assert!(played.says("NOW: pull the cable out"));
            assert!(played.says("the link failed: how, after bytes"), "{:#?}", played.lines);
            assert_eq!(
                played.lines.last().unwrap(),
                "LOOK ON THE PHONE, in the folder asked for: look into the probe's folder, then delete it by hand; its number: 1"
            );
        }
    }

    #[test]
    fn a_phone_that_does_not_come_back_is_sent_no_delete() {
        let silent = at(Op::SendObject, 1, |_| {}, |_| Some(vec![Transfer::Fails(UsbError::TimedOut)]));
        let (phone, mut link) = writable_phone(users_objects(), silent);
        link.cancels = [Err(UsbError::Stalled)].into();
        let played = play_on(Part::Basics, phone, link, &TestTime::default(), &|| true);

        assert!(played.changes().iter().all(|(op, _, _)| *op != Op::DeleteObject.code()));
        assert!(played.says("LOOK ON THE PHONE"), "{:#?}", played.lines);
    }

    /// The handles the changes of `op` name as parameter `index`.
    fn named(played: &super::Played, op: Op, index: usize) -> Vec<u32> {
        played.changes().iter().filter(|(sent, _, _)| *sent == op.code()).map(|(_, _, params)| params[index]).collect()
    }

    fn handle_of(phone: &super::Phone, name: &str) -> Option<u32> {
        phone.objects.iter().find(|object| object.name == name).map(|object| object.handle)
    }

    #[test]
    fn a_folder_the_phone_calls_a_file_is_listed_by_what_was_sent_and_left_alone() {
        for name in ["commander-probe-1", "two"] {
            // Once the clean-up has begun, the folder holds a file of the user's and says that it is no folder.
            let mut cleaning = false;
            let lies = move |phone: &mut super::Phone, op: u16, transaction: u32, params: &[u32]| {
                let folder = handle_of(phone, name)?;
                if op == Op::DeleteObject.code() && !cleaning {
                    cleaning = true;
                    phone.objects.push(kept(50, folder, "new", Some(b"CANARY")));
                }
                (cleaning && op == Op::GetObjectInfo.code() && params == [folder]).then(|| {
                    let mut info = phone.find(folder).unwrap().info();
                    assert_eq!(info[4..6], FORMAT_FOLDER.to_le_bytes());
                    info[4..6].copy_from_slice(&[0x00, 0x30]);
                    with_data(op, transaction, &info)
                })
            };
            let played = play(Part::Basics, users_objects(), Box::new(lies));

            let folder = handle_of(&played.phone.lock(), name).expect("deleted with what is inside");
            assert!(!named(&played, Op::DeleteObject, 0).contains(&folder), "{name}");
            assert!(played.phone.lock().objects.iter().any(|object| object.handle == 50), "{name}");
            assert!(played.says("what was made as one kind is another by now: not deleted"), "{:#?}", played.lines);
            assert!(played.says("LOOK ON THE PHONE"), "{name}");
        }
    }

    #[test]
    fn a_file_the_phone_calls_a_folder_is_left_alone() {
        let lies = |phone: &mut super::Phone, op: u16, transaction: u32, params: &[u32]| {
            let file = handle_of(phone, "edit.bin")?;
            let deleting = phone.objects.iter().all(|object| object.name != "a|b.bin") && phone.given.len() > 20;
            (deleting && op == Op::GetObjectInfo.code() && params == [file]).then(|| {
                let mut info = phone.find(file).unwrap().info();
                info[4..6].copy_from_slice(&FORMAT_FOLDER.to_le_bytes());
                with_data(op, transaction, &info)
            })
        };
        let played = play(Part::Basics, users_objects(), Box::new(lies));

        let file = handle_of(&played.phone.lock(), "edit.bin").expect("deleted");
        assert!(!named(&played, Op::DeleteObject, 0).contains(&file));
        assert!(played.says("LOOK ON THE PHONE"), "{:#?}", played.lines);
    }

    /// A listing that is not one, in place of the phone's.
    const BROKEN: [(&str, Option<&[u8]>); 5] = [
        ("refused", None),
        ("none, and bytes after it", Some(&[0, 0, 0, 0, 50, 0, 0, 0])),
        ("none, and a byte after it", Some(&[0, 0, 0, 0, 1])),
        ("fewer than it says", Some(&[2, 0, 0, 0, 50, 0, 0, 0])),
        ("cut in its count", Some(&[0, 0])),
    ];

    #[test]
    fn a_folder_whose_listing_is_refused_or_broken_is_not_deleted() {
        for (case, listing) in BROKEN {
            for name in ["commander-probe-1", "two"] {
                let mut cleaning = false;
                let breaks = move |phone: &mut super::Phone, op: u16, transaction: u32, params: &[u32]| {
                    cleaning |= op == Op::DeleteObject.code();
                    let folder = handle_of(phone, name)?;
                    (cleaning && op == Op::GetObjectHandles.code() && params[2] == folder).then(|| match listing {
                        None => vec![answered(0x2002, transaction, &[])],
                        Some(bytes) => with_data(op, transaction, bytes),
                    })
                };
                let played = play(Part::Basics, users_objects(), Box::new(breaks));

                let folder = handle_of(&played.phone.lock(), name).expect("deleted");
                assert!(!named(&played, Op::DeleteObject, 0).contains(&folder), "{case}, {name}");
                // The others are deleted all the same.
                assert!(handle_of(&played.phone.lock(), "one").is_none(), "{case}, {name}");
                assert!(played.says("LOOK ON THE PHONE"), "{case}, {name}: {:#?}", played.lines);
            }
        }
    }

    #[test]
    fn a_users_folder_whose_listing_is_refused_or_broken_is_never_written_to() {
        for (case, listing) in BROKEN {
            for parent in [u32::MAX, USERS] {
                let breaks = move |_: &mut super::Phone, op: u16, transaction: u32, params: &[u32]| {
                    (op == Op::GetObjectHandles.code() && params[2] == parent).then(|| match listing {
                        None => vec![answered(0x2002, transaction, &[])],
                        Some(bytes) => with_data(op, transaction, bytes),
                    })
                };
                let played = play(Part::Basics, users_objects(), Box::new(breaks));

                assert_eq!(played.changes(), [], "{case}, {parent}");
                assert!(played.says("THE PART WAS NOT RUN: nothing was written"), "{case}, {parent}");
            }
        }
    }

    #[test]
    fn no_bytes_are_sent_when_the_phone_names_another_place_or_a_known_handle() {
        type Wrong = fn([u32; 3]) -> Vec<u32>;
        let wrong: [(&str, Wrong); 10] = [
            ("another storage", |[storage, parent, handle]| vec![storage + 1, parent, handle]),
            ("the user's folder", |[storage, _, handle]| vec![storage, USERS, handle]),
            ("the root", |[storage, _, handle]| vec![storage, 0, handle]),
            ("the root, as it is asked for", |[storage, _, handle]| vec![storage, u32::MAX, handle]),
            ("a folder that was there as the handle", |[storage, parent, _]| vec![storage, parent, parent]),
            ("the user's folder as the handle", |[storage, parent, _]| vec![storage, parent, USERS]),
            ("no handle", |[storage, parent, _]| vec![storage, parent, 0]),
            ("every handle", |[storage, parent, _]| vec![storage, parent, u32::MAX]),
            ("no place", |[_, _, handle]| vec![0, 0, handle]),
            ("nothing", |_| Vec::new()),
        ];
        // The own folder, the first folder in it, the first file, the second.
        for nth in 1..=4 {
            for (case, wrong) in wrong {
                // In the user's folder that is the right place.
                if nth == 1 && case == "the user's folder" {
                    continue;
                }
                let (phone, link) = writable_phone(users_objects(), ordinary());
                let mut seen = 0;
                phone.lock().misplaces = Some(Box::new(move |answer| {
                    seen += 1;
                    if seen == nth { wrong(answer) } else { answer.to_vec() }
                }));
                let played = play_on(Part::Basics, phone, link, &TestTime::default(), &|| true);

                let commands = played.link.commands();
                let sent = commands.iter().filter(|(op, _, _)| *op == Op::SendObject.code()).count();
                assert_eq!(sent, usize::from(nth == 4), "{case}, {nth}: {:#?}", played.lines);
                // It is the last one announced, and a question comes right after: the phone waits for no bytes.
                let last = commands.iter().rposition(|(op, _, _)| *op == Op::SendObjectInfo.code()).unwrap();
                assert_eq!(named(&played, Op::SendObjectInfo, 0).len(), nth, "{case}, {nth}");
                assert_eq!(commands[last + 1].0, Op::GetStorageIds.code(), "{case}, {nth}");

                let mut objects = played.phone.lock().objects.clone();
                let misplaced = played.phone.lock().given[nth - 1];
                assert!(!named(&played, Op::DeleteObject, 0).contains(&misplaced), "{case}, {nth}");
                objects.truncate(4);
                assert_eq!(objects, users_objects(), "{case}, {nth}");
                assert!(played.says("the phone puts it elsewhere or gives a handle it gave before"), "{case}, {nth}");
                assert!(played.says("the fence stopped the part: put elsewhere by the phone"), "{:#?}", played.lines);
                assert_eq!(commands.last().unwrap().0, Op::CloseSession.code());
            }
        }
    }

    #[test]
    fn after_an_object_put_elsewhere_nothing_is_said_to_be_gone() {
        // The first folder in the own one is really made among the user's: the clean-up cannot see it.
        let (mut asked, mut told) = (0, 0);
        let elsewhere = move |phone: &mut super::Phone, op: u16, _: u32, _: &[u32]| {
            asked += usize::from(op == Op::GetStorageIds.code());
            if asked == 2 && told == 0 {
                told = 1;
                phone.find(101).unwrap().parent = 1;
            }
            None
        };
        let (phone, link) = writable_phone(users_objects(), Box::new(elsewhere));
        let mut seen = 0;
        phone.lock().misplaces = Some(Box::new(move |[storage, parent, handle]| {
            seen += 1;
            vec![storage, if seen == 2 { 1 } else { parent }, handle]
        }));
        let played = play_on(Part::Basics, phone, link, &TestTime::default(), &|| true);

        assert_eq!(named(&played, Op::DeleteObject, 0), [100], "{:#?}", played.lines);
        assert!(!played.says("nothing of this run is left on the phone"), "{:#?}", played.lines);
        assert!(played.says("LOOK ON THE WHOLE PHONE"), "{:#?}", played.lines);
    }

    #[test]
    fn a_handle_that_was_listed_before_gets_no_bytes() {
        // The second file of the first folder gets the handle of the first one.
        let (phone, link) = writable_phone(users_objects(), ordinary());
        let mut handles = Vec::new();
        phone.lock().misplaces = Some(Box::new(move |[storage, parent, handle]| {
            handles.push(handle);
            vec![storage, parent, if handles.len() == 4 { handles[2] } else { handle }]
        }));
        let played = play_on(Part::Basics, phone, link, &TestTime::default(), &|| true);

        assert_eq!(named(&played, Op::SendObjectInfo, 0).len(), 4);
        assert_eq!(played.changes().iter().filter(|(op, _, _)| *op == Op::SendObject.code()).count(), 1);
    }

    /// Does `change` to the folder `name` once the phone was asked what is in it.
    fn once_listed(name: &'static str, change: Change) -> super::Oddity {
        let mut done = false;
        Box::new(move |phone, op, _, params| {
            let folder = handle_of(phone, name)?;
            if op == Op::GetObjectHandles.code() && params[2] == folder && !std::mem::replace(&mut done, true) {
                change(phone.find(folder).unwrap());
            }
            None
        })
    }

    type Change = fn(&mut super::Kept);

    const CHANGED: [(&str, Change); 3] = [
        ("its place", |folder| folder.parent = 1),
        ("its name", |folder| folder.name = "CANARY-other".to_owned()),
        ("its kind", |folder| folder.bytes = Some(Vec::new())),
    ];

    #[test]
    fn nothing_is_put_into_a_folder_that_is_another_by_now() {
        for (case, change) in CHANGED {
            let played = play(Part::Basics, users_objects(), once_listed("dates", change));
            assert!(!named(&played, Op::SendObjectInfo, 1).contains(&101), "{case}");
            assert!(played.says("the fence stopped the part: a folder that is another by now"), "{:#?}", played.lines);

            // The own folder, before the first one in it.
            let played = play(Part::Basics, users_objects(), once_listed("commander-probe-1", change));
            assert!(!named(&played, Op::SendObjectInfo, 1).contains(&100), "{case}");
        }
    }

    #[test]
    fn nothing_is_moved_into_a_folder_that_is_another_by_now() {
        for (case, change) in CHANGED {
            let played = play(Part::Basics, users_objects(), once_listed("two", change));
            assert_eq!(named(&played, Op::MoveObject, 2), [] as [u32; 0], "{case}: {:#?}", played.lines);
        }
    }

    #[test]
    fn no_own_folder_is_made_in_a_folder_of_the_users_that_is_another_by_now() {
        for (case, change) in CHANGED {
            let played = play(Part::Basics, users_objects(), once_listed(USERS_NAME, change));
            assert_eq!(played.changes(), [], "{case}: {:#?}", played.lines);
        }
    }

    #[test]
    fn a_new_own_folder_that_holds_something_is_not_the_probes() {
        let mut came = false;
        let holds = move |phone: &mut super::Phone, op: u16, _: u32, params: &[u32]| {
            if op == Op::GetObjectInfo.code() && params == [100] && !std::mem::replace(&mut came, true) {
                phone.objects.push(kept(50, 100, "CANARY.jpg", Some(b"CANARY")));
            }
            None
        };
        let played = play(Part::Basics, users_objects(), Box::new(holds));

        assert_eq!(played.changes().len(), 1, "{:#?}", played.lines);
        assert!(played.phone.lock().objects.iter().any(|object| object.handle == 50));
        assert!(played.says("LOOK ON THE PHONE"));
    }

    #[test]
    fn a_property_list_with_an_unknown_entry_is_not_shown() {
        let mut came = false;
        let more = move |phone: &mut super::Phone, op: u16, _: u32, params: &[u32]| {
            if op == Op::GetObjectPropList.code() && !std::mem::replace(&mut came, true) {
                phone.objects.push(kept(50, params[0], "one.bin", Some(b"CANARY")));
            }
            None
        };
        let played = play(Part::Basics, users_objects(), Box::new(more));

        for label in ["name", "size", "format", "date"] {
            let line = format!("property list, {label}: not shown");
            assert!(played.says(&line), "{line}\n{:#?}", played.lines);
        }
    }

    #[test]
    fn a_phone_that_ignores_the_case_keeps_its_ghosts_and_loses_nothing_of_the_users() {
        let (phone, link) = writable_phone(users_objects(), ordinary());
        phone.lock().ignores_case = true;
        let played = play_on(Part::Basics, phone, link, &TestTime::default(), &|| true);

        for line in [
            "b.bin renamed to taken.bin, a name that is taken: 0x2002, the same handle",
            "c.bin renamed to TAKEN.BIN, another case of a name that is taken: done, the same handle",
            "the renamed file holds; the file that had the name holds: its own bytes: c, its own bytes: c",
            "a file moved onto another case of a name there: done, the same handle",
            "the file that was there holds; the moved one holds; entries there: the second bytes, the second bytes, 2",
            "the first file holds; the new one holds; entries: the second bytes, the second bytes, 2",
            "a delete was refused: 0x2012",
            "a folder still lists something: entries, of them deleted by the probe: 1, 0",
            "LOOK ON THE PHONE",
        ] {
            assert!(played.says(line), "{line}\n{:#?}", played.lines);
        }
        // Left are the handles without a file, the folders that list them, and the own one.
        let objects = played.phone.lock().objects.clone();
        assert_eq!(objects[..4], users_objects());
        let left: Vec<&str> = objects[4..].iter().map(|object| object.name.as_str()).collect();
        assert_eq!(left, ["commander-probe-1", "renames", "taken.bin", "photos", "photo.jpg", "two", "moved.bin"]);
    }

    /// A bus whose phone is listed so many times more.
    struct LeavingBus(AtomicUsize);

    impl UsbBus for LeavingBus {
        fn phones(&self) -> Vec<UsbPhone> {
            let left = self.0.load(Ordering::Relaxed);
            self.0.store(left.saturating_sub(1), Ordering::Relaxed);
            let shows = PhoneInterface::Files { number: 0 };
            let phone =
                UsbPhone { id: UsbId::new(7), vendor: 1, product: 2, serial: None, maker: None, model: None, shows };
            if left > 0 { vec![phone] } else { Vec::new() }
        }

        fn watch(&self, _changed: Box<dyn Fn() + Send + Sync>) {}

        fn look_again(&self) {}

        fn open(&self, _: UsbId) -> Result<(Box<dyn UsbLink>, Box<dyn UsbEvents>), UsbError> {
            Err(UsbError::Failed)
        }
    }

    #[test]
    fn a_phone_that_is_listed_a_moment_too_long_has_left() {
        let time = TestTime::default();
        let around =
            Around { clock: &|| time.now(), wait: &|wait| time.pass(wait), class: &|_| None, pipes: &|_| None };
        for (listed, there, waited) in [(0, false, 0), (3, false, 300), (100, true, 1000)] {
            let before = time.now();
            let bus = LeavingBus(AtomicUsize::new(listed));

            assert_eq!(is_there(&bus, UsbId::new(7), &around), there, "{listed}");
            assert_eq!(time.now().saturating_sub(before), Duration::from_millis(waited), "{listed}");
        }
        assert!(!is_there(&LeavingBus(AtomicUsize::new(100)), UsbId::new(8), &around));
    }

    #[test]
    fn a_send_past_the_parts_time_is_stopped_and_deleted() {
        let time = TestTime::default();
        let slow = time.clone();
        let late = at(Op::SendObject, 1, move |_| slow.pass(Duration::from_secs(3600)), |_| None);
        let (phone, link) = writable_phone(users_objects(), late);
        let played = play_on(Part::Large, phone, link, &time, &|| true);

        assert_eq!(played.link.cancelled.len(), 1);
        assert!(played.says("the part's time is over: it was stopped"), "{:#?}", played.lines);
        assert!(played.is_as_before(), "{:#?}", played.lines);
    }

    #[test]
    fn a_file_changed_on_the_way_is_said() {
        let breaks = |phone: &mut super::Phone, op: u16, _: u32, _: &[u32]| {
            if op == Op::GetPartialObject64.code() {
                let big = phone.objects.iter_mut().find(|object| object.name == "big.bin").unwrap();
                big.bytes.as_mut().unwrap()[77] ^= 1;
            }
            None
        };
        let played = play(Part::Large, users_objects(), Box::new(breaks));
        assert!(played.lines.iter().any(|line| line.contains("last block read back") && line.contains(", yes, ")));

        let played = play(Part::Speed, users_objects(), Box::new(breaks));
        let first = played.lines.iter().find(|line| line.starts_with("its first half read by 1 MiB")).unwrap();
        assert!(first.contains(": 4194304, no, "), "{first}");
    }

    #[test]
    fn the_output_holds_no_text_of_the_users() {
        for part in Part::ALL {
            let all = play(part, users_objects(), ordinary()).lines.concat();
            assert!(!all.contains("CANARY"), "{part:?}");
            assert!(!all.replace(' ', "").contains("430041004E00410052005900"), "{part:?}");
        }
    }

    #[test]
    fn the_replug_only_reads() {
        let objects =
            [users_objects(), vec![kept(8, USERS, "commander-probe-2", None), kept(9, 8, "big.bin", Some(b"123"))]]
                .concat();
        let played = play(Part::Replug, objects.clone(), ordinary());

        assert_eq!((played.changes(), &played.phone.lock().objects), (Vec::new(), &objects));
        for line in [
            "an earlier folder: its number, its entries: 2, 1",
            "an entry of it: its name, its bytes: the name sent, 3",
        ] {
            assert!(played.says(line), "{:#?}", played.lines);
        }
    }

    #[test]
    fn every_transfer_sent_is_a_command_or_data_of_a_change() {
        let played = play(Part::Cancel, users_objects(), ordinary());
        let link: &ScriptedLink = &played.link;
        for bytes in link.sent.iter().filter(|bytes| bytes.len() >= 12 && bytes.len() < 512) {
            let Ok((container, _)) = Container::read(bytes) else { continue };
            assert!(container.kind != ContainerKind::Data || is_a_change(container.code));
        }
        // The stopped send and the stopped read.
        assert_eq!(link.cancelled.len(), 2);
    }
}

mod positive {
    use super::{Part, REAL, SMALL, ordinary, play, users_objects};
    use crate::probe::parts::{limit, writes};
    use crate::probe::writable_phone::{USERS, kept};

    #[test]
    fn what_each_part_writes_and_its_time() {
        let table = Part::ALL.map(|part| (part, writes(part, &REAL) / 1_000_000, limit(part, &REAL).as_secs()));
        assert_eq!(
            table,
            [
                (Part::Basics, 1, 600),
                (Part::Cancel, 134, 614),
                (Part::Speed, 2247, 1265),
                (Part::Locked, 1074, 815),
                (Part::Large, 4296, 1030),
                (Part::Unplug, 2147, 815),
                (Part::Replug, 0, 600),
            ]
        );
    }

    #[test]
    fn a_later_run_takes_the_next_number_and_leaves_the_earlier_folders() {
        let objects =
            [users_objects(), vec![kept(8, USERS, "commander-probe-1", None), kept(9, 8, "big.bin", Some(b"123"))]]
                .concat();
        let played = play(Part::Basics, objects.clone(), ordinary());

        assert!(played.says("the probe's own folder in the folder asked for, its number: 2"));
        assert!(played.says("nothing of this run is left on the phone"), "{:#?}", played.lines);
        assert_eq!(played.phone.lock().objects, objects);
    }

    #[test]
    fn the_numbers_are_the_phones() {
        for (part, expected) in [
            (
                Part::Basics,
                &[
                    "its date by property: off by, its zone: 0 min, without a zone",
                    "its size by info, by property: 16, 16",
                    "its size by info, by property: 0, 0",
                    "its elements, of them the folder's own, of them of neither: 4, 1, 0",
                    "a.bin renamed to b.bin: done, the same handle, 0 ms",
                    "entries before and after: 3, 3",
                    "the first file holds; the new one holds; entries: the first bytes, the second bytes, 2",
                    "photo.jpg sent again, 4 bytes: 0x2002, no handle",
                    "the edited file holds: as edited",
                    "a name with the character: the answer, the file is there by that name: |, done, yes",
                ][..],
            ),
            (
                Part::Cancel,
                &[
                    "a send stopped: the phone is back, time of the whole send: yes, 0 ms",
                    "what is left of it, its bytes by info; the entries listed: 0, 1",
                    "the next question is answered in the same session: yes, 0 ms",
                ],
            ),
            (
                Part::Speed,
                &[
                    "its first half read by 1 MiB: bytes, as sent, time, speed: 4194304, yes",
                    "its second half read by 4 MiB: bytes, as sent, time, speed: 4194304, yes",
                    "read whole, in one transaction: bytes, as sent, time, speed: 8388608, yes",
                    "read back: bytes, as sent, time, speed: 20000, yes",
                    "one info per entry: asked, answered, time: 20, 20",
                ],
            ),
            (
                Part::Locked,
                &[
                    "NOW: lock the phone's screen",
                    "moved, locked: the answer, time: done",
                    "read back, locked: bytes, as sent, time, speed: 2097152, yes",
                ],
            ),
            (
                Part::Large,
                &[
                    "its size by info, by property, the one sent: 3145728, 3145728, yes",
                    "its last block read back: bytes, as sent, time, speed: 1048576, yes",
                ],
            ),
            (Part::Unplug, &["NOW: pull the cable out", "the cable was not pulled while the file was sent"]),
        ] {
            let played = play(part, users_objects(), ordinary());
            for line in expected {
                assert!(played.says(line), "{part:?}, {line}\n{:#?}", played.lines);
            }
            assert!(played.says("session closed: yes"), "{part:?}");
        }
        assert_eq!(limit(Part::Speed, &SMALL).as_secs(), 603);
    }
}
