import { useCallback, useEffect, useState } from 'react';

import type { KeyChord, KeyEditorView, KeymapEdit, KeyRow } from '../ipc/bindings.generated';
import type { ChordModel, KeyEditorModel, KeyRowModel } from './models';

import { useI18n } from '../i18n';
import { editKeymap, getKeyEditor } from '../ipc';
import { send } from '../state/connect';
import { useCore } from '../state/store';
import { chordOf } from './chord-of';
import { keyLabel } from './key-label';
import { findRanges, markParts, normalizeQuery } from './settings-search';
import { useCoreStore } from './use-send';

type Problem = { readonly row: string; readonly text: string };

const idOf = (row: KeyRow): string => JSON.stringify(row.command);

const holds = (text: string, query: null | string): boolean => query === null || findRanges(text, query).length > 0;

/** The keys' section: `getKeyEditor` on mount and after each change of the keymap; `null` until loaded. */
export const useKeyEditor = (): KeyEditorModel | null => {
  const store = useCoreStore();
  const { t, tText } = useI18n();
  const keymap = useCore((state) => state.snapshot?.keymap);
  const [view, setView] = useState<KeyEditorView | null>(null);
  const [query, setQuery] = useState('');
  const [recording, setRecording] = useState<null | string>(null);
  const [problem, setProblem] = useState<null | Problem>(null);

  const load = useCallback((): void => {
    void send(store, async () => {
      setView(await getKeyEditor());
    });
  }, [store]);

  useEffect(() => {
    load();
  }, [keymap, load]);

  const edit = useCallback(
    (row: null | string, change: KeymapEdit): void => {
      setProblem(null);
      void send(store, () => editKeymap(change)).then((refusal) => {
        if (refusal === null) {
          load();
        } else if (row !== null) {
          setProblem({ row, text: tText(refusal.text) });
        }
      });
    },
    [load, store, tText],
  );

  useEffect(() => {
    const row = view?.rows.find((candidate) => idOf(candidate) === recording);

    if (row === undefined) {
      return;
    }
    const onKeyDown = (event: KeyboardEvent): void => {
      event.preventDefault();
      event.stopImmediatePropagation();
      const chord = chordOf(event);

      if (chord === null) {
        return;
      }
      setRecording(null);
      if (chord.key === 'Escape' && chord.modifiers.length === 0) {
        return;
      }
      edit(idOf(row), { chord, command: row.command, context: row.context, kind: 'bind' });
    };

    // A press anywhere ends the recording (a press on the record button starts it again by its click): a click in
    // WebKit gives a button no focus, so its blur alone could leave the next field's typing to be bound.
    const onPointerDown = (): void => {
      setRecording(null);
    };

    window.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('pointerdown', onPointerDown, true);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('pointerdown', onPointerDown, true);
    };
  }, [edit, recording, view]);

  if (view === null) {
    return null;
  }
  const needle = normalizeQuery(query);
  const chordOfRow = (row: KeyRow, chord: KeyChord, warning: ChordModel['warning']): ChordModel => {
    const label = keyLabel(chord);

    return {
      label,
      remove: (): void => {
        edit(idOf(row), { chord, context: row.context, kind: 'unbind' });
      },
      removeLabel: t('ui.keys.remove', { chord: { kind: 'text', value: label } }),
      warning,
    };
  };
  const rows = view.rows
    .filter(
      (row) =>
        needle === null ||
        holds(tText(row.title), needle) ||
        holds(tText(row.description), needle) ||
        row.chords.some((chord) => holds(keyLabel(chord.chord), needle)),
    )
    .map((row): KeyRowModel => {
      const id = idOf(row);
      const title = tText(row.title);
      const description = tText(row.description);

      return {
        changed: row.changed,
        chords: row.chords.map((chord) =>
          chordOfRow(row, chord.chord, chord.warning === null ? null : tText(chord.warning)),
        ),
        context: row.context,
        description: markParts(description, needle === null ? [] : findRanges(description, needle)),
        id,
        problem: problem?.row === id ? problem.text : null,
        record: (): void => {
          setRecording(id);
        },
        recording: recording === id,
        title: markParts(title, needle === null ? [] : findRanges(title, needle)),
      };
    });

  return {
    dropped: view.dropped.map((text) => tText(text)),
    notice: view.notice === null ? null : tText(view.notice),
    query,
    reset: (): void => {
      edit(null, { kind: 'reset' });
    },
    rows,
    search: setQuery,
    stopRecording: (): void => {
      setRecording(null);
    },
  };
};
