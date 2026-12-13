use std::collections::VecDeque;
use std::sync::Mutex;

use super::*;
use crate::conflict::{ItemFacts, Prefix, SkipReason, conflict_question};
use crate::entry::EntryKind;
use crate::form::{Reply, Values};
use crate::ids::QuestionId;
use crate::question::{Question, QuestionBody};
use crate::size::{ByteSize, Timestamp};
use crate::text::TextKey;

/// Replies in order, the questions recorded.
struct Answers {
    replies: Mutex<VecDeque<Result<Reply, Unanswered>>>,
    asked: Mutex<Vec<Question>>,
}

impl Answers {
    fn new(replies: Vec<Reply>) -> Self {
        Self::with(replies.into_iter().map(Ok).collect())
    }

    fn unanswered(reasons: Vec<Unanswered>) -> Self {
        Self::with(reasons.into_iter().map(Err).collect())
    }

    fn with(replies: Vec<Result<Reply, Unanswered>>) -> Self {
        Self { replies: Mutex::new(replies.into()), asked: Mutex::new(Vec::new()) }
    }

    fn asked(&self) -> Vec<Question> {
        self.asked.lock().unwrap().clone()
    }
}

impl Questions for Answers {
    fn ask(&self, question: Question) -> Result<Reply, Unanswered> {
        self.asked.lock().unwrap().push(question);
        self.replies.lock().unwrap().pop_front().unwrap_or(Err(Unanswered::Cancelled))
    }
}

fn reply(answer: AnswerKey, for_all: bool) -> Reply {
    Reply { answer, for_all, values: Values::default() }
}

fn say(answer: AnswerKey) -> Reply {
    reply(answer, false)
}

fn say_for_all(answer: AnswerKey) -> Reply {
    reply(answer, true)
}

fn file(size: u64, secs: u64) -> ItemFacts {
    ItemFacts {
        name: "a.txt".to_owned(),
        kind: EntryKind::File,
        size: Some(ByteSize::new(size)),
        modified: Some(Timestamp::from_secs(secs)),
    }
}

fn pair(existing_secs: u64, incoming_secs: u64) -> ConflictPair {
    ConflictPair { existing: file(1, existing_secs), incoming: file(2, incoming_secs), prefix: Prefix::NotChecked }
}

fn reason() -> Text {
    Text::new(TextKey::new("core.source.gone").unwrap())
}

fn item() -> &'static Path {
    Path::new("/Users/me/Photos/a.txt")
}

const ZONE: &str = "My phone";

fn titles(answers: &Answers) -> Vec<String> {
    let title = |question: &Question| question.view(QuestionId::new(1)).title.key().as_str().to_owned();
    answers.asked().iter().map(title).collect()
}

fn keys(question: &Question) -> Vec<AnswerKey> {
    question.answers().iter().map(|answer| answer.key).collect()
}

fn cancel_of(question: &Question) -> CancelShown {
    question.view(QuestionId::new(1)).cancel
}

fn offers_for_all(question: &Question) -> bool {
    question.view(QuestionId::new(1)).for_all.is_some()
}

mod negative {
    use super::*;

    #[test]
    fn a_cancelled_question_ends_the_run() {
        let answers = Answers::new(vec![say(AnswerKey::Cancel), say(AnswerKey::Cancel), say(AnswerKey::Cancel)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Err(Unanswered::Cancelled));
        assert_eq!(policies.error(item(), reason(), true, &answers), Err(Unanswered::Cancelled));
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Err(Unanswered::Cancelled));
    }

    #[test]
    fn an_answer_that_does_not_fit_the_question_ends_the_run() {
        let answers = Answers::new(vec![say(AnswerKey::Retry), say(AnswerKey::Replace), say(AnswerKey::KeepBoth)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Err(Unanswered::Cancelled));
        assert_eq!(policies.error(item(), reason(), true, &answers), Err(Unanswered::Cancelled));
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Err(Unanswered::Cancelled));
    }

    #[test]
    fn an_unanswered_port_is_passed_on() {
        let answers = Answers::unanswered(vec![Unanswered::ShutDown, Unanswered::Refused]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Err(Unanswered::ShutDown));
        assert_eq!(policies.error(item(), reason(), true, &answers), Err(Unanswered::Refused));
    }

