//! The app's commands are spelled in four places; they must agree, and the UI's theme names must match the core's.
//! Every file is read as text from the repository.

#[cfg(test)]
mod support {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fs;
    use std::path::Path;

    fn read(relative: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
        fs::read_to_string(&path).expect("the file is readable")
    }

    /// A Tauri config file of the app, as text.
    pub(crate) fn config(file: &str) -> String {
        read(file)
    }

    /// The source of `run`, which builds the app.
    pub(crate) fn run() -> String {
        between(&read("src/lib.rs"), "pub fn run()", ".invoke_handler(").to_owned()
    }

    /// Every file of `capabilities/`: its name and its text.
    pub(crate) fn capabilities() -> Vec<(String, String)> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
        fs::read_dir(folder)
            .expect("the folder is readable")
            .map(|entry| entry.expect("the entry is readable").file_name().to_string_lossy().into_owned())
            .map(|name| (name.clone(), read(&format!("capabilities/{name}"))))
            .collect()
    }

    /// The value of `"identifier": "…"` in the Tauri config `file`.
    pub(crate) fn identifier(file: &str) -> String {
        between(&config(file), "\"identifier\": \"", "\"").to_owned()
    }

    /// The text of `key` in the app's `Info.plist`; `None` when it is not there.
    pub(crate) fn plist_text(key: &str) -> Option<String> {
        let plist = read("Info.plist");
        let (_, after) = plist.split_once(&format!("<key>{key}</key>"))?;
        let (text, _) = after.trim_start().strip_prefix("<string>")?.split_once("</string>")?;
        Some(text.to_owned())
    }

    /// The part of `text` after the first `start` and before the first `end` that follows it.
    pub(crate) fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let (_, rest) = text.split_once(start).expect("the start marker is present");
        rest.split_once(end).expect("the end marker is present").0
    }

    /// The strings between `quote` marks in `text`, in order.
    pub(crate) fn quoted(text: &str, quote: char) -> Vec<String> {
        text.split(quote).skip(1).step_by(2).map(str::to_owned).collect()
    }

    /// The commands of `tauri::generate_handler!` in `src/lib.rs`: the last segment of each path
    /// (`commands::<name>`, `menu::<name>`).
    pub(crate) fn handler() -> BTreeSet<String> {
        let list = between(&read("src/lib.rs"), "generate_handler![", "]").to_owned();
        list.split(',')
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(|path| path.rsplit("::").next().unwrap_or_default().to_owned())
            .collect()
    }

    /// The `COMMANDS` array of `build.rs`.
    pub(crate) fn manifest() -> BTreeSet<String> {
        let build = read("build.rs");
        quoted(between(&build, "const COMMANDS: &[&str] = &[", "];"), '"').into_iter().collect()
    }

    /// The `permissions` of the default capability.
    pub(crate) fn permissions() -> Vec<String> {
        let capability = read("capabilities/default.json");
        quoted(between(&capability, "\"permissions\": [", "]"), '"')
    }

    /// The capability's permissions as command names (`allow-open-zone` is `open_zone`).
    pub(crate) fn granted() -> BTreeSet<String> {
        permissions().iter().filter_map(|id| id.strip_prefix("allow-")).map(|name| name.replace('-', "_")).collect()
    }

    /// `COMMANDS` of the UI's `ipc/commands.ts`: each key with its Rust name.
    fn ui_command_names() -> BTreeMap<String, String> {
        let ui = read("../ui/src/ipc/commands.ts");
        between(&ui, "export const COMMANDS = {", "} as const")
            .lines()
            .filter_map(|line| line.split_once(':'))
            .map(|(key, rust)| (key.trim().to_owned(), quoted(rust, '\'').remove(0)))
            .collect()
    }

    /// The right-hand sides of `COMMANDS` in the UI's `ipc/commands.ts`.
    pub(crate) fn ui_commands() -> BTreeSet<String> {
        ui_command_names().into_values().collect()
    }

    /// `snake_case` as the camelCase argument Tauri expects.
    fn camel_case(snake: &str) -> String {
        let mut words = snake.split('_');
        let first = words.next().unwrap_or_default().to_owned();
        words.fold(first, |mut name, word| {
            let mut letters = word.chars();
            name.extend(letters.next().map(|letter| letter.to_ascii_uppercase()));
            name.push_str(letters.as_str());
            name
        })
    }

    /// The text of `text` that follows its first `open` up to the matching `close`, nesting counted.
    fn balanced(text: &str, open: char, close: char) -> String {
        let mut depth = 0_usize;
        let mut inside = String::new();
        for letter in text.chars().skip_while(|letter| *letter != open) {
            if letter == close && depth == 1 {
                return inside;
            }
            if depth > 0 {
                inside.push(letter);
            }
            if letter == open {
                depth += 1;
            } else if letter == close {
                depth -= 1;
            }
        }
        // A source that never closes its bracket is not one of the repository's files.
        Vec::<String>::new().pop().expect("the bracket is closed")
    }

    /// The pieces of `list` between the commas that are outside any bracket, trimmed, none empty.
    fn top_level(list: &str) -> Vec<String> {
        let mut depth = 0_usize;
        let mut pieces = vec![String::new()];
        for letter in list.chars() {
            match letter {
                '<' | '(' | '{' | '[' => depth += 1,
                '>' | ')' | '}' | ']' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    pieces.push(String::new());
                    continue;
                }
                _ => {}
            }
            pieces.last_mut().expect("a piece is open").push(letter);
        }
        pieces.into_iter().map(|piece| piece.trim().to_owned()).filter(|piece| !piece.is_empty()).collect()
    }

    /// Each `pub(crate) fn` of `rust` (its signature joined over lines until its parentheses close) with its
    /// parameters but those Tauri injects (a type starting with `State<`, or `AppHandle`), each turned into camelCase.
    pub(crate) fn parameters_of(rust: &str) -> BTreeMap<String, BTreeSet<String>> {
        rust.split("pub(crate) fn ")
            .skip(1)
            .map(|rest| {
                let (name, signature) = rest.split_once('(').expect("a command has parameters");
                let parameters = balanced(&format!("({signature}"), '(', ')');
                let taken = top_level(&parameters)
                    .iter()
                    .filter_map(|parameter| parameter.split_once(':'))
                    .filter(|(_, kind)| !kind.trim().starts_with("State<") && kind.trim() != "AppHandle")
                    .map(|(parameter, _)| camel_case(parameter.trim()))
                    .collect();
                (name.trim().to_owned(), taken)
            })
            .collect()
    }

    /// The parameters of every command in `src/commands.rs` and of the handler's commands in `src/menu.rs`, in
    /// camelCase.
    pub(crate) fn command_parameters() -> BTreeMap<String, BTreeSet<String>> {
        let handled = handler();
        let mut parameters = parameters_of(&read("src/commands.rs"));
        parameters.extend(parameters_of(&read("src/menu.rs")).into_iter().filter(|(name, _)| handled.contains(name)));
        parameters
    }

    /// Each `call('<key>'` of `ts` with the keys of its `{ … }` (a `key: value` gives `key`, a shorthand gives
    /// itself; no object: none), keyed by the command's Rust name through `commands`.
    pub(crate) fn arguments_of(ts: &str, commands: &BTreeMap<String, String>) -> BTreeMap<String, BTreeSet<String>> {
        ts.split("call('")
            .skip(1)
            .map(|rest| {
                let (key, after) = rest.split_once('\'').expect("a call names its command");
                let sent = after
                    .split_once('{')
                    .filter(|(before, _)| !before.contains(')'))
                    .map(|(_, object)| balanced(&format!("{{{object}"), '{', '}'))
                    .map(|object| {
                        top_level(&object)
                            .into_iter()
                            .map(|entry| entry.split(':').next().unwrap_or_default().trim().to_owned())
                            .collect()
                    })
                    .unwrap_or_default();
                (commands.get(key).cloned().unwrap_or_else(|| key.to_owned()), sent)
            })
            .collect()
    }

    /// The arguments the UI's `ipc/index.ts` sends with each command.
    pub(crate) fn ui_arguments() -> BTreeMap<String, BTreeSet<String>> {
        arguments_of(&read("../ui/src/ipc/index.ts"), &ui_command_names())
    }

    /// One line per argument a command takes and the UI does not send, or the UI sends and the command does not
    /// take, sorted.
    pub(crate) fn argument_differences(
        rust: &BTreeMap<String, BTreeSet<String>>,
        ui: &BTreeMap<String, BTreeSet<String>>,
    ) -> Vec<String> {
        let none = BTreeSet::new();
        let mut lines = Vec::new();
        for command in rust.keys().chain(ui.keys()).collect::<BTreeSet<_>>() {
            let (taken, sent) = (rust.get(command).unwrap_or(&none), ui.get(command).unwrap_or(&none));
            lines.extend(
                taken
                    .difference(sent)
                    .map(|name| format!("{command}: the command takes {name}, the UI does not send it")),
            );
            lines.extend(
                sent.difference(taken)
                    .map(|name| format!("{command}: the UI sends {name}, the command does not take it")),
            );
        }
        lines.sort();
        lines
    }

    /// The names of the UI's `ThemeName` union.
    pub(crate) fn ui_themes() -> Vec<String> {
        quoted(between(&read("../ui/src/kit/theme-name.ts"), "export type ThemeName", ";"), '\'')
    }
}

