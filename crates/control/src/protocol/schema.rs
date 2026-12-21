//! The fields of a tool: the JSON Schema that describes them to the client, and the check of the arguments that
//! comes before anything reaches the engine.

use serde_json::{Map, Value, json};

/// The most names `select` takes in one call.
const MOST_NAMES: usize = 1_000;
/// The longest text a tool types, in characters: it is kept whole, and as a mask it is matched against every row.
const MOST_TYPED: usize = 1_024;

/// A row of a listing: a whole number of 32 bits.
pub(crate) const ROW: Kind = Kind::Integer { min: 0, max: u32::MAX as u64 };

/// The `AnswerKey`s, in the words the window's answers go by.
const ANSWERS: [&str; 12] = [
    "confirm",
    "cancel",
    "replace",
    "skip",
    "keep-both",
    "rename-existing",
    "replace-if-older",
    "replace-if-size-differs",
    "resume",
    "compare",
    "retry",
    "skip-all",
];

const WHATS: [&str; 4] = ["operation-ended", "question-asked", "panel-listed", "zones-changed"];

/// What a field holds.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    /// `left` or `right`.
    Panel,
    /// A text that is not empty.
    Text,
    /// A text typed into a field, empty or not: at most `MOST_TYPED` characters.
    Typed,
    /// A whole number from `min` to `max`.
    Integer { min: u64, max: u64 },
    /// `true` or `false`.
    Flag,
    /// One of the window's answers.
    Answer,
    /// One to 1 000 names, each a text or a name with its row.
    Names,
    /// An object whose values are texts or flags.
    Values,
    /// What `wait_until` waits for.
    What,
}

/// One member of a tool's arguments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Field {
    pub(crate) name: &'static str,
    pub(crate) kind: Kind,
    pub(crate) required: bool,
}

impl Field {
    pub(crate) const fn required(name: &'static str, kind: Kind) -> Self {
        Self { name, kind, required: true }
    }

    pub(crate) const fn optional(name: &'static str, kind: Kind) -> Self {
        Self { name, kind, required: false }
    }
}

impl Kind {
    fn schema(self) -> Value {
        match self {
            Self::Panel => json!({ "type": "string", "enum": ["left", "right"] }),
            Self::Text => json!({ "type": "string", "minLength": 1 }),
            Self::Typed => json!({ "type": "string", "maxLength": MOST_TYPED }),
            Self::Integer { min, max } => json!({ "type": "integer", "minimum": min, "maximum": max }),
            Self::Flag => json!({ "type": "boolean" }),
            Self::Answer => json!({ "type": "string", "enum": ANSWERS }),
            Self::Names => json!({
                "type": "array",
                "minItems": 1,
                "maxItems": MOST_NAMES,
                "items": { "oneOf": [
                    Self::Text.schema(),
                    {
                        "type": "object",
                        "properties": {
                            "name": Self::Text.schema(),
                            "row": ROW.schema(),
                        },
                        "required": ["name", "row"],
                        "additionalProperties": false,
                    },
                ] },
            }),
            Self::Values => json!({ "type": "object", "additionalProperties": { "type": ["string", "boolean"] } }),
            Self::What => json!({ "type": "string", "enum": WHATS }),
        }
    }

    /// Why `value` does not fit, `None` when it does: what follows the field's name, its `: ` first.
    fn problem(self, value: &Value) -> Option<String> {
        let fits = match self {
            Self::Panel => value.as_str().is_some_and(|panel| panel == "left" || panel == "right"),
            Self::Text => is_text(value),
            Self::Typed => value.as_str().is_some_and(|text| text.chars().count() <= MOST_TYPED),
            Self::Integer { min, max } => value.as_u64().is_some_and(|number| (min..=max).contains(&number)),
            Self::Flag => value.is_boolean(),
            Self::Answer => in_list(value, &ANSWERS),
            Self::Names => return names_problem(value),
            Self::Values => {
                value.as_object().is_some_and(|values| values.values().all(|v| v.is_string() || v.is_boolean()))
            }
            Self::What => in_list(value, &WHATS),
        };
        (!fits).then(|| format!(": {}", self.wanted()))
    }

    fn wanted(self) -> String {
        match self {
            Self::Panel => "must be left or right".to_owned(),
            Self::Text => "must be a text that is not empty".to_owned(),
            Self::Typed => format!("must be a text of at most {MOST_TYPED} characters"),
            Self::Integer { min, max } => format!("must be a whole number from {min} to {max}"),
            Self::Flag => "must be true or false".to_owned(),
            Self::Answer => format!("must be one of {}", ANSWERS.join(", ")),
            Self::Names => format!("must be 1 to {MOST_NAMES} names"),
            Self::Values => "must be an object of texts and flags".to_owned(),
            Self::What => format!("must be one of {}", WHATS.join(", ")),
        }
    }
}

fn is_text(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !text.is_empty())
}

fn in_list(value: &Value, list: &[&str]) -> bool {
    value.as_str().is_some_and(|text| list.contains(&text))
}

/// The one problem of a `Names` value, with the place of the name that has it.
fn names_problem(value: &Value) -> Option<String> {
    let Some(names) = value.as_array().filter(|names| (1..=MOST_NAMES).contains(&names.len())) else {
        return Some(format!(": {}", Kind::Names.wanted()));
    };
    names.iter().enumerate().find_map(|(index, name)| {
        let fits = is_text(name)
            || name.as_object().is_some_and(|entry| {
                entry.len() == 2
                    && entry.get("name").is_some_and(is_text)
                    && entry.get("row").is_some_and(|row| ROW.problem(row).is_none())
            });
        (!fits).then(|| format!("[{index}]: needs a name and a row"))
    })
}

/// `{ type: "object", properties, required, additionalProperties: false }`.
pub(crate) fn input_schema(fields: &[Field]) -> Value {
    let properties: Map<String, Value> =
        fields.iter().map(|field| (field.name.to_owned(), field.kind.schema())).collect();
    let required: Vec<&str> = fields.iter().filter(|field| field.required).map(|field| field.name).collect();
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

/// The arguments, checked: an object (absent is `{}`) whose every member is a field, of its kind, in its range, every
/// required one there. `Err` holds `"<field>: <why>"`, the `data` of the `-32602`.
pub(crate) fn check(arguments: Option<&Value>, fields: &[Field]) -> Result<Map<String, Value>, String> {
    let arguments = match arguments {
        None => Map::new(),
        Some(Value::Object(arguments)) => arguments.clone(),
        Some(_) => return Err("arguments: must be an object".to_owned()),
    };
    for field in fields {
        match arguments.get(field.name) {
            None if field.required => return Err(format!("{}: needed", field.name)),
            None => {}
            Some(value) => {
                if let Some(problem) = field.kind.problem(value) {
                    return Err(format!("{}{problem}", field.name));
                }
            }
        }
    }
    if let Some(unknown) = arguments.keys().find(|key| fields.iter().all(|field| field.name != key.as_str())) {
        return Err(format!("{unknown}: not a field of this tool"));
    }
    let waits_for_a_panel = arguments.get("what").is_some_and(|what| what == "panel-listed");
    if waits_for_a_panel && !arguments.contains_key("panel") {
        return Err("panel: needed by panel-listed".to_owned());
    }
    Ok(arguments)
}
