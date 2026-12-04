import type { ThemeKit } from '../../kit';

import { ActionBar } from './action-bar';
import { Confirm } from './confirm';
import { Dialog } from './dialog';
import { EntryRow } from './entry-row';
import { Frame } from './frame';
import './modern.css';
import { ModuleView } from './module-view';
import { Panel } from './panel';
import { Progress } from './progress';
import { StatusBar } from './status-bar';
import './tokens.css';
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
  StatusBar,
  ZoneTabs,
} satisfies ThemeKit;
