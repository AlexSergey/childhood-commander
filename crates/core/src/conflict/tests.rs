use super::*;
use crate::answer::AnswerKey;
use crate::texts::QUESTION_FOR_ALL_LABEL;
use crate::view::Tone;

fn facts(name: &str, kind: EntryKind, size: Option<u64>, secs: Option<u64>) -> ItemFacts {
    ItemFacts { name: name.to_owned(), kind, size: size.map(ByteSize::new), modified: secs.map(Timestamp::from_secs) }
}

fn file(name: &str, size: u64, secs: u64) -> ItemFacts {
    facts(name, EntryKind::File, Some(size), Some(secs))
}

fn folder(name: &str) -> ItemFacts {
    facts(name, EntryKind::Folder, None, None)
}

fn pair(existing: ItemFacts, incoming: ItemFacts, prefix: Prefix) -> ConflictPair {
    ConflictPair { existing, incoming, prefix }
}

fn files(existing: (u64, u64), incoming: (u64, u64)) -> ConflictPair {
    pair(file("a.txt", existing.0, existing.1), file("a.txt", incoming.0, incoming.1), Prefix::NotChecked)
}

fn keys(question: &Question) -> Vec<AnswerKey> {
    question.answers().iter().map(|answer| answer.key).collect()
}

mod negative {
    use super::*;

    #[test]
    fn resume_is_not_offered_when_not_a_prefix() {
        let differs = pair(file("a", 5, 1), file("a", 9, 1), Prefix::Differs);
        assert!(!differs.offered().contains(&ConflictAnswer::Resume));
    }

    #[test]
    fn resume_is_not_offered_unchecked() {
        let unchecked = pair(file("a", 5, 1), file("a", 9, 1), Prefix::NotChecked);
        assert!(!unchecked.offered().contains(&ConflictAnswer::Resume));
    }

    #[test]
    fn resume_is_not_offered_when_not_shorter() {
        for existing in [9, 12] {
            let pair = pair(file("a", existing, 1), file("a", 9, 1), Prefix::Matches);
            assert!(!pair.offered().contains(&ConflictAnswer::Resume), "{existing}");
        }
    }

    #[test]
    fn resume_is_not_offered_for_folders() {
        let folders = pair(folder("a"), folder("a"), Prefix::Matches);
        assert!(!folders.offered().contains(&ConflictAnswer::Resume));
    }

    #[test]
    fn replace_if_older_is_not_offered_without_a_date() {
        let undated = pair(facts("a", EntryKind::File, Some(1), None), file("a", 1, 1), Prefix::NotChecked);
        assert!(!undated.offered().contains(&ConflictAnswer::ReplaceIfOlder));
    }

    #[test]
    fn replace_is_never_offered_across_kinds() {
        let expected = [ConflictAnswer::KeepBoth, ConflictAnswer::RenameExisting, ConflictAnswer::Skip];
        let file_on_folder = pair(file("a", 1, 1), folder("a"), Prefix::Matches);
        let folder_on_file = pair(folder("a"), file("a", 1, 1), Prefix::Matches);
        assert_eq!(file_on_folder.offered(), expected);
        assert_eq!(folder_on_file.offered(), expected);
    }

    #[test]
    fn compare_is_not_offered() {
        let all = [files((1, 1), (2, 2)), pair(folder("a"), folder("a"), Prefix::NotChecked)];
        let checked = pair(file("a", 5, 1), file("a", 9, 1), Prefix::Matches);
        for pair in all.iter().chain([&checked]) {
            assert!(!pair.offered().contains(&ConflictAnswer::Compare));
        }
    }

