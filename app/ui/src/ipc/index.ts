import { invoke } from '@tauri-apps/api/core';

import type { AppInfo } from './bindings.generated';

// The only module that talks to the Rust core: every command is typed here, components never call `invoke`.

// The Rust names of the commands (`#[tauri::command]` in app/tauri), the only place they are spelled.
export const COMMANDS = {
  appInfo: 'app_info',
} as const;

export type CommandKey = keyof typeof COMMANDS;

export const getAppInfo = (): Promise<AppInfo> => invoke<AppInfo>(COMMANDS.appInfo);
