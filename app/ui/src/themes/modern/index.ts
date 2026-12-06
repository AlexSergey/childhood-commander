import type { ThemeKit } from '../../kit';

import './tokens/primitive.css';
import './tokens/semantic.css';
import './tokens/motion.css';
import './base/typography.css';
import { ActionBar } from './action-bar';
import { Confirm } from './confirm';
import { Dialog } from './dialog';
import { EntryRow } from './entry-row';
import { Frame } from './frame';
import './modern.css';
import './settings-sheet.css';
import { ModuleView } from './module-view';
import { Panel } from './panel';
import { Progress } from './progress';
import { SettingsSheet } from './settings-sheet';
import { StatusBar } from './status-bar';
import { ZoneTabs } from './zone-tabs';

/** The first kit: a dark, plain list layout. */
export const modernKit = {
  ActionBar,
  Confirm,
  Dialog,
  EntryRow,
  Frame,
  ModuleView,
  name: 'modern',
  Panel,
  Progress,
  SettingsSheet,
  StatusBar,
  ZoneTabs,
} satisfies ThemeKit;