    #[test]
    fn replace_if_older_skips_a_newer_item() {
        let decision = ConflictPolicy::new(ConflictAnswer::ReplaceIfOlder).decide(&files((1, 20), (1, 10)));
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::NotOlder)));
    }

    #[test]
    fn replace_if_older_skips_the_same_date() {
        let decision = ConflictPolicy::new(ConflictAnswer::ReplaceIfOlder).decide(&files((1, 10), (1, 10)));
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::NotOlder)));
    }

    #[test]
    fn replace_if_older_skips_an_unknown_date() {
        let undated = pair(file("a", 1, 1), facts("a", EntryKind::File, Some(1), None), Prefix::NotChecked);
        let decision = ConflictPolicy::new(ConflictAnswer::ReplaceIfOlder).decide(&undated);
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::DateUnknown)));
    }

    #[test]
    fn replace_if_size_differs_skips_the_same_size() {
        let decision = ConflictPolicy::new(ConflictAnswer::ReplaceIfSizeDiffers).decide(&files((4, 1), (4, 2)));
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::SameSize)));
    }

    #[test]
    fn replace_if_size_differs_skips_an_unknown_size() {
        let unsized_ = pair(file("a", 1, 1), facts("a", EntryKind::File, None, Some(1)), Prefix::NotChecked);
        let decision = ConflictPolicy::new(ConflictAnswer::ReplaceIfSizeDiffers).decide(&unsized_);
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::SizeUnknown)));
    }

    #[test]
    fn a_stored_resume_skips_a_pair_that_is_not_a_prefix() {
        let differs = pair(file("a", 5, 1), file("a", 9, 1), Prefix::Differs);
        let decision = ConflictPolicy::new(ConflictAnswer::Resume).decide(&differs);
        assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::NotResumable)));
    }

    #[test]
    fn a_stored_replace_skips_a_kind_that_differs() {
        let across = pair(file("a", 1, 1), folder("a"), Prefix::NotChecked);
        let two_folders = pair(folder("a"), folder("a"), Prefix::NotChecked);
        for answer in [ConflictAnswer::Replace, ConflictAnswer::ReplaceIfOlder, ConflictAnswer::ReplaceIfSizeDiffers] {
            for pair in [&across, &two_folders] {
                let decision = ConflictPolicy::new(answer).decide(pair);
                assert_eq!(decision, ConflictDecision::Skip(Some(SkipReason::KindDiffers)), "{answer:?}");
            }
        }
    }

    #[test]
    fn a_stored_compare_skips_without_a_reason() {
        let decision = ConflictPolicy::new(ConflictAnswer::Compare).decide(&files((1, 1), (2, 2)));
        assert_eq!(decision, ConflictDecision::Skip(None));
    }

    #[test]
    fn a_conflict_answer_key_is_refused_for_the_keys_that_are_not_one() {
        for key in [AnswerKey::Confirm, AnswerKey::Cancel, AnswerKey::Retry, AnswerKey::SkipAll] {
            assert_eq!(ConflictAnswer::try_from(key), Err(key));
        }
    }

    #[test]
    fn a_conflict_question_never_defaults_to_replace() {
        let question = conflict_question(&files((1, 1), (2, 2)), true);
        assert_eq!(question.default(), AnswerKey::Skip);
        let replace = question.answers().iter().find(|answer| answer.key == AnswerKey::Replace).unwrap();
        assert_eq!(replace.tone, Tone::Danger);
    }
}

mod positive {
    use super::*;
    use crate::text::{Text, TextArg, TextKey};

    #[test]
    fn two_files_offer_the_base_answers() {
        let bare =
            pair(facts("a", EntryKind::File, None, None), facts("a", EntryKind::File, None, None), Prefix::NotChecked);
        assert_eq!(
            bare.offered(),
            [ConflictAnswer::Replace, ConflictAnswer::KeepBoth, ConflictAnswer::RenameExisting, ConflictAnswer::Skip]
        );
    }

    #[test]
    fn a_checked_prefix_offers_resume() {
        let checked = pair(file("a", 5, 1), file("a", 9, 2), Prefix::Matches);
        assert_eq!(
            checked.offered(),
            [
                ConflictAnswer::Replace,
                ConflictAnswer::KeepBoth,
                ConflictAnswer::RenameExisting,
                ConflictAnswer::ReplaceIfOlder,
                ConflictAnswer::ReplaceIfSizeDiffers,
                ConflictAnswer::Resume,
                ConflictAnswer::Skip,
            ]
        );
    }

    #[test]
    fn two_folders_offer_three_answers() {
        let folders = pair(folder("a"), folder("a"), Prefix::NotChecked);
        assert_eq!(folders.offered(), [ConflictAnswer::KeepBoth, ConflictAnswer::RenameExisting, ConflictAnswer::Skip]);
    }

