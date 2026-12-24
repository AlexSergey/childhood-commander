import type { SettingValue } from '../ipc/bindings.generated';

import { type CoreStore, useCore } from '../state/store';

/** The value of the setting `key` in `state`; `null` until the settings are loaded. */
export const settingValue = ({ settings }: ReturnType<CoreStore['getState']>, key: string): null | SettingValue =>
  settings?.settings.find((setting) => setting.key === key)?.value ?? null;

/** The value of the setting `key`; `null` until the settings are loaded. */
export const useSettingValue = (key: string): null | SettingValue => useCore((state) => settingValue(state, key));
