import { type ReactElement, useCallback, useEffect, useRef, useState } from 'react';

import type { KeyCommand, PanelId, SectionEditor } from '../ipc/bindings.generated';
import type { QuickSearchModel } from '../logic/models';
import type { NativeMenuApi } from '../logic/use-native-menu';

import { useI18n } from '../i18n';
import { useKit } from '../kit';
import {
  focusFilterField,
  useActionBar,
  useAgent,
  useBuildBanner,
  useButtonBar,
  useDivider,
  useFavouriteTabs,
  useFilter,
  useKeyEditor,
  useKeymap,
  useModuleViews,
  useNativeMenu,
  useNotice,
  useOperation,
  useOutcome,
  usePalette,
  usePanel,
  useQuestion,
  useQuickSearch,
  useQuickView,
  useSettingsModel,
  useUserCommands,
  useViewer,
  useViewerKeys,
  useZoneTabs,
} from '../logic';
import { useCore } from '../state/store';
import { useSettingsScreen } from './use-settings-screen';

/** The screen, laid out through the mounted kit; the logic hooks supply everything it draws. */
export function Screen({ themeNotice }: { readonly themeNotice: null | string }): ReactElement {
  const kit = useKit();
  const { t } = useI18n();
  const info = useCore((state) => state.appInfo);
  const actions = useActionBar();
  const agent = useAgent();
  const banner = useBuildBanner();
  const divider = useDivider();
  const notice = useNotice() ?? themeNotice;
  const operation = useOperation();
  const outcome = useOutcome();
  const views = useModuleViews();
  const question = useQuestion();
  const loaded = useCore((state) => state.settings !== null);
  // With the settings not loaded the gear opens nothing: no empty screen hides the panels, and the keys stay theirs.
  const settings = useSettingsScreen(loaded);

  // An operation that did nothing, and why, is told in a dialog (the core's choice); anything else in the strip.
  const outcomeDialog = outcome?.display === 'dialog' ? outcome : null;
  const outcomeStrip = outcome?.display === 'strip' ? outcome : null;

  const keysSection = useCore(
    (state) => state.settings?.sections.find((section) => section.editor === 'keys')?.id ?? null,
  );
  const { showSection } = settings;
  const showKeys = useCallback((): void => {
    if (keysSection !== null) {
      showSection(keysSection);
    }
  }, [keysSection, showSection]);

  const menu = useNativeMenu();
  const [paletteOpen, setPaletteOpen] = useState(false);
  // A question or an outcome's dialog that comes while the palette is open takes its place, and the palette is gone.
  const covered = question !== null || outcomeDialog !== null;
  if (paletteOpen && covered) {
    setPaletteOpen(false);
  }
  const paletteShown = paletteOpen && !covered;
  // A sheet of the UI's own is open: no key reaches the keymap nor the breakdown.
  const keysPaused = settings.open || covered || paletteShown;
  const viewer = useViewerSlot(keysPaused);
  const chosenRef = useRef<KeyCommand | null>(null);
  const choose = useCallback((command: KeyCommand): void => {
    chosenRef.current = command;
  }, []);
  // The panel whose filter bar was asked for (`quick-filter`), until it is closed.
  const [filterAsked, setFilterAsked] = useState<null | PanelId>(null);
  const askFilter = useCallback((panel: PanelId): void => {
    setFilterAsked(panel);
    // Asked again while its bar is shown: the field takes the focus back.
    focusFilterField(panel);
  }, []);
  const active = useCore((state) => state.snapshot?.active ?? 'left');
  const quickSearch = useQuickSearch(active);
  const closeFilter = useCallback((): void => {
    setFilterAsked(null);
  }, []);
  const openPalette = useCallback((): void => {
    setPaletteOpen(true);
  }, []);
  const closePalette = useCallback((): void => {
    setPaletteOpen(false);
  }, []);
  const { runCommand } = useKeymap({
    menu,
    onOpenPalette: openPalette,
    onOpenSettings: settings.show,
    onQuickFilter: askFilter,
    onQuickSearchKey: quickSearch.key,
    onShowKeys: showKeys,
    paused: keysPaused,
  });
  useViewerKeys({ paused: keysPaused });
  const palette = usePalette({ choose, close: closePalette, open: paletteShown });

  // A chosen command runs once the palette is closed and the keymap no longer paused: as its key would.
  useEffect(() => {
    if (chosenRef.current !== null && !paletteShown) {
      const command = chosenRef.current;

      chosenRef.current = null;
      runCommand(command);
    }
  }, [paletteShown, runCommand]);

  const bar = useButtonBar(runCommand);

  return (
    <kit.Frame
      actionBar={<kit.ActionBar actions={actions} />}
      agent={
        agent === null
          ? null
          : {
              log: (
                <kit.AgentLog
                  dropped={agent.log.dropped}
                  folded={agent.log.folded}
                  lines={agent.log.lines}
                  onToggle={agent.log.toggle}
                />
              ),
              mark: <kit.AgentMark onDisconnect={agent.disconnect} />,
            }
      }
      banner={banner}
      buttonBar={bar === null ? null : <kit.ButtonBar model={bar} />}
      divider={divider}
      left={
        <PanelSlot
          filterAsked={filterAsked === 'left'}
          id="left"
          onFilterClosed={closeFilter}
          paused={keysPaused}
          popup={menu.popup}
          quickSearch={active === 'left' ? quickSearch.model : null}
        />
      }
      notice={notice}
      operation={
        operation === null ? (
          outcomeStrip === null ? null : (
            <kit.Outcome outcome={outcomeStrip} />
          )
        ) : (
          <kit.Progress
            current={operation.current}
            detail={operation.detail}
            done={operation.done}
            label={operation.title}
            onCancel={operation.cancel}
            total={operation.total}
          />
        )
      }
      question={
        question === null ? (
          outcomeDialog === null ? (
            palette === null ? null : (
              <kit.Palette model={palette} />
            )
          ) : (
            <kit.OutcomeDialog outcome={outcomeDialog} />
          )
        ) : (
          <kit.Question question={question} />
        )
      }
      right={
        <PanelSlot
          filterAsked={filterAsked === 'right'}
          id="right"
          onFilterClosed={closeFilter}
          paused={keysPaused}
          popup={menu.popup}
          quickSearch={active === 'right' ? quickSearch.model : null}
        />
      }
      settings={
        settings.open ? <SettingsSlot close={settings.close} key={settings.opening} section={settings.section} /> : null
      }
      settingsButton={{ label: t('ui.kit.settings'), press: settings.toggle, pressed: settings.open }}
      title={
        info === null
          ? ''
          : t('ui.app.title', {
              name: { kind: 'text', value: info.name },
              version: { kind: 'text', value: info.version },
            })
      }
      viewer={viewer}
      views={views.map((view) => (
        <kit.ModuleView key={view.id} view={view} />
      ))}
    />
  );
}

