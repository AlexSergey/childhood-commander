import type { LineEndings, TextBody, ViewerView } from '../ipc/bindings.generated';
import type { TextFootModel } from './models';

import { useI18n } from '../i18n';
import { viewer as ask } from '../ipc';
import { onEncodings } from './text-encodings';
import { useSend } from './use-send';

/** The value of the choice to detect the encoding: no encoding is named so. */
const DETECT = '';

const WRITTEN: Readonly<Record<Exclude<LineEndings, 'mixed' | 'none'>, string>> = { cr: 'CR', crlf: 'CRLF', lf: 'LF' };

/** Whether it is known how the lines end: until one is counted, none are said to. */
const knowsEndings = ({ endings, rows }: TextBody): boolean =>
  endings !== 'none' || rows.some(({ line }) => line !== null);

/**
 * How the text shown is read, and the encodings it may be read in; `null` while no text is. `onChoose` is called as one
 * is chosen.
 */
export const useTextFoot = (view: null | ViewerView, onChoose: () => void): null | TextFootModel => {
  const { t, tText } = useI18n();
  const send = useSend();

  if (view?.body.kind !== 'text') {
    return null;
  }
  const { body, viewer } = view;
  const { encoding, encodings, endings, guessed } = body;

  const worded = (): string =>
    endings === 'mixed' || endings === 'none'
      ? tText({ args: {}, key: `core.viewer.endings.${endings}` })
      : tText({ args: { value: { kind: 'text', value: WRITTEN[endings] } }, key: 'core.viewer.fact.value' });
  const detect = guessed
    ? tText({ args: { encoding: { kind: 'text', value: encoding } }, key: 'core.viewer.encoding.guessed' })
    : t('ui.viewer.detect');

  return {
    encoding: {
      choose: (value): void => {
        onChoose();
        send(() => ask({ encoding: value === DETECT ? null : value, kind: 'set-encoding', viewer }));
      },
      label: t('ui.viewer.encoding'),
      onFocus: onEncodings,
      options: [{ label: detect, value: DETECT }, ...encodings.map((name) => ({ label: name, value: name }))],
      value: guessed ? DETECT : encoding,
    },
    endings: knowsEndings(body) ? worded() : null,
    said: view.said === null ? null : tText(view.said),
  };
};