    #[test]
    fn retry_is_never_stored() {
        let answers = Answers::new(vec![say(AnswerKey::Retry), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.error(item(), reason(), true, &answers), Ok(ErrorDecision::Retry));
        assert_eq!(policies.error(item(), reason(), true, &answers), Ok(ErrorDecision::Skip));
        assert_eq!(answers.asked().len(), 2);
    }

    #[test]
    fn skip_without_all_is_not_stored() {
        let answers = Answers::new(vec![say(AnswerKey::Skip), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        policies.error(item(), reason(), true, &answers).unwrap();
        policies.error(item(), reason(), true, &answers).unwrap();
        assert_eq!(answers.asked().len(), 2);
    }

    #[test]
    fn a_conflict_policy_never_decides_a_protected_item() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace));
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Ok(ProtectedDecision::Skip));
        assert_eq!(answers.asked().len(), 2);
        assert!(matches!(answers.asked()[1].body(), QuestionBody::Protected { why: Why::Locked, .. }));
    }

    #[test]
    fn a_protected_for_all_is_kept_per_why() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Ok(ProtectedDecision::Replace));
        assert_eq!(policies.protected(item(), Why::ReadOnly, true, &answers), Ok(ProtectedDecision::Skip));
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Ok(ProtectedDecision::Replace));
        assert_eq!(answers.asked().len(), 2);
        assert!(matches!(answers.asked()[1].body(), QuestionBody::Protected { why: Why::ReadOnly, .. }));
    }

    #[test]
    fn not_owner_is_skipped_without_asking() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.protected(item(), Why::NotOwner, true, &answers), Ok(ProtectedDecision::Skip));
        assert_eq!(answers.asked().len(), 0);
    }

    #[test]
    fn a_stored_replace_never_decides_a_not_owner_item() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.protected(item(), Why::ReadOnly, true, &answers), Ok(ProtectedDecision::Replace));
        assert_eq!(policies.protected(item(), Why::NotOwner, true, &answers), Ok(ProtectedDecision::Skip));
        assert_eq!(answers.asked().len(), 1);
    }

    #[test]
    fn for_all_is_not_offered_on_the_last_item() {
        let answers = Answers::new(vec![say(AnswerKey::Skip), say(AnswerKey::Skip), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        policies.conflict(&pair(1, 2), false, &answers).unwrap();
        policies.error(item(), reason(), false, &answers).unwrap();
        policies.protected(item(), Why::Locked, false, &answers).unwrap();
        let asked = answers.asked();
        assert!(!offers_for_all(&asked[0]));
        assert!(!keys(&asked[1]).contains(&AnswerKey::SkipAll));
        assert!(!offers_for_all(&asked[2]));
    }

    #[test]
    fn the_error_question_never_defaults_to_skip() {
        for more in [true, false] {
            assert_eq!(error_question(item(), reason(), more).default(), AnswerKey::Retry);
        }
    }

    #[test]
    fn the_protected_question_never_defaults_to_replace() {
        for why in [Why::Locked, Why::ReadOnly, Why::NotOwner] {
            let question = protected_question(item(), why, true);
            assert_eq!(question.default(), AnswerKey::Skip);
            assert_eq!(keys(&question).contains(&AnswerKey::Replace), why != Why::NotOwner);
        }
    }

    #[test]
    fn the_protected_question_still_offers_cancel() {
        for why in [Why::Locked, Why::ReadOnly, Why::NotOwner] {
            for more in [true, false] {
                assert!(keys(&protected_question(item(), why, more)).contains(&AnswerKey::Cancel));
            }
        }
    }

    #[test]
    fn a_locked_or_read_only_item_draws_no_cancel_button() {
        for why in [Why::Locked, Why::ReadOnly] {
            assert_eq!(cancel_of(&protected_question(item(), why, true)), CancelShown::CloseOnly);
        }
    }

    #[test]
    fn another_users_item_can_only_be_skipped() {
        let question = protected_question(item(), Why::NotOwner, true);
        assert_eq!(keys(&question), [AnswerKey::Skip, AnswerKey::Cancel]);
        assert_eq!(cancel_of(&question), CancelShown::Button);
        let view = question.view(QuestionId::new(1));
        assert_eq!(view.title.key().as_str(), "core.question.protected.not-owner.title");
        assert_eq!(view.answers[0].label.key().as_str(), "core.answer.skip.label");
    }

    #[test]
    fn the_other_run_questions_draw_a_cancel_button() {
        assert_eq!(cancel_of(&conflict_question(&pair(1, 2), true)), CancelShown::Button);
        assert_eq!(cancel_of(&error_question(item(), reason(), true)), CancelShown::Button);
    }

    #[test]
    fn an_error_answer_key_is_refused_for_the_keys_that_are_not_one() {
        for key in [AnswerKey::Confirm, AnswerKey::Replace, AnswerKey::KeepBoth, AnswerKey::Compare] {
            assert_eq!(ErrorAnswer::try_from(key), Err(key));
        }
    }

    #[test]
    fn a_conflicts_for_all_never_deletes_first() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace));
        assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(DeleteFirstDecision::Skip));
        assert_eq!(titles(&answers), ["core.question.conflict.title", "core.question.delete-first.title"]);
    }

    #[test]
    fn a_protected_for_all_never_deletes_first() {
        let answers =
            Answers::new(vec![say_for_all(AnswerKey::Replace), say_for_all(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        for why in [Why::Locked, Why::ReadOnly] {
            assert_eq!(policies.protected(item(), why, true, &answers), Ok(ProtectedDecision::Replace));
        }
        assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(DeleteFirstDecision::Skip));
        assert_eq!(answers.asked().len(), 3);
    }

    #[test]
    fn a_delete_first_for_all_never_decides_a_conflict_or_a_protected_item() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace), say(AnswerKey::Skip), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(DeleteFirstDecision::DeleteOld));
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Skip(None)));
        assert_eq!(policies.protected(item(), Why::Locked, true, &answers), Ok(ProtectedDecision::Skip));
        assert_eq!(answers.asked().len(), 3);
    }

    #[test]
    fn a_delete_first_for_all_is_forgotten_once_a_new_file_was_not_written() {
        let answers =
            Answers::new(vec![say_for_all(AnswerKey::Replace), say(AnswerKey::Skip), say(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(DeleteFirstDecision::DeleteOld));

        policies.delete_first_each_time();

        for decision in [DeleteFirstDecision::Skip, DeleteFirstDecision::DeleteOld] {
            assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(decision));
        }
        // An answer for all is not offered any more.
        let alone = delete_first_question(&pair(1, 2), ZONE, false);
        assert_eq!(answers.asked()[1..], [alone.clone(), alone]);
    }

    #[test]
    fn cancel_on_delete_first_cancels() {
        // An answer the question does not have ends the run too.
        for answer in [AnswerKey::Cancel, AnswerKey::RenameExisting, AnswerKey::Confirm] {
            let answers = Answers::new(vec![say_for_all(answer), say(AnswerKey::Skip)]);
            let mut policies = RunPolicies::default();
            assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Err(Unanswered::Cancelled));
            assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(DeleteFirstDecision::Skip));
        }
        let answers = Answers::unanswered(vec![Unanswered::ShutDown]);
        let asked = RunPolicies::default().delete_first(&pair(1, 2), ZONE, true, &answers);
        assert_eq!(asked, Err(Unanswered::ShutDown));
    }

    #[test]
    fn an_answer_left_out_is_not_offered() {
        let without = [ConflictAnswer::RenameExisting, ConflictAnswer::Replace, ConflictAnswer::Skip];
        let answers =
            Answers::new(vec![say(AnswerKey::KeepBoth), say_for_all(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();

        let decided = policies.conflict_without(&pair(1, 2), &without, true, &answers);
        assert_eq!(decided, Ok(ConflictDecision::KeepBoth));
        let offered = [
            AnswerKey::KeepBoth,
            AnswerKey::ReplaceIfOlder,
            AnswerKey::ReplaceIfSizeDiffers,
            // The default: it is always there.
            AnswerKey::Skip,
            AnswerKey::Cancel,
        ];
        assert_eq!(keys(&answers.asked()[0]), offered);

        // Given all the same it ends the run, and is not stored.
        let decided = policies.conflict_without(&pair(1, 2), &without, true, &answers);
        assert_eq!(decided, Err(Unanswered::Cancelled));
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Skip(None)));
    }

    #[test]
    fn a_stored_answer_left_out_skips() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace));

        let without = [ConflictAnswer::Replace];
        let decided = policies.conflict_without(&pair(1, 2), &without, true, &answers);
        assert_eq!(decided, Ok(ConflictDecision::Skip(None)));
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace), "still stored");
        assert_eq!(answers.asked().len(), 1);
    }
}

