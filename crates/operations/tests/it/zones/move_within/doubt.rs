//! What a phone calls done and did not do, or did on its disk alone: no file is given up, nothing takes a name that may
//! hide one, and the report says where the item may be.

use super::*;

/// The answers to a conflict that a phone can act on.
fn every_answer(renames: bool) -> Vec<(AnswerKey, Vec<ScriptedReply>)> {
    let mut all = vec![(AnswerKey::Replace, replace(renames))];
    if renames {
        all.extend([AnswerKey::KeepBoth, AnswerKey::RenameExisting].map(|answer| (answer, vec![key(answer)])));
    }
    all
}

fn no_removal(zone: &MemoryZoneFiles) -> bool {
    !zone.acts().iter().any(|act| matches!(act, ZoneCall::Remove(_)))
}

mod negative {
    use super::*;

    #[test]
    fn a_move_that_was_only_called_done_removes_nothing() {
        let build = over(true).with_leftover_acts(LeftoverActs::Done);
        // The source's file goes right before the move: an entry without it is moved.
        let zone = changing(ZoneCallKind::MoveTo, 1, build, |zone| zone.lose_file(S));

        let report = report(&zone, replace(true));

        assert_eq!(report.lines, [shown_at(VISIBLE), either("a.jpg", S, T), changed("a.jpg")]);
        assert_eq!((report.items_done, report.failed_again), (0, 2));
        assert_eq!(zone.acts(), [rename(T, OLD), move_to(S, T), rename(OLD, VISIBLE)]);
        holds(&zone, VISIBLE, OLDER);
    }

    #[test]
    fn a_move_called_done_is_not_counted_when_it_cannot_be_read() {
        for over_one in [true, false] {
            let zone = if over_one { over(false) } else { phone(false) };
            let zone = zone.with_leftover_acts(LeftoverActs::Done);
            let zone = changing(ZoneCallKind::MoveTo, 1, zone, |zone| zone.lose_file(S));

            let report = report(&zone, if over_one { replace(false) } else { Vec::new() });

            let not_known = line(LineKind::Failed, commander_core::REPORT_DELETED_FIRST_UNKNOWN, "a.jpg");
            let deleted = over_one.then_some(not_known);
            let lines: Vec<_> = [either("a.jpg", S, T)].into_iter().chain(deleted).chain([changed("a.jpg")]).collect();
            assert_eq!((report.items_done, report.lines), (0, lines));
        }
    }

    #[test]
    fn a_move_in_the_list_alone_never_gives_the_name_back() {
        for renames in [true, false] {
            for (answer, replies) in every_answer(renames) {
                let zone = Arc::new(over(renames).changing_the_list_alone(ZoneCallKind::MoveTo, 1));

                let report = report(&zone, replies);

                let (from, to) = if answer == AnswerKey::KeepBoth { (NUMBERED, VISIBLE) } else { (S, T) };
                assert_eq!(report.items_done, 0);
                assert!(report.lines.contains(&either(&name(from), from, to)), "{answer:?} {:?}", report.lines);
                assert_eq!(report.lines.last(), Some(&changed(&name(from))), "{answer:?}");
                assert_eq!(report.failed_again, u32::try_from(report.lines.len()).unwrap() - 1);
                // On the disk it is where it was.
                holds(&zone, from, NEW);
                if renames {
                    holds(&zone, if answer == AnswerKey::KeepBoth { T } else { VISIBLE }, OLDER);
                }
            }
        }
    }

    fn name(path: &str) -> String {
        Path::new(path).file_name().unwrap().to_str().unwrap().to_owned()
    }

    #[test]
    fn a_move_on_the_disk_alone_never_gives_the_name_back() {
        for renames in [true, false] {
            for (answer, replies) in every_answer(renames) {
                let zone = Arc::new(over(renames).changing_the_disk_alone(ZoneCallKind::MoveTo, 1));

                let report = report(&zone, replies);

                let (from, to) = if answer == AnswerKey::KeepBoth { (NUMBERED, VISIBLE) } else { (S, T) };
                assert_eq!(report.items_done, 0);
                assert!(report.lines.contains(&either(&name(from), from, to)), "{answer:?} {:?}", report.lines);
                // It lies there, listed nowhere, and nothing landed on it.
                holds(&zone, to, NEW);
                if renames {
                    holds(&zone, if answer == AnswerKey::KeepBoth { T } else { VISIBLE }, OLDER);
                }
            }
        }
    }

