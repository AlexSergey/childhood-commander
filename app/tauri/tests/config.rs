//! The app's commands are spelled in four places; they must agree, and the UI's theme names must match the core's.
//! Every file is read as text from the repository.

#[cfg(test)]
mod support {
    use std::collections::BTreeSet;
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

    /// The value of `"identifier": "…"` in the Tauri config `file`.
    pub(crate) fn identifier(file: &str) -> String {
        between(&config(file), "\"identifier\": \"", "\"").to_owned()
    }

    /// The part of `text` after the first `start` and before the first `end` that follows it.
    fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let (_, rest) = text.split_once(start).expect("the start marker is present");
        rest.split_once(end).expect("the end marker is present").0
    }

    /// The strings between `quote` marks in `text`, in order.
    fn quoted(text: &str, quote: char) -> Vec<String> {
        text.split(quote).skip(1).step_by(2).map(str::to_owned).collect()
    }

    /// The commands of `tauri::generate_handler!` in `src/lib.rs`: the `commands::<name>` paths.
    pub(crate) fn handler() -> BTreeSet<String> {
        let list = between(&read("src/lib.rs"), "generate_handler![", "]").to_owned();
        list.split("commands::")
            .skip(1)
            .map(|rest| rest.split([',', '\n']).next().unwrap_or_default().trim().to_owned())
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

    /// The right-hand sides of `COMMANDS` in the UI's `ipc/commands.ts`.
    pub(crate) fn ui_commands() -> BTreeSet<String> {
        let ui = read("../ui/src/ipc/commands.ts");
        quoted(between(&ui, "export const COMMANDS = {", "} as const"), '\'').into_iter().collect()
    }

    /// The names of the UI's `ThemeName` union.
    pub(crate) fn ui_themes() -> Vec<String> {
        quoted(between(&read("../ui/src/kit/theme-name.ts"), "export type ThemeName", ";"), '\'')
    }
}

#[cfg(test)]
mod negative {
    use std::collections::BTreeSet;

    use crate::support::{config, granted, handler, manifest, permissions, ui_commands, ui_themes};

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
    fn the_capability_grants_only_the_drag_permission() {
        let permissions = permissions();

        let foreign: Vec<_> = permissions.iter().filter(|id| !id.starts_with("allow-") || id.contains(':')).collect();

        assert_eq!(foreign, ["core:window:allow-start-dragging"]);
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
    fn the_csp_keeps_styles_to_the_apps_own_origin() {
        let config = config("tauri.conf.json");

        assert!(config.contains("style-src 'self';"), "style-src 'self' is gone");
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
        assert_eq!(handler().len(), 17);
    }

    #[test]
    fn the_ui_theme_names_match_the_core_themes() {
        let core: Vec<String> = commander_core::THEMES.iter().map(|theme| (*theme).to_owned()).collect();

        assert_eq!(ui_themes(), core);
    }
}

#[cfg(test)]
mod positive {
    use crate::support::identifier;

    #[test]
    fn the_development_identifier_is_the_release_one_dot_dev() {
        let release = identifier("tauri.conf.json");

        assert_eq!(identifier("tauri.dev.conf.json"), format!("{release}.dev"));
    }
}
