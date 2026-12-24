//! The TypeScript types of the IPC, generated from the core's Rust types into `app/ui/src/ipc/bindings.generated.ts`.
//!
//! The file is the output of `ts-rs` as it is: one declaration per type, in the order of `declarations()`, each with
//! its doc comment. `Prettier` and `ESLint` skip `*.generated.ts`, so the test compares the file byte for byte.
//! `UPDATE_BINDINGS=1 cargo nextest run -p commander-app --test bindings` rewrites it; the diff is reviewed before
//! commit, like a golden file.

#[cfg(test)]
mod support {
    use std::path::PathBuf;

    use commander_core::{
        ActionId, ActionView, AgentLine, AgentOutcome, AgentPlace, AgentSessionId, AgentView, Align, AlwaysAskedView,
        Answer, AnswerKey, AppInfo, Applies, Arg, Block, BreakdownLine, BreakdownOthers, BreakdownRequest,
        BreakdownView, BrowseStep, BrowseView, BuildMode, Button, ButtonBarView, ButtonDraft, ButtonId, ButtonSymbol,
        ButtonView, ByteSize, CancelShown, ChoiceOption, ChordView, CopyWhat, CursorAt, CursorMove, DeleteMode,
        Dictionary, Document, DocumentItem, EntryId, EntryKind, EntryView, Event, FactView, FavouriteAct,
        FavouriteEdit, FavouriteId, FavouriteKind, FavouriteTabView, FavouritesView, FieldAnswer, FieldId,
        FieldProblem, FieldValue, FieldView, FieldViewKind, FilterRequest, FilterView, FindHow, FindQuery, FindState,
        FindView, FolderArg, ForAll, FunctionKeys, HexBody, HexRow, Inline, InlineStyle, ItemFacts, KeyBinding,
        KeyChord, KeyCommand, KeyContext, KeyEditorView, KeyRow, KeymapEdit, LineEndings, LineKind, ListItem,
        ListingState, Locale, MaskMode, Menu, MenuBar, MenuId, MenuItem, Modifier, ModuleId, ModuleView, NativeItem,
        NativeMenu, NativeMenuBar, Newer, OpenedBy, OperationId, OperationKind, OperationOutcome, OperationProgress,
        OperationReport, OperationView, OutcomeDisplay, OutlineItem, Output, PaletteEntry, PanelId, PanelView,
        PathStart, PathView, Phase, PickTarget, PickerItemId, PickerItemKind, PickerItemView, PickerKind,
        PickerRequest, PickerView, Place, PlaceState, Placeholder, PlaceholderView, ProgressView, QuestionBody,
        QuestionId, QuestionView, Refusal, RefusedView, ReportLine, RowWindow, RunnableView, SectionEditor, SelectHow,
        SelectRequest, SettingKind, SettingOption, SettingProblem, SettingProblemView, SettingSectionKind,
        SettingSectionView, SettingUpdate, SettingValue, SettingView, SettingsFile, SettingsNotice, SettingsView,
        Shape, SizeScope, SizeView, Snapshot, Sort, SortDirection, SortKey, Space, Structured, SystemItem, TableBody,
        TableColumn, TableRow, TableSort, Text, TextArg, TextBody, TextKey, TextPoint, TextRange, TextRow, Timestamp,
        Tone, Transfer, TreeBody, TreeKind, TreeRow, UserCommand, UserCommandDraft, UserCommandId, UserCommandsEdit,
        UserCommandsView, ViewBody, ViewId, ViewerAct, ViewerBody, ViewerId, ViewerMode, ViewerPlace, ViewerRequest,
        ViewerView, VolumeKind, VolumeView, Why, ZoneAct, ZoneId, ZoneKind, ZoneParts, ZoneView,
    };
    use ts_rs::{Config, TS, TypeVisitor};

    /// One listed type: its name, its declaration and the names of the types it refers to.
    pub(crate) struct Listed {
        pub(crate) name: String,
        pub(crate) declaration: String,
        pub(crate) dependencies: Vec<String>,
    }

