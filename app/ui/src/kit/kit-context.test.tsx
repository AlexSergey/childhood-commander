import type { ReactElement, ReactNode } from 'react';

import { renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ThemeKit } from './contract';

import { KitProvider, useKit } from './kit-context';

const nothing = (): null => null;

const kit = {
  ActionBar: nothing,
  AgentLog: nothing,
  AgentMark: nothing,
  Breakdown: nothing,
  ButtonBar: nothing,
  CommandsEditor: nothing,
  Dialog: nothing,
  EntryRow: nothing,
  FilterBar: nothing,
  FindBar: nothing,
  Frame: nothing,
  HexRows: nothing,
  HtmlPage: nothing,
  KeyEditor: nothing,
  MarkdownPage: nothing,
  ModuleView: nothing,
  name: 'modern',
  Outcome: nothing,
  OutcomeDialog: nothing,
  Palette: nothing,
  Panel: nothing,
  Picker: nothing,
  Picture: nothing,
  Progress: nothing,
  Question: nothing,
  QuickSearch: nothing,
  SettingsScreen: nothing,
  StatusBar: nothing,
  Table: nothing,
  TextRows: nothing,
  Tree: nothing,
  Viewer: nothing,
  ViewerInfo: nothing,
  ZoneTabs: nothing,
} satisfies ThemeKit;

describe('useKit', () => {
  describe('negative cases', () => {
    it('throws outside a KitProvider', () => {
      const error = vi.spyOn(console, 'error').mockImplementation(() => undefined);

      expect(() => renderHook(() => useKit())).toThrow('KitProvider');
      error.mockRestore();
    });
  });

  describe('positive cases', () => {
    it('gives the provided kit', () => {
      const wrapper = ({ children }: { readonly children: ReactNode }): ReactElement => (
        <KitProvider kit={kit}>{children}</KitProvider>
      );
      const { result } = renderHook(() => useKit(), { wrapper });

      expect(result.current).toBe(kit);
    });
  });
});