    #[test]
    fn a_move_that_is_only_said_and_not_done_says_no_other_place() {
        for (answer, replies) in every_answer(true) {
            let zone = Arc::new(over(true).failing(ZoneCallKind::MoveTo, ZoneError::OnlySaid));

            let report = report(&zone, replies);

            assert!(report.lines.ends_with(&[changed("a.jpg")]), "{answer:?} {:?}", report.lines);
            assert!(!report.lines.iter().any(|line| line.text.key().as_str() == REPORT_ONE_OF_TWO.as_str()));
            stays(&zone, &report);
            // The old one is never given the name that was in doubt.
            if answer == AnswerKey::Replace {
                assert_eq!(report.lines[0], shown_at(VISIBLE));
                holds(&zone, VISIBLE, OLDER);
            }
        }
    }

    #[test]
    fn an_old_one_renamed_in_the_list_alone_is_never_moved_onto() {
        for answer in [AnswerKey::Replace, AnswerKey::RenameExisting] {
            let zone = Arc::new(over(true).changing_the_list_alone(ZoneCallKind::Rename, 1));

            let report = report(&zone, vec![key(answer)]);

            assert_eq!(report.lines.last(), Some(&changed("a.jpg")), "{answer:?}");
            assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::MoveTo { .. })));
            stays(&zone, &report);
            holds(&zone, T, OLDER);
        }
    }

    #[test]
    fn a_move_to_a_free_name_in_the_list_alone_is_not_counted() {
        for renames in [true, false] {
            for item in [S, "/A/trip"] {
                let zone = phone(renames).with_node("/A/trip/in/x", file(b"x"));
                let zone = Arc::new(zone.changing_the_list_alone(ZoneCallKind::MoveTo, 1));
                let files = zone.files();

                // No question but the first: a Retry would meet the entry.
                let (ran, asked) = moved(&zone, &[item], Vec::new());

                let report = ran.result.unwrap();
                let to = item.replace("/A/", "/B/");
                assert_eq!(report.lines, [either(&name(item), item, &to), changed(&name(item))]);
                assert_eq!((report.items_done, asked.len()), (0, 1));
                let now = zone.files();
                let is_there = |path: &PathBuf| now.get(path) == files.get(path);
                assert!(files.keys().all(is_there), "{now:?}");
                assert_eq!(zone.acts(), [move_to(item, &to)]);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_source_renamed_in_the_list_alone_is_not_moved() {
        // Its number for Keep both: it is given its name back and read there, or both names are said.
        for acts in [LeftoverActs::Done, LeftoverActs::Refused] {
            let zone = over(true).with_leftover_acts(acts).changing_the_list_alone(ZoneCallKind::Rename, 1);
            let zone = Arc::new(zone);
            let report = report(&zone, vec![key(AnswerKey::KeepBoth)]);
            let named = (acts == LeftoverActs::Refused).then(|| either("a.jpg", S, NUMBERED));
            assert_eq!(report.lines, named.into_iter().chain([changed("a.jpg")]).collect::<Vec<_>>());
            assert_eq!(zone.acts(), [rename(S, NUMBERED), rename(NUMBERED, S)]);
            stays(&zone, &report);
        }
    }

    #[test]
    fn a_numbered_source_that_is_not_proved_under_its_listed_name_is_not_moved() {
        // The file may lie at the name it has on the phone, which is the other one's, and is not known once that is
        // gone.
        for has_twin in [true, false] {
            let build = empty(true).with_node(S, file(b"the first")).with_twin(S, "a (2).jpg", file(NEW));
            let build = build.with_leftover_acts(LeftoverActs::Done);
            let zone = changing(ZoneCallKind::Rename, 1, build, |zone| zone.lose_file(NUMBERED));
            if !has_twin {
                take(&zone, S);
            }

            let (ran, _) = moved(&zone, &[NUMBERED], Vec::new());

            let report = ran.result.unwrap();
            let lines = if has_twin {
                vec![either("a (2).jpg", NUMBERED, S), changed("a (2).jpg")]
            } else {
                vec![failed_with(&ZoneError::Unconfirmed, "a (2).jpg", PHONE_NAME)]
            };
            assert_eq!((report.items_done, report.lines), (0, lines));
            assert!(!zone.acts().iter().any(|act| matches!(act, ZoneCall::MoveTo { .. })));
            zone.assert_kept();
        }
    }

    #[test]
    fn a_merged_folder_stays_when_a_move_inside_was_only_called_done() {
        for renames in [true, false] {
            for child in ["x", "in"] {
                let path = if child == "x" { "/A/trip/x" } else { "/A/trip/in/x" };
                let zone = empty(renames).with_node(path, file(b"x")).with_node("/B/trip", MemoryNode::Folder);
                let zone = Arc::new(zone.changing_the_list_alone(ZoneCallKind::MoveTo, 1));

                let (ran, _) = moved(&zone, &["/A/trip"], Vec::new());

                let report = ran.result.unwrap();
                let (from, to) = (format!("/A/trip/{child}"), format!("/B/trip/{child}"));
                assert_eq!(report.lines, [either(child, &from, &to), changed(child)]);
                assert_eq!(report.items_done, 0);
                assert!(no_removal(&zone), "the folder lists nothing, and the file lies in it");
                holds(&zone, path, b"x");
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_folder_that_lists_nothing_in_its_new_place_was_not_moved() {
        // The phone reads it from its disk, where it is not: a merge would take its files with the emptied folder.
        for renames in [true, false] {
            for (inside, is_merge) in [("x", true), ("x", false), ("deep", true), ("deep", false)] {
                let zone = empty(renames);
                let zone = if inside == "x" {
                    zone.with_node("/A/trip/in/x", file(b"x"))
                } else {
                    // No byte of it can tell: what it listed does.
                    zone.with_node("/A/trip/in/deep", MemoryNode::Folder)
                };
                let zone = if is_merge { zone.with_node("/B/trip", MemoryNode::Folder) } else { zone };
                let zone = Arc::new(zone.changing_the_list_alone_and_emptying_it(ZoneCallKind::MoveTo, 1));
                let before = zone.files();

                let (ran, asked) = moved(&zone, &["/A/trip"], Vec::new());

                let report = ran.result.unwrap();
                let (item, from, to) =
                    if is_merge { ("in", "/A/trip/in", "/B/trip/in") } else { ("trip", "/A/trip", "/B/trip") };
                assert_eq!(report.lines, [either(item, from, to), changed(item)], "{inside} {is_merge}");
                assert_eq!((report.items_done, asked.len()), (0, 1));
                assert!(no_removal(&zone));
                assert_eq!(zone.files(), before);
                zone.assert_kept();
            }
        }
    }

    #[test]
    fn a_folder_that_lists_nothing_where_it_was_is_not_said_to_be_there() {
        // Called only said, and what was in it is in neither list.
        let zone = empty(true).with_node("/A/trip/x", file(b"x")).failing(ZoneCallKind::MoveTo, ZoneError::OnlySaid);
        let zone = changing(ZoneCallKind::MoveTo, 1, zone, |zone| take(zone, "/A/trip/x"));
        let (ran, _) = moved(&zone, &["/A/trip"], Vec::new());
        assert_eq!(ran.result.unwrap().lines, [either("trip", "/A/trip", "/B/trip"), changed("trip")]);
        zone.assert_kept();
    }

    #[test]
    fn no_later_item_lands_on_a_name_in_doubt() {
        // The first one lies at its new name, listed nowhere; the second, of that name, would replace it in silence.
        for renames in [true, false] {
            let zone = phone(renames).with_node("/C/a.jpg", file(b"later"));
            let zone = Arc::new(zone.changing_the_disk_alone(ZoneCallKind::MoveTo, 1));

            let (ran, asked) = moved(&zone, &[S, "/C/a.jpg"], Vec::new());

            let report = ran.result.unwrap();
            let exists = line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg");
            assert_eq!(report.lines, [either("a.jpg", S, T), changed("a.jpg"), exists]);
            assert_eq!((report.items_done, report.failed_again, asked.len()), (0, 1, 1));
            assert_eq!(zone.acts(), [move_to(S, T)]);
            holds(&zone, T, NEW);
            holds(&zone, "/C/a.jpg", b"later");
            zone.assert_kept();
        }
    }

    #[test]
    fn a_file_written_to_as_it_moves_is_not_counted() {
        for bytes in [&b"other"[..], b"ne2"] {
            let zone = Arc::new(over(true).written_over_as(ZoneCallKind::MoveTo, 1, file(bytes)));
            let report = report(&zone, replace(true));
            assert_eq!(report.lines, [shown_at(VISIBLE), either("a.jpg", S, T), changed("a.jpg")]);
            holds(&zone, T, bytes);
            holds(&zone, VISIBLE, OLDER);
        }
    }

    #[test]
    fn a_longer_file_of_the_same_first_bytes_is_not_the_one_that_moved() {
        let of = |length: usize| file(&vec![7; length]);
        let zone = empty(true).with_node(S, of(64 * 1024 + 10)).with_node(T, file(OLDER));
        let zone = Arc::new(zone.written_over_as(ZoneCallKind::MoveTo, 1, of(64 * 1024 + 20)));
        let report = report(&zone, replace(true));
        assert_eq!(report.lines, [shown_at(VISIBLE), either("a.jpg", S, T), changed("a.jpg")]);
        holds(&zone, VISIBLE, OLDER);
    }

    #[test]
    fn nothing_is_asked_about_what_is_listed_at_a_name_in_doubt() {
        let zone = phone(true).with_node("/C/a.jpg", file(b"later"));
        let zone = Arc::new(zone.changing_the_list_alone(ZoneCallKind::MoveTo, 1));

        let (ran, asked) = moved(&zone, &[S, "/C/a.jpg"], Vec::new());

        let exists = line(LineKind::Failed, REPORT_FAILED_EXISTS, "a.jpg");
        assert_eq!((ran.result.unwrap().lines.last(), asked.len()), (Some(&exists), 1));
        assert_eq!(zone.acts(), [move_to(S, T)]);
        zone.assert_kept();
    }

    #[test]
    fn a_number_is_never_the_name_that_a_numbered_source_may_lie_at() {
        let (named, numbered) = ("/A/b (2).jpg", "/A/b (3).jpg");
        let build = empty(true)
            .with_node(named, file(b"the first"))
            .with_twin(named, "b (3).jpg", file(NEW))
            .with_node("/A/b.jpg", file(b"b"))
            .with_node("/B/b.jpg", file(OLDER))
            .with_leftover_acts(LeftoverActs::Done);
        // The twin goes, so the list shows its name free.
        let zone = changing(ZoneCallKind::Rename, 1, build, |zone| {
            zone.lose_file("/A/b (3).jpg");
            take(zone, "/A/b (2).jpg");
        });

        let (ran, _) = moved(&zone, &[numbered, "/A/b.jpg"], vec![key(AnswerKey::KeepBoth)]);

        assert_eq!(ran.result.unwrap().items_done, 1);
        assert_eq!(zone.acts().last(), Some(&move_to("/A/b (4).jpg", "/B/b (4).jpg")));
        zone.assert_kept();
    }

    #[test]
    fn an_old_one_that_went_is_said_also_when_the_next_one_there_is_listed_on() {
        let build = over(false).with_leftover_acts(LeftoverActs::Done);
        let build = build.adding_before(ZoneCallKind::MoveTo, 1, T, file(b"his"));
        let zone = changing(ZoneCallKind::Remove, 2, build, |zone| zone.lose_file(T));

        let report = report(&zone, [replace(false), replace(false)].concat());

        let deleted = line(LineKind::Failed, REPORT_DELETED_FIRST, "a.jpg");
        let listed = of_the_phone(LineKind::Failed, REPORT_FAILED_STILL_LISTED, "a.jpg");
        assert_eq!(report.lines, [deleted, listed]);
        stays(&zone, &report);
    }
}