    struct Names<'a> {
        config: &'a Config,
        found: Vec<String>,
    }

    impl TypeVisitor for Names<'_> {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            // Built-in containers (such as a map) have no name of their own; their parameters are visited too.
            if T::output_path().is_some() {
                self.found.push(T::ident(self.config));
            }
        }
    }

    fn listed<T: TS + 'static>(config: &Config) -> Listed {
        let mut names = Names { config, found: Vec::new() };
        T::visit_dependencies(&mut names);
        Listed {
            name: T::ident(config),
            declaration: format!("{}export {}", T::docs().unwrap_or_default(), T::decl(config)),
            dependencies: names.found,
        }
    }

    /// Every type the IPC carries, in the order of the generated file.
    #[expect(clippy::too_many_lines, reason = "one line per type the IPC carries")]
    pub(crate) fn listed_types() -> Vec<Listed> {
        let config = Config::new();
        vec![
            listed::<AppInfo>(&config),
            listed::<BuildMode>(&config),
            listed::<PanelId>(&config),
            listed::<EntryId>(&config),
            listed::<ZoneId>(&config),
            listed::<ViewId>(&config),
            listed::<OperationId>(&config),
            listed::<ModuleId>(&config),
            listed::<ActionId>(&config),
            listed::<ByteSize>(&config),
            listed::<Timestamp>(&config),
            listed::<TextKey>(&config),
            listed::<TextArg>(&config),
            listed::<Text>(&config),
            listed::<Locale>(&config),
            listed::<ZoneKind>(&config),
            listed::<Space>(&config),
            listed::<ZoneParts>(&config),
            listed::<VolumeKind>(&config),
            listed::<ZoneAct>(&config),
            listed::<VolumeView>(&config),
            listed::<ZoneView>(&config),
            listed::<PathStart>(&config),
            listed::<PathView>(&config),
            listed::<EntryKind>(&config),
            listed::<SizeView>(&config),
            listed::<BreakdownLine>(&config),
            listed::<BreakdownOthers>(&config),
            listed::<BreakdownRequest>(&config),
            listed::<BreakdownView>(&config),
            listed::<ViewerId>(&config),
            listed::<ViewerMode>(&config),
            listed::<BrowseStep>(&config),
            listed::<ViewerPlace>(&config),
            listed::<FindHow>(&config),
            listed::<FindQuery>(&config),
            listed::<ViewerRequest>(&config),
            listed::<FactView>(&config),
            listed::<TextPoint>(&config),
            listed::<CopyWhat>(&config),
            listed::<TextRow>(&config),
            listed::<LineEndings>(&config),
            listed::<TextBody>(&config),
            listed::<HexRow>(&config),
            listed::<HexBody>(&config),
            listed::<TableColumn>(&config),
            listed::<TableRow>(&config),
            listed::<TableSort>(&config),
            listed::<TableBody>(&config),
            listed::<TreeKind>(&config),
            listed::<TreeRow>(&config),
            listed::<TreeBody>(&config),
            listed::<Align>(&config),
            listed::<InlineStyle>(&config),
            listed::<Inline>(&config),
            listed::<DocumentItem>(&config),
            listed::<Block>(&config),
            listed::<OutlineItem>(&config),
            listed::<Document>(&config),
            listed::<ViewerBody>(&config),
            listed::<BrowseView>(&config),
            listed::<FindState>(&config),
            listed::<FindView>(&config),
            listed::<ViewerView>(&config),
            listed::<EntryView>(&config),
            listed::<SortKey>(&config),
            listed::<SortDirection>(&config),
            listed::<Sort>(&config),
            listed::<ListingState>(&config),
            listed::<RowWindow>(&config),
            listed::<CursorAt>(&config),
            listed::<FavouriteId>(&config),
            listed::<PanelView>(&config),
            listed::<CursorMove>(&config),
            listed::<Modifier>(&config),
            listed::<KeyChord>(&config),
            listed::<MaskMode>(&config),
            listed::<Place>(&config),
            listed::<PickerKind>(&config),
            listed::<PickTarget>(&config),
            listed::<PickerItemId>(&config),
            listed::<PickerItemKind>(&config),
            listed::<PlaceState>(&config),
            listed::<PickerItemView>(&config),
            listed::<PickerView>(&config),
            listed::<PickerRequest>(&config),
            listed::<FavouriteKind>(&config),
            listed::<FavouriteTabView>(&config),
            listed::<FavouritesView>(&config),
            listed::<FavouriteEdit>(&config),
            listed::<SelectHow>(&config),
            listed::<SelectRequest>(&config),
            listed::<SizeScope>(&config),
            listed::<UserCommandId>(&config),
            listed::<KeyCommand>(&config),
            listed::<ViewerAct>(&config),
            listed::<KeyBinding>(&config),
            listed::<KeyContext>(&config),
            listed::<ChordView>(&config),
            listed::<KeyRow>(&config),
            listed::<KeyEditorView>(&config),
            listed::<KeymapEdit>(&config),
            listed::<Applies>(&config),
            listed::<Tone>(&config),
            listed::<QuestionId>(&config),
            listed::<AnswerKey>(&config),
            listed::<Answer>(&config),
            listed::<ForAll>(&config),
            listed::<CancelShown>(&config),
            listed::<Transfer>(&config),
            listed::<DeleteMode>(&config),
            listed::<ItemFacts>(&config),
            listed::<Newer>(&config),
            listed::<Why>(&config),
            listed::<RefusedView>(&config),
            listed::<OpenedBy>(&config),
            listed::<QuestionBody>(&config),
            listed::<TextRange>(&config),
            listed::<ChoiceOption>(&config),
            listed::<FieldId>(&config),
            listed::<FieldViewKind>(&config),
            listed::<FilterView>(&config),
            listed::<FilterRequest>(&config),
            listed::<FieldView>(&config),
            listed::<FieldProblem>(&config),
            listed::<FieldValue>(&config),
            listed::<FieldAnswer>(&config),
            listed::<QuestionView>(&config),
            listed::<AgentPlace>(&config),
            listed::<AgentSessionId>(&config),
            listed::<AgentLine>(&config),
            listed::<AgentOutcome>(&config),
            listed::<AgentView>(&config),
            listed::<ListItem>(&config),
            listed::<ProgressView>(&config),
            listed::<ViewBody>(&config),
            listed::<ModuleView>(&config),
            listed::<OperationKind>(&config),
            listed::<Phase>(&config),
            listed::<OperationProgress>(&config),
            listed::<LineKind>(&config),
            listed::<ReportLine>(&config),
            listed::<OperationReport>(&config),
            listed::<OperationOutcome>(&config),
            listed::<OutcomeDisplay>(&config),
            listed::<OperationView>(&config),
            listed::<Shape>(&config),
            listed::<SettingKind>(&config),
            listed::<Structured>(&config),
            listed::<SettingValue>(&config),
            listed::<SettingProblem>(&config),
            listed::<SettingProblemView>(&config),
            listed::<SettingOption>(&config),
            listed::<SettingsFile>(&config),
            listed::<SettingView>(&config),
            listed::<SettingSectionKind>(&config),
            listed::<SectionEditor>(&config),
            listed::<SettingSectionView>(&config),
            listed::<SettingsNotice>(&config),
            listed::<AlwaysAskedView>(&config),
            listed::<SettingsView>(&config),
            listed::<SettingUpdate>(&config),
            listed::<Arg>(&config),
            listed::<Placeholder>(&config),
            listed::<FolderArg>(&config),
            listed::<Output>(&config),
            listed::<UserCommand>(&config),
            listed::<UserCommandDraft>(&config),
            listed::<PlaceholderView>(&config),
            listed::<Button>(&config),
            listed::<ButtonId>(&config),
            listed::<ButtonSymbol>(&config),
            listed::<ButtonDraft>(&config),
            listed::<ButtonView>(&config),
            listed::<ButtonBarView>(&config),
            listed::<RunnableView>(&config),
            listed::<UserCommandsView>(&config),
            listed::<UserCommandsEdit>(&config),
            listed::<ActionView>(&config),
            listed::<FunctionKeys>(&config),
            listed::<MenuId>(&config),
            listed::<PaletteEntry>(&config),
            listed::<SystemItem>(&config),
            listed::<FavouriteAct>(&config),
            listed::<MenuItem>(&config),
            listed::<Menu>(&config),
            listed::<MenuBar>(&config),
            listed::<NativeItem>(&config),
            listed::<NativeMenu>(&config),
            listed::<NativeMenuBar>(&config),
            listed::<Snapshot>(&config),
            listed::<Event>(&config),
            listed::<Refusal>(&config),
            listed::<Dictionary>(&config),
        ]
    }

    /// The whole generated file: the header and every declaration.
    pub(crate) fn bindings() -> String {
        let declarations: Vec<String> = listed_types().into_iter().map(|listed| listed.declaration).collect();
        let header = "// Generated by app/tauri/tests/bindings.rs from the core's Rust types. Do not edit by hand.\n";
        format!("{header}\n{}\n", declarations.join("\n\n"))
    }

    pub(crate) fn path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../ui/src/ipc/bindings.generated.ts")
    }
}

#[cfg(test)]
mod negative {
    use crate::support::listed_types;

    #[test]
    fn no_listed_type_names_an_unlisted_one() {
        let types = listed_types();
        let names: Vec<&str> = types.iter().map(|listed| listed.name.as_str()).collect();

        for listed in &types {
            for dependency in &listed.dependencies {
                assert!(
                    names.contains(&dependency.as_str()),
                    "{} names {dependency}, which is not in the bindings list",
                    listed.name
                );
            }
        }
    }
}

#[cfg(test)]
mod positive {
    use crate::support::{bindings, path};

    #[test]
    fn the_generated_bindings_are_up_to_date() {
        let expected = bindings();

        if std::env::var_os("UPDATE_BINDINGS").is_some() {
            std::fs::write(path(), &expected).unwrap();
        }
        assert_eq!(std::fs::read_to_string(path()).unwrap(), expected);
    }
}
