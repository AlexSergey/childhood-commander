import { act, renderHook } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { TextBody } from '../ipc/bindings.generated';
import type { TextFootModel } from './models';

import { calls, mockCore } from '../ipc/mock';
import { coreWrapper, storeWith } from '../test/core-wrapper';
import { snapshot, text, textBody, viewerView } from '../test/fixtures';
import { useTextFoot } from './use-text-foot';

const row = { end: 3, line: 1, marks: [], offset: 0, start: null, text: 'hi' };

const footOf = (over: Partial<TextBody>): null | TextFootModel => {
  mockCore({ viewer: () => null });
  const view = { ...viewerView, body: textBody(over), mode: 'text' } as const;
  const { result } = renderHook(() => useTextFoot(view, vi.fn()), { wrapper: coreWrapper(storeWith(snapshot)) });

  return result.current;
};

describe('useTextFoot', () => {
  describe('negative cases', () => {
    it('is null without a text', () => {
      const wrapper = coreWrapper(storeWith(snapshot));

      expect(renderHook(() => useTextFoot(null, vi.fn()), { wrapper }).result.current).toBeNull();
      expect(renderHook(() => useTextFoot(viewerView, vi.fn()), { wrapper }).result.current).toBeNull();
    });

    it('does not say that a text has no line ends before they are counted', () => {
      expect(footOf({ rows: [{ ...row, line: null }] })?.endings).toBeNull();
    });
  });

  describe('positive cases', () => {
    it.each([
      ['lf', 'LF'],
      ['crlf', 'CRLF'],
      ['cr', 'CR'],
      ['mixed', 'Mixed'],
      ['none', 'None'],
    ] as const)('words the line ends %s', (endings, words) => {
      expect(footOf({ endings, rows: [row] })?.endings).toBe(words);
    });

    it('says what came of a copy', () => {
      mockCore({ viewer: () => null });
      const view = { ...viewerView, body: textBody(), mode: 'text', said: text('core.viewer.copied') } as const;
      const { result } = renderHook(() => useTextFoot(view, vi.fn()), { wrapper: coreWrapper(storeWith(snapshot)) });

      expect(result.current?.said).toBe('Copied.');
      expect(footOf({})?.said).toBeNull();
    });

    it('a choice of the encoding is the user’s later act, be it the one read already', () => {
      mockCore({ viewer: () => null });
      const chosen = vi.fn();
      const view = { ...viewerView, body: textBody(), mode: 'text' } as const;
      const { result } = renderHook(() => useTextFoot(view, chosen), { wrapper: coreWrapper(storeWith(snapshot)) });

      result.current?.encoding.choose?.('UTF-8');

      expect(chosen).toHaveBeenCalledOnce();
    });

    it('offers to detect the encoding first, then each of them', () => {
      const encoding = footOf({ encoding: 'KOI8-R' })?.encoding;

      expect(encoding?.value).toBe('KOI8-R');
      expect(encoding?.options).toEqual([
        { label: 'Detect', value: '' },
        { label: 'UTF-8', value: 'UTF-8' },
        { label: 'windows-1251', value: 'windows-1251' },
        { label: 'KOI8-R', value: 'KOI8-R' },
      ]);
    });

    it('tells the one that was detected', () => {
      const encoding = footOf({ encoding: 'windows-1251', guessed: true })?.encoding;

      expect(encoding?.value).toBe('');
      expect(encoding?.options[0]).toEqual({ label: 'windows-1251, detected', value: '' });
    });

    it('asks for the encoding chosen, or to detect it', () => {
      const encoding = footOf({})?.encoding;

      act(() => {
        encoding?.choose?.('KOI8-R');
        encoding?.choose?.('');
      });

      expect(calls().map(({ args }) => args)).toEqual([
        { request: { encoding: 'KOI8-R', kind: 'set-encoding', viewer: 1 } },
        { request: { encoding: null, kind: 'set-encoding', viewer: 1 } },
      ]);
    });
  });
});
