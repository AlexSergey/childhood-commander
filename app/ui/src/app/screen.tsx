import type { ReactElement } from 'react';

import type { PanelId } from '../ipc/bindings.generated';

import { useI18n } from '../i18n';
import { useKit } from '../kit';
import {
  useActionBar,
  useDivider,
  useKeymap,
  useModuleViews,
  useNotice,
  useOperation,
  usePanel,
  useSettings,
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
  const divider = useDivider();
  const notice = useNotice() ?? themeNotice;
  const operation = useOperation();
  const views = useModuleViews();
  const rows = useSettings();
  const sheet = useSettingsScreen();

  useKeymap({ onOpenSettings: sheet.show, paused: sheet.open });

  return (
    <kit.Frame
      actionBar={<kit.ActionBar actions={actions} />}
      divider={divider}
      left={<PanelSlot id="left" />}
      notice={notice}
      operation={
        operation === null ? null : (
          <kit.Progress
            done={operation.done}
            label={operation.label}
            onCancel={operation.cancel}
            total={operation.total}
          />
        )
      }
      right={<PanelSlot id="right" />}
      settings={
        sheet.open ? <kit.SettingsSheet onClose={sheet.close} rows={rows ?? []} title={t('ui.settings.title')} /> : null
      }
      settingsButton={{ label: t('ui.kit.settings'), open: sheet.show }}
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