#[cfg(test)]
mod negative {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::support::{
        argument_differences, arguments_of, capabilities, config, granted, handler, manifest, parameters_of,
        permissions, plist_text, ui_commands, ui_themes,
    };

    /// One line per name that some place lacks, naming the name and the place.
    fn differences(places: &[(&str, BTreeSet<String>)]) -> Vec<String> {
        let all: BTreeSet<&String> = places.iter().flat_map(|(_, names)| names).collect();
        all.into_iter()
            .flat_map(|name| {
                places
                    .iter()
                    .filter(|(_, names)| !names.contains(name))
                    .map(move |(place, _)| format!("{name} is missing in {place}"))
            })
            .collect()
    }

    #[test]
    fn the_capability_grants_only_the_drag_permissions() {
        let permissions = permissions();

        let foreign: Vec<_> = permissions.iter().filter(|id| !id.starts_with("allow-") || id.contains(':')).collect();

        assert_eq!(foreign, ["core:window:allow-start-dragging", "core:window:allow-internal-toggle-maximize"]);
    }

    #[test]
    fn both_window_configs_use_the_overlay_title_bar() {
        for file in ["tauri.conf.json", "tauri.dev.conf.json"] {
            let config = config(file);

            for wanted in ["\"titleBarStyle\": \"Overlay\"", "\"hiddenTitle\": true", "\"trafficLightPosition\""] {
                assert!(config.contains(wanted), "{file} lacks {wanted}");
            }
            for wanted in ["\"minWidth\": 900", "\"minHeight\": 600"] {
                assert!(config.contains(wanted), "{file} lacks {wanted}");
            }
            for banned in ["\"transparent\"", "\"macOSPrivateApi\""] {
                assert!(!config.contains(banned), "{file} holds {banned}");
            }
        }
    }

