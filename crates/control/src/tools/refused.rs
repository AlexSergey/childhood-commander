//! A tool's refusal: the control's own, before the engine, or the engine's.

use commander_core::{
    AGENT_REFUSED_AMBIGUOUS_NAME, AGENT_REFUSED_AMBIGUOUS_ZONE, AGENT_REFUSED_DISCONNECTED, AGENT_REFUSED_NO_OPERATION,
    AGENT_REFUSED_NO_PICKER, AGENT_REFUSED_NO_QUESTION, AGENT_REFUSED_NO_SUCH_ZONE, AGENT_REFUSED_NOT_EXPOSED,
    AGENT_REFUSED_NOT_LISTED, AGENT_REFUSED_UNKNOWN_COMMAND, CommandError, CoreKey, Refusal, Text, TextArg, agent_text,
    core_text,
};

use crate::player::PlayError;

/// A refusal as a tool gives it: `{ code, message }` and the `Text` of the window's list.
#[derive(Debug)]
pub(crate) struct ToolRefusal {
    pub(crate) code: String,
    pub(crate) text: Text,
}

impl ToolRefusal {
    /// The engine's refusal, each free text in it cut as `agent_text` cuts it: the engine may echo what the agent
    /// gave (an action's id), and the text is kept in the session's line and answered.
    pub(crate) fn of_refusal(refusal: Refusal) -> Self {
        Self { code: refusal.code, text: cut(&refusal.text) }
    }

    /// The engine's refusal of `error`.
    pub(crate) fn of_error(error: &CommandError) -> Self {
        Self::of_refusal(error.refusal())
    }
}

/// `text` with every `TextArg::Text`, in its lists too, cut by `agent_text`.
fn cut(text: &Text) -> Text {
    text.args().iter().fold(Text::new(text.key().clone()), |kept, (name, arg)| {
        let arg = match arg {
            TextArg::Text(free) => TextArg::Text(agent_text(free.clone())),
            TextArg::List(texts) => TextArg::List(texts.iter().map(cut).collect()),
            other => other.clone(),
        };
        kept.with(name, arg)
    })
}

/// The control's own refusal `code`, worded by `key`.
fn own(code: &str, key: CoreKey) -> ToolRefusal {
    ToolRefusal { code: code.to_owned(), text: core_text(key) }
}

/// The control's own refusal `code`, worded by `key` with its `name`, cut as `agent_text` cuts it.
fn named(code: &str, key: CoreKey, name: &str) -> ToolRefusal {
    ToolRefusal { code: code.to_owned(), text: core_text(key).with("name", TextArg::Text(agent_text(name.to_owned()))) }
}

/// What an agent may not run: the window's own, the stored settings, the quit, a tool not built.
pub(crate) fn not_exposed() -> ToolRefusal {
    own("not-exposed", AGENT_REFUSED_NOT_EXPOSED)
}

/// No command has the id `command`, cut as `agent_text` cuts it.
pub(crate) fn unknown_command(command: &str) -> ToolRefusal {
    let command = TextArg::Text(agent_text(command.to_owned()));
    ToolRefusal {
        code: "unknown-command".to_owned(),
        text: core_text(AGENT_REFUSED_UNKNOWN_COMMAND).with("command", command),
    }
}

/// A call after the engine ended the session: nothing is played.
pub(crate) fn disconnected() -> ToolRefusal {
    own("disconnected", AGENT_REFUSED_DISCONNECTED)
}

/// An answer when no question is shown.
pub(crate) fn no_question() -> ToolRefusal {
    own("no-question", AGENT_REFUSED_NO_QUESTION)
}

/// A cancel when no operation runs.
pub(crate) fn no_operation() -> ToolRefusal {
    own("no-operation", AGENT_REFUSED_NO_OPERATION)
}

/// A `PlayError` as a tool's refusal.
pub(crate) fn of_play(error: &PlayError) -> ToolRefusal {
    match error {
        PlayError::NotListed { name, .. } => named("not-listed", AGENT_REFUSED_NOT_LISTED, name),
        PlayError::AmbiguousName { name, .. } => named("ambiguous-name", AGENT_REFUSED_AMBIGUOUS_NAME, name),
        PlayError::NoPicker => own("no-picker", AGENT_REFUSED_NO_PICKER),
        PlayError::NoSuchZone { name } => named("no-such-zone", AGENT_REFUSED_NO_SUCH_ZONE, name),
        PlayError::AmbiguousZone { name } => named("ambiguous-zone", AGENT_REFUSED_AMBIGUOUS_ZONE, name),
        PlayError::NotACommand { .. } => not_exposed(),
        PlayError::NotAField { .. } | PlayError::WrongValue { .. } => ToolRefusal::of_error(&CommandError::BadAnswer),
        PlayError::Disconnected => disconnected(),
        PlayError::NoBarrier => ToolRefusal::of_error(&CommandError::Internal),
        PlayError::Engine(error) => ToolRefusal::of_error(error),
    }
}

#[cfg(test)]
mod tests {
    use commander_core::AGENT_TEXT_CHARS;

    use super::*;

    mod negative {
        use super::*;

        #[test]
        fn an_engine_refusal_echoing_a_mebibyte_id_is_kept_cut() {
            let id = format!("demo.{}", "a".repeat(1 << 20));
            let error = CommandError::UnknownAction { action: id.clone() };

            let refusal = ToolRefusal::of_error(&error);

            let cut = format!("{}…", id.chars().take(AGENT_TEXT_CHARS).collect::<String>());
            assert!(refusal.text.args().values().any(|arg| *arg == TextArg::Text(cut.clone())), "{:?}", refusal.text);
            assert!(
                refusal.text.args().values().all(|arg| !matches!(arg, TextArg::Text(text) if text.len() > cut.len()))
            );
        }
    }

    mod positive {
        use super::*;

        #[test]
        fn an_engine_refusal_of_short_texts_is_kept_as_it_is() {
            let error = CommandError::UnknownAction { action: "demo.peek".to_owned() };

            assert_eq!(ToolRefusal::of_error(&error).text, error.refusal().text);
        }
    }
}
