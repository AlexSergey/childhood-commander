// The Rust names of the commands (`#[tauri::command]` in app/tauri), the only place they are spelled.
export const COMMANDS = {
  activatePanel: 'activate_panel',
  appInfo: 'app_info',
  cancelOperation: 'cancel_operation',
  closeView: 'close_view',
  getDictionary: 'get_dictionary',
  getSettings: 'get_settings',
  hello: 'hello',
  moveCursor: 'move_cursor',
  openEntry: 'open_entry',
  openZone: 'open_zone',
  runAction: 'run_action',
  subscribe: 'subscribe',
  toggleSelect: 'toggle_select',
  updateSetting: 'update_setting',
} as const;

export type CommandKey = keyof typeof COMMANDS;