    #[test]
    fn the_base_config_ships_no_external_binary() {
        for file in ["tauri.conf.json", "tauri.dev.conf.json"] {
            assert!(!config(file).contains("externalBin"), "{file} names an external binary");
        }
    }

    #[test]
    fn the_csp_keeps_styles_to_the_apps_own_origin() {
        let config = config("tauri.conf.json");

        assert!(config.contains("style-src 'self';"), "style-src 'self' is gone");
    }

    #[test]
    fn no_capability_names_the_view_scheme() {
        let capabilities = capabilities();

        assert!(capabilities.iter().any(|(name, _)| name == "default.json"));
        for (name, text) in capabilities {
            for banned in ["view:", "\"remote\""] {
                assert!(!text.contains(banned), "{name} holds {banned}");
            }
        }
        for file in ["tauri.conf.json", "tauri.dev.conf.json", "tauri.bundle.conf.json"] {
            assert!(!config(file).contains("\"capabilities\""), "{file} holds a capability");
        }
    }

    #[test]
    fn a_made_up_difference_is_named() {
        let rust = parameters_of(
            "pub(crate) fn answer_question(engine: State<'_, Engine>, for_all: bool) -> Result<(), Refusal> {",
        );
        let commands = BTreeMap::from([("answerQuestion".to_owned(), "answer_question".to_owned())]);
        let ui = arguments_of("call('answerQuestion', { for_all })", &commands);

        assert_eq!(
            argument_differences(&rust, &ui),
            [
                "answer_question: the UI sends for_all, the command does not take it",
                "answer_question: the command takes forAll, the UI does not send it",
            ]
        );
    }

