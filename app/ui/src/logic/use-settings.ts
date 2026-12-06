import type { SettingView } from '../ipc/bindings.generated';
import type { SettingRowModel } from './models';

import { useI18n } from '../i18n';
import { updateSetting } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

/** The settings the sheet lists: the shown choices and toggles, in the core's order, with the core's texts resolved. */
export const useSettings = (): null | readonly SettingRowModel[] => {
  const settings = useCore((state) => state.settings);
  const send = useSend();
  const { tText } = useI18n();

  if (settings === null) {
    return null;
  }

  const row = (setting: SettingView): null | SettingRowModel => {
    const { key, value } = setting;
    const base = {
      key,
      label: tText(setting.label),
      problem: setting.problem === null ? null : tText(setting.problem.text),
    };
    const change = (next: boolean | string): void => {
      if (next !== value) {
        send(() => updateSetting({ key, value: next }));
      }
    };

    if (setting.kind.kind === 'choice' && typeof value === 'string') {
      const options = setting.options.map((option) => ({ label: tText(option.label), value: option.value }));

      return { ...base, control: { choose: change, kind: 'choice', options, value } };
    }

    if (setting.kind.kind === 'toggle' && typeof value === 'boolean') {
      return { ...base, control: { kind: 'toggle', set: change, value } };
    }

    return null;
  };

  return settings.settings
    .filter((setting) => setting.shown)
    .map(row)
    .filter((model): model is SettingRowModel => model !== null);
};
