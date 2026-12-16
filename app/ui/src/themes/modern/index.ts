import type { ThemeKit } from '../../kit';

import './tokens/primitive.css';
import './tokens/semantic.css';
import './tokens/motion.css';
import './base/typography.css';
import { ActionBar } from './action-bar';
import { AgentLog } from './agent-log';
import { AgentMark } from './agent-mark';
import { Breakdown } from './breakdown';
import { ButtonBar } from './button-bar';
import { CommandsEditor } from './commands-editor';
import { Dialog } from './dialog';
import { EntryRow } from './entry-row';
import { Frame } from './frame';
import { KeyEditor } from './key-editor';
import './modern.css';
import './zone-tabs.css';
import './controls.css';
import './dialogs.css';
import './settings-screen.css';
import './key-editor.css';
import './operation.css';
import './button-bar.css';
import './breakdown.css';
import { ModuleView } from './module-view';
import { Outcome } from './outcome';
import { OutcomeDialog } from './outcome-dialog';
import { Palette } from './palette';
import { Panel } from './panel';
import { Progress } from './progress';
import { Question } from './question';
import { SettingsScreen } from './settings-screen';
import { StatusBar } from './status-bar';
import { ZoneTabs } from './zone-tabs';

/** The first kit: a dark, plain list layout. */
export const modernKit = {
  ActionBar,
  AgentLog,
  AgentMark,
  Breakdown,
  ButtonBar,
  CommandsEditor,
  Dialog,
  EntryRow,
  Frame,
  KeyEditor,
  ModuleView,
  name: 'modern',
  Outcome,
  OutcomeDialog,
  Palette,
  Panel,
  Progress,
  Question,
  SettingsScreen,
  StatusBar,
  ZoneTabs,
} satisfies ThemeKit;
