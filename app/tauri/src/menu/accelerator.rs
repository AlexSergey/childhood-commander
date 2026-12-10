//! A chord as a native menu's key equivalent, in Tauri's accelerator syntax.

use commander_core::{KeyChord, Modifier};

/// The chord in Tauri's accelerator syntax: the modifiers `Ctrl`, `Alt`, `Shift`, `Cmd` in that order, then the key,
/// joined by `+` (`Shift+F6`, `Cmd+Shift+N` is written `Shift+Cmd+N`, `Cmd+Backspace`, `Alt+Cmd+Backspace`,
/// `Cmd+Comma`). Keys: a letter upper-cased, a digit, `F1`–`F20` (`KeyChord::is_function_key`), `Enter`, `Tab`,
/// `Space`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `ArrowUp`/`Down`/`Left`/`Right` as
/// `Up`/`Down`/`Left`/`Right`, `Escape`, and the punctuation `,` `Comma`, `.` `Period`, `-` `Minus`, `=` `Equal`, `/`
/// `Slash`, `;` `Semicolon`, `'` `Quote`, `[` `BracketLeft`, `]` `BracketRight`, `\` `Backslash`, `` ` `` `Backquote`.
/// Only a chord holding Command, or a function key F1–F20 with any modifiers, gets one: any other chord types, moves or
/// edits in a field (Control letters are macOS's text-editing keys: ⌃A, ⌃E, ⌃K); `None` too for a key not listed (`+`).
pub(crate) fn accelerator(chord: &KeyChord) -> Option<String> {
    let key = if chord.is_function_key() {
        chord.key().to_owned()
    } else if chord.modifiers().contains(&Modifier::Command) {
        key_name(chord.key())?
    } else {
        return None;
    };
    let mut parts: Vec<String> = chord.modifiers().iter().map(|modifier| modifier_name(*modifier).to_owned()).collect();
    parts.push(key);
    Some(parts.join("+"))
}

/// The modifiers are sorted Control, Option, Shift, Command: the order the accelerator writes them.
fn modifier_name(modifier: Modifier) -> &'static str {
    match modifier {
        Modifier::Control => "Ctrl",
        Modifier::Option => "Alt",
        Modifier::Shift => "Shift",
        Modifier::Command => "Cmd",
    }
}

fn key_name(key: &str) -> Option<String> {
    let mut letters = key.chars();
    if let (Some(letter), None) = (letters.next(), letters.next()) {
        return character_name(letter);
    }
    let named = match key {
        "Enter" | "Tab" | "Space" | "Backspace" | "Delete" | "Insert" | "Home" | "End" | "PageUp" | "PageDown"
        | "Escape" => key,
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        _ => return None,
    };
    Some(named.to_owned())
}

fn character_name(letter: char) -> Option<String> {
    if letter.is_ascii_alphanumeric() {
        return Some(letter.to_ascii_uppercase().to_string());
    }
    let named = match letter {
        ',' => "Comma",
        '.' => "Period",
        '-' => "Minus",
        '=' => "Equal",
        '/' => "Slash",
        ';' => "Semicolon",
        '\'' => "Quote",
        '[' => "BracketLeft",
        ']' => "BracketRight",
        '\\' => "Backslash",
        '`' => "Backquote",
        _ => return None,
    };
    Some(named.to_owned())
}
