// The Rust names of the commands (`#[tauri::command]` in app/tauri), the only place they are spelled.
export const COMMANDS = {
  activatePanel: 'activate_panel',
  answerQuestion: 'answer_question',
  appInfo: 'app_info',
  cancelOperation: 'cancel_operation',
  closeView: 'close_view',
  getDictionary: 'get_dictionary',
  getSettings: 'get_settings',
  hello: 'hello',
  moveCursor: 'move_cursor',
  openAncestor: 'open_ancestor',
  openEntry: 'open_entry',
  openParent: 'open_parent',
  openZone: 'open_zone',
  runAction: 'run_action',
  selectByMask: 'select_by_mask',
  showRows: 'show_rows',
  subscribe: 'subscribe',
  toggleSelect: 'toggle_select',
  updateSetting: 'update_setting',
} as const;

export type CommandKey = keyof typeof COMMANDS;