mod positive {
    use super::*;

    #[test]
    fn a_conflict_is_answered_only_after_an_answer_for_all() {
        let answers = Answers::new(vec![say(AnswerKey::Replace), say_for_all(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        for is_answered in [false, true] {
            policies.conflict(&pair(1, 2), true, &answers).unwrap();
            assert_eq!(policies.is_conflict_answered(), is_answered);
        }
    }

    #[test]
    fn delete_first_for_all_is_reused() {
        for (key, decision) in [
            (AnswerKey::Replace, DeleteFirstDecision::DeleteOld),
            (AnswerKey::KeepBoth, DeleteFirstDecision::KeepBoth),
            (AnswerKey::Skip, DeleteFirstDecision::Skip),
        ] {
            let answers = Answers::new(vec![say(key), say_for_all(key)]);
            let mut policies = RunPolicies::default();
            for _ in 0..4 {
                assert_eq!(policies.delete_first(&pair(1, 2), ZONE, true, &answers), Ok(decision));
            }
            assert_eq!(answers.asked().len(), 2, "{key:?}");
        }
    }

    #[test]
    fn conflict_is_conflict_without_nothing() {
        for more in [true, false] {
            let (one, other) =
                (Answers::new(vec![say(AnswerKey::Replace)]), Answers::new(vec![say(AnswerKey::Replace)]));
            let decided = RunPolicies::default().conflict(&pair(1, 2), more, &one);
            assert_eq!(decided, RunPolicies::default().conflict_without(&pair(1, 2), &[], more, &other));
            assert_eq!(one.asked(), other.asked());
            assert_eq!(one.asked(), [conflict_question(&pair(1, 2), more)]);
        }
    }

    #[test]
    fn a_policy_for_all_decides_without_asking() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::KeepBoth)]);
        let mut policies = RunPolicies::default();
        for _ in 0..3 {
            assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::KeepBoth));
        }
        assert_eq!(answers.asked().len(), 1);
    }

    #[test]
    fn a_single_answer_decides_only_its_item() {
        let answers = Answers::new(vec![say(AnswerKey::Replace), say(AnswerKey::Skip)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace));
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Skip(None)));
        assert_eq!(answers.asked().len(), 2);
    }

    #[test]
    fn a_stored_rule_that_does_not_fit_skips_with_its_reason() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::ReplaceIfOlder)]);
        let mut policies = RunPolicies::default();
        assert_eq!(policies.conflict(&pair(1, 2), true, &answers), Ok(ConflictDecision::Replace));
        assert_eq!(
            policies.conflict(&pair(20, 10), true, &answers),
            Ok(ConflictDecision::Skip(Some(SkipReason::NotOlder)))
        );
        assert_eq!(answers.asked().len(), 1);
    }

    #[test]
    fn skip_all_skips_every_later_error() {
        let answers = Answers::new(vec![say(AnswerKey::SkipAll)]);
        let mut policies = RunPolicies::default();
        for _ in 0..3 {
            assert_eq!(policies.error(item(), reason(), true, &answers), Ok(ErrorDecision::Skip));
        }
        assert_eq!(answers.asked().len(), 1);
    }

    #[test]
    fn a_read_only_for_all_answers_later_read_only_items() {
        let answers = Answers::new(vec![say_for_all(AnswerKey::Replace)]);
        let mut policies = RunPolicies::default();
        for _ in 0..3 {
            assert_eq!(policies.protected(item(), Why::ReadOnly, true, &answers), Ok(ProtectedDecision::Replace));
        }
        assert_eq!(answers.asked().len(), 1);
    }

    #[test]
    fn the_error_question_offers_skip_all_while_items_remain() {
        let more = error_question(item(), reason(), true);
        assert_eq!(keys(&more), [AnswerKey::Retry, AnswerKey::Skip, AnswerKey::SkipAll, AnswerKey::Cancel]);
        let last = error_question(item(), reason(), false);
        assert_eq!(keys(&last), [AnswerKey::Retry, AnswerKey::Skip, AnswerKey::Cancel]);
        assert!(!offers_for_all(&more));
    }

    #[test]
    fn the_protected_question_says_why_and_names_the_item() {
        let question = protected_question(item(), Why::ReadOnly, true);
        assert!(matches!(question.body(), QuestionBody::Protected { why: Why::ReadOnly, .. }));
        let view = question.view(QuestionId::new(1));
        assert_eq!(view.message.unwrap().key().as_str(), "core.question.protected.read-only.message");
        assert_eq!(view.title.key().as_str(), "core.question.protected.read-only.title");
        assert!(offers_for_all(&question));
        assert_eq!(keys(&question), [AnswerKey::Replace, AnswerKey::Skip, AnswerKey::Cancel]);
    }

    #[test]
    fn a_locked_item_asks_replace_it_anyway_with_yes_and_no() {
        let view = protected_question(item(), Why::Locked, false).view(QuestionId::new(1));
        assert_eq!(view.title.key().as_str(), "core.question.protected.locked.title");
        assert_eq!(view.message.unwrap().key().as_str(), "core.question.protected.locked.message");
        let [yes, no, _] = &view.answers[..] else { unreachable!("{:?}", view.answers) };
        assert_eq!((yes.key, yes.tone), (AnswerKey::Replace, Tone::Danger));
        assert_eq!(yes.label.key().as_str(), "core.question.protected.yes.label");
        assert_eq!(yes.letter.as_ref().unwrap().key().as_str(), "core.question.protected.yes.key");
        assert_eq!((no.key, no.tone), (AnswerKey::Skip, Tone::Normal));
        assert_eq!(no.label.key().as_str(), "core.question.protected.no.label");
        assert_eq!(no.letter.as_ref().unwrap().key().as_str(), "core.question.protected.no.key");
        assert_eq!(view.default, AnswerKey::Skip);
    }
}
