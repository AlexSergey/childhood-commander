import type { ThemeKit } from '../../kit';

import './tokens/primitive.css';
import './tokens/semantic.css';
import './tokens/motion.css';
import './base/typography.css';
import { ActionBar } from './action-bar';
import { Dialog } from './dialog';
import { EntryRow } from './entry-row';
import { Frame } from './frame';
import './modern.css';
import './controls.css';
import './dialogs.css';
import './settings-screen.css';
import './operation.css';
import { ModuleView } from './module-view';
import { Outcome } from './outcome';
import { OutcomeDialog } from './outcome-dialog';
import { Panel } from './panel';
import { Progress } from './progress';
import { Question } from './question';
import { SettingsScreen } from './settings-screen';
import { StatusBar } from './status-bar';
import { ZoneTabs } from './zone-tabs';

/** The first kit: a dark, plain list layout. */
export const modernKit = {
  ActionBar,
  Dialog,
  EntryRow,
  Frame,
  ModuleView,
  name: 'modern',
  Outcome,
  OutcomeDialog,
  Panel,
  Progress,
  Question,
  SettingsScreen,
  StatusBar,
  ZoneTabs,
} satisfies ThemeKit;