    #[test]
    fn each_answer_decides_one_pair() {
        let checked = pair(file("a", 5, 1), file("a", 9, 2), Prefix::Matches);
        let decide = |answer| ConflictPolicy::new(answer).decide(&checked);
        assert_eq!(decide(ConflictAnswer::Replace), ConflictDecision::Replace);
        assert_eq!(decide(ConflictAnswer::Skip), ConflictDecision::Skip(None));
        assert_eq!(decide(ConflictAnswer::KeepBoth), ConflictDecision::KeepBoth);
        assert_eq!(decide(ConflictAnswer::RenameExisting), ConflictDecision::RenameExisting);
        assert_eq!(decide(ConflictAnswer::ReplaceIfOlder), ConflictDecision::Replace);
        assert_eq!(decide(ConflictAnswer::ReplaceIfSizeDiffers), ConflictDecision::Replace);
        assert_eq!(decide(ConflictAnswer::Resume), ConflictDecision::Resume);
    }

    #[test]
    fn newer_compares_the_dates() {
        assert_eq!(files((1, 20), (1, 10)).newer(), Some(Newer::Existing));
        assert_eq!(files((1, 10), (1, 20)).newer(), Some(Newer::Incoming));
        assert_eq!(files((1, 10), (1, 10)).newer(), Some(Newer::Same));
        let undated = pair(file("a", 1, 1), facts("a", EntryKind::File, Some(1), None), Prefix::NotChecked);
        assert_eq!(undated.newer(), None);
    }

    #[test]
    fn answers_and_keys_round_trip() {
        let all = [
            ConflictAnswer::Replace,
            ConflictAnswer::Skip,
            ConflictAnswer::KeepBoth,
            ConflictAnswer::RenameExisting,
            ConflictAnswer::ReplaceIfOlder,
            ConflictAnswer::ReplaceIfSizeDiffers,
            ConflictAnswer::Resume,
            ConflictAnswer::Compare,
        ];
        for answer in all {
            assert_eq!(ConflictAnswer::try_from(AnswerKey::from(answer)), Ok(answer));
        }
    }

    #[test]
    fn each_skip_reason_has_its_text() {
        let reasons = [
            (SkipReason::NotOlder, "core.report.skipped.not-older"),
            (SkipReason::DateUnknown, "core.report.skipped.date-unknown"),
            (SkipReason::SameSize, "core.report.skipped.same-size"),
            (SkipReason::SizeUnknown, "core.report.skipped.size-unknown"),
            (SkipReason::NotResumable, "core.report.skipped.not-resumable"),
            (SkipReason::KindDiffers, "core.report.skipped.kind-differs"),
        ];
        for (reason, key) in reasons {
            let expected = Text::new(TextKey::new(key).unwrap()).with("name", TextArg::Text("a.txt".to_owned()));
            assert_eq!(reason.text("a.txt"), expected);
        }
    }

    #[test]
    fn a_conflict_question_offers_the_pairs_answers_then_cancel() {
        let checked = pair(file("a", 5, 1), file("a", 9, 2), Prefix::Matches);
        let asked = conflict_question(&checked, false);
        assert_eq!(
            keys(&asked),
            [
                AnswerKey::Replace,
                AnswerKey::KeepBoth,
                AnswerKey::RenameExisting,
                AnswerKey::ReplaceIfOlder,
                AnswerKey::ReplaceIfSizeDiffers,
                AnswerKey::Resume,
                AnswerKey::Skip,
                AnswerKey::Cancel,
            ]
        );
        assert!(matches!(asked.body(), QuestionBody::Conflict { newer: Some(Newer::Incoming), .. }));
        let tones: Vec<(AnswerKey, Tone)> = asked.answers().iter().map(|a| (a.key, a.tone)).collect();
        assert!(tones.iter().all(|(key, tone)| (*tone == Tone::Danger) == key.writes_over()));
    }

    #[test]
    fn for_all_is_offered_only_when_asked_for() {
        let pair = files((1, 1), (2, 2));
        let id = crate::ids::QuestionId::new(1);
        assert_eq!(conflict_question(&pair, false).view(id).for_all, None);
        let with = conflict_question(&pair, true).view(id).for_all.unwrap();
        assert_eq!(with.label.key().as_str(), QUESTION_FOR_ALL_LABEL.as_str());
    }
}