    #[test]
    fn a_state_or_app_handle_parameter_is_never_an_argument() {
        let rust = parameters_of(
            "pub(crate) fn subscribe(forwarder: State<'_, EventForwarder>, channel: Channel<Event>) {}\n\
             pub(crate) fn app_info(build: State<'_, BuildMode>) -> AppInfo {}\n\
             pub(crate) fn set_menu(app: AppHandle, state: State<'_, MenuState>, menu: NativeMenuBar) {",
        );

        assert_eq!(rust["subscribe"], BTreeSet::from(["channel".to_owned()]));
        assert!(rust["app_info"].is_empty());
        assert_eq!(rust["set_menu"], BTreeSet::from(["menu".to_owned()]));
    }

    #[test]
    fn every_command_is_in_the_handler_the_manifest_the_capability_and_the_ui() {
        let places = [
            ("the handler (src/lib.rs)", handler()),
            ("the manifest (build.rs)", manifest()),
            ("the capability", granted()),
            ("the UI's COMMANDS", ui_commands()),
        ];

        assert_eq!(differences(&places), Vec::<String>::new());
        assert_eq!(handler().len(), 63);
    }

    #[test]
    fn the_reasons_for_the_access_to_disks_are_not_empty() {
        for key in ["NSRemovableVolumesUsageDescription", "NSNetworkVolumesUsageDescription"] {
            let reason = plist_text(key);

            assert_eq!(reason.as_deref(), Some("To show and copy the files on this disk when you open it."), "{key}");
        }
    }

    #[test]
    fn the_ui_theme_names_match_the_core_themes() {
        let core: Vec<String> = commander_core::THEMES.iter().map(|theme| (*theme).to_owned()).collect();

        assert_eq!(ui_themes(), core);
    }
}

#[cfg(test)]
mod positive {
    use std::collections::BTreeSet;

    use crate::support::{
        argument_differences, between, command_parameters, config, identifier, quoted, run, ui_arguments,
    };

    fn names(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn every_command_takes_the_arguments_the_ui_sends() {
        let rust = command_parameters();

        assert_eq!(argument_differences(&rust, &ui_arguments()), Vec::<String>::new());
        assert_eq!(rust["answer_question"], names(&["answer", "forAll", "id", "values"]));
        assert_eq!(rust["subscribe"], names(&["channel"]));
        assert!(rust["app_info"].is_empty());
        assert_eq!(rust["set_menu"], names(&["menu"]));
    }

    #[test]
    fn the_app_has_the_view_scheme_and_the_navigation_hook() {
        let run = run();

        for wanted in ["view_channel::register(tauri::Builder::default())", ".plugin(links::links())"] {
            assert!(run.contains(wanted), "run() lacks {wanted}");
        }
    }

    #[test]
    fn both_policies_are_pinned() {
        let config = config("tauri.conf.json");

        assert_eq!(
            between(&config, "\"csp\": \"", "\""),
            "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data: view:; frame-src view:; \
             connect-src ipc: http://ipc.localhost; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"
        );
        assert_eq!(
            between(&config, "\"devCsp\": \"", "\""),
            "default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; \
             img-src 'self' data: view:; frame-src view:; connect-src ipc: http://ipc.localhost \
             ws://localhost:1420 http://localhost:1420; form-action 'none'; base-uri 'none'; frame-ancestors 'none'"
        );
        for file in ["tauri.dev.conf.json", "tauri.bundle.conf.json"] {
            assert!(!self::config(file).contains("csp"), "{file} changes a policy");
        }
    }

    #[test]
    fn the_bundle_overlay_ships_the_bridge() {
        let overlay = config("tauri.bundle.conf.json");

        assert_eq!(quoted(between(&overlay, "\"externalBin\": [", "]"), '"'), ["binaries/commander-control-bridge"]);
        assert_eq!(overlay.matches('"').count(), 6, "the overlay says nothing else: {overlay}");
    }

    #[test]
    fn the_development_identifier_is_the_release_one_dot_dev() {
        let release = identifier("tauri.conf.json");

        assert_eq!(identifier("tauri.dev.conf.json"), format!("{release}.dev"));
    }
}