function CommandsEditorSlot(): null | ReactElement {
  const kit = useKit();
  const model = useUserCommands();

  return model === null ? null : <kit.CommandsEditor model={model} />;
}

function editorFor(editor: null | SectionEditor): null | ReactElement {
  switch (editor) {
    case 'commands': {
      return <CommandsEditorSlot />;
    }
    case 'keys': {
      return <KeyEditorSlot />;
    }
    case null: {
      return null;
    }
  }
}

function KeyEditorSlot(): null | ReactElement {
  const kit = useKit();
  const model = useKeyEditor();

  return model === null ? null : <kit.KeyEditor model={model} />;
}

function PanelSlot({
  filterAsked,
  id,
  onFilterClosed,
  paused,
  popup,
  quickSearch,
}: {
  readonly filterAsked: boolean;
  readonly id: PanelId;
  readonly onFilterClosed: () => void;
  readonly paused: boolean;
  readonly popup: NativeMenuApi['popup'];
  readonly quickSearch: null | QuickSearchModel;
}): null | ReactElement {
  const kit = useKit();
  const panel = usePanel(id, popup, paused);
  const tabs = useZoneTabs(id, popup);
  const favourites = useFavouriteTabs(id, popup);
  const filter = useFilter(id, filterAsked, onFilterClosed);
  const quick = useQuickView(id);

  if (panel === null) {
    return null;
  }

  return (
    <kit.Panel
      cover={quick === null ? null : <kit.Viewer model={quick} />}
      filterBar={filter === null ? null : <kit.FilterBar model={filter} />}
      panel={panel}
      quickSearch={quickSearch === null ? null : <kit.QuickSearch model={quickSearch} />}
      zoneTabs={
        <kit.ZoneTabs
          addLabel={favourites.addLabel}
          favourites={favourites.tabs}
          favouritesReadOnly={favourites.readOnly}
          freeSpace={panel.freeSpace}
          onAdd={favourites.add}
          onMove={favourites.move}
          tabs={tabs}
        />
      }
    />
  );
}

// Mounted on each opening, so the screen starts on the first section with an empty query.
function SettingsSlot({
  close,
  section,
}: {
  readonly close: () => void;
  readonly section: null | string;
}): null | ReactElement {
  const kit = useKit();
  const model = useSettingsModel({ close, initialSection: section });

  return model === null ? null : <kit.SettingsScreen editor={editorFor(model.page?.editor ?? null)} model={model} />;
}

// The viewer while it is open, else `null`, so that the frame knows the panels are covered.
function useViewerSlot(paused: boolean): null | ReactElement {
  const kit = useKit();
  const model = useViewer({ paused });

  return model === null ? null : <kit.Viewer model={model} />;
}
