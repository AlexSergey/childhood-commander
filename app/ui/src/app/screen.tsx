import type { ReactElement } from 'react';

import type { PanelId } from '../ipc/bindings.generated';

import { useI18n } from '../i18n';
import { useKit } from '../kit';
import {
  useActionBar,
  useBuildBanner,
  useDivider,
  useKeymap,
  useModuleViews,
  useNotice,
  useOperation,
  useOutcome,
  usePanel,
  useQuestion,
  useSettingsModel,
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

  useKeymap({
    onOpenSettings: settings.show,
    paused: settings.open || question !== null || outcomeDialog !== null,
  });

  return (
    <kit.Frame
      actionBar={<kit.ActionBar actions={actions} />}
      banner={banner}
      divider={divider}
      left={<PanelSlot id="left" />}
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
          outcomeDialog === null ? null : (
            <kit.OutcomeDialog outcome={outcomeDialog} />
          )
        ) : (
          <kit.Question question={question} />
        )
      }
      right={<PanelSlot id="right" />}
      settings={settings.open ? <SettingsSlot close={settings.close} /> : null}
      settingsButton={{ label: t('ui.kit.settings'), press: settings.toggle, pressed: settings.open }}
      title={
        info === null
          ? ''
          : t('ui.app.title', {
              name: { kind: 'text', value: info.name },
              version: { kind: 'text', value: info.version },
            })
      }
      views={views.map((view) => (
        <kit.ModuleView key={view.id} view={view} />
      ))}
    />
  );
}

function PanelSlot({ id }: { readonly id: PanelId }): null | ReactElement {
  const kit = useKit();
  const panel = usePanel(id);
  const tabs = useZoneTabs(id);

  if (panel === null) {
    return null;
  }

  return <kit.Panel panel={panel} zoneTabs={<kit.ZoneTabs freeSpace={panel.freeSpace} tabs={tabs} />} />;
}

// Mounted on each opening, so the screen starts on the first section with an empty query.
function SettingsSlot({ close }: { readonly close: () => void }): null | ReactElement {
  const kit = useKit();
  const model = useSettingsModel({ close });

  return model === null ? null : <kit.SettingsScreen model={model} />;
}
