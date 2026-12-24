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
import { FilterBar } from './filter-bar';
import { FindBar } from './find-bar';
import { Frame } from './frame';
import { HexRows } from './hex-rows';
import './modern.css';
import './zone-tabs.css';
import './controls.css';
import './dialogs.css';
import './settings-screen.css';
import './code.css';
import './key-editor.css';
import './operation.css';
import './button-bar.css';
import './breakdown.css';
import './picker.css';
import './viewer.css';
import './picture.css';
import './text-rows.css';
import './hex-rows.css';
import './table.css';
import './tree.css';
import './markdown.css';
import './html-page.css';
import './find-bar.css';
import { HtmlPage } from './html-page';
import { KeyEditor } from './key-editor';
import { MarkdownPage } from './markdown-page';
import { ModuleView } from './module-view';
import { Outcome } from './outcome';
import { OutcomeDialog } from './outcome-dialog';
import { Palette } from './palette';
import { Panel } from './panel';
import { Picker } from './picker';
import { Picture } from './picture';
import { Progress } from './progress';
import { Question } from './question';
import { QuickSearch } from './quick-search';
import { SettingsScreen } from './settings-screen';
import { StatusBar } from './status-bar';
import { Table } from './table';
import { TextRows } from './text-rows';
import { Tree } from './tree';
import { Viewer } from './viewer';
import { ViewerInfo } from './viewer-info';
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
  FilterBar,
  FindBar,
  Frame,
  HexRows,
  HtmlPage,
  KeyEditor,
  MarkdownPage,
  ModuleView,
  name: 'modern',
  Outcome,
  OutcomeDialog,
  Palette,
  Panel,
  Picker,
  Picture,
  Progress,
  Question,
  QuickSearch,
  SettingsScreen,
  StatusBar,
  Table,
  TextRows,
  Tree,
  Viewer,
  ViewerInfo,
  ZoneTabs,
} satisfies ThemeKit;
