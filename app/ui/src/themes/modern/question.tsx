import { type ReactElement, type ReactNode, type RefObject, useEffect, useId, useRef } from 'react';

import type { QuestionProps } from '../../kit';
import type { AnswerModel, QuestionBodyModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { isComposing, nextFocus, noteIds, useAnswerPress } from '../../kit';
import { Dialog } from './dialog';
import { Icon, type IconName } from './icons';
import { QuestionBody } from './question-body';
import { QuestionFields } from './question-fields';
import { useBelow } from './use-below';
import { useOutgrown } from './use-outgrown';

// The last is a part that the keys scroll.
const CONTROLS = 'button, input, select, textarea, [role="group"][tabindex="0"]';

const isHigher = (box: HTMLElement): boolean => box.scrollHeight > box.clientHeight;

const variantOf = (answer: AnswerModel): 'danger' | 'primary' | 'secondary' => {
  if (answer.tone === 'danger') {
    return 'danger';
  }

  return answer.default ? 'primary' : 'secondary';
};

// A locked item's question starts with a lock.
const iconOf = (body: QuestionBodyModel): IconName | null =>
  body.kind === 'protected' && body.why === 'locked' ? 'lock' : null;

// Tab and Shift+Tab cycle through the dialog's enabled controls, its close button included.
const trapTab = (event: KeyboardEvent, within: Element | null): void => {
  const dialog = within?.closest('dialog');

  if (dialog === null || dialog === undefined) {
    return;
  }
  const controls = [...dialog.querySelectorAll<HTMLElement>(CONTROLS)].filter(
    (control) => !control.matches(':disabled'),
  );
  const current = controls.indexOf(document.activeElement as HTMLElement);

  event.preventDefault();
  controls[nextFocus(controls.length, current, event.shiftKey)]?.focus();
};

/**
 * The question in the kit's dialog: message, body, fields, danger, answers and "for all". An address is drawn whole,
 * from left to right, on as many lines as it takes. The one host of a page stands beside what scrolls; the hosts of a
 * mail may be many, and scroll with it, so that they never take its place.
 */
export function Question({ question }: QuestionProps): ReactElement {
  const messageId = useId();
  const dangerId = useId();
  const notesId = useId();
  const ref = useRef<HTMLDivElement>(null);
  const lastFocusRef = useRef<HTMLElement | null>(null);

  const pressOf = useAnswerPress(question);

  useFocusAfterWait(question.pending, ref, lastFocusRef);
  const { danger, forAll, message, pending } = question;
  const icon = iconOf(question.body);
  const isAddress = question.body.kind === 'address';
  const isDangerInside = question.body.kind === 'address' && question.body.by === 'mail';
  const described = [
    ...(message === null ? [] : [messageId]),
    ...noteIds(question.body, notesId),
    ...(danger === null ? [] : [dangerId]),
  ];

  const dangerLine =
    danger === null ? null : (
      <p className="mk-question-danger" id={dangerId}>
        <Icon name="alert" />
        {danger}
      </p>
    );

  return (
    <Dialog
      busy={pending}
      key={question.id}
      {...(described.length === 0 ? {} : { describedBy: described.join(' ') })}
      {...(icon === null ? {} : { icon })}
      onClose={question.cancel}
      onKeyDown={(event) => {
        if (isComposing(event)) {
          return;
        }
        if (event.key === 'Tab' && !event.altKey && !event.ctrlKey && !event.metaKey) {
          // A field that took the key (Tab completes a path) has had its say: the focus stays where it is.
          if (!event.defaultPrevented) {
            trapTab(event, ref.current);
          }

          return;
        }
        question.onKeyDown(event);
      }}
      role={danger === null ? 'dialog' : 'alertdialog'}
      title={question.title}
    >
      <div
        className="mk-question"
        data-danger={danger === null ? undefined : ''}
        onFocus={(event) => {
          lastFocusRef.current = event.target;
        }}
        ref={ref}
      >
        <Content isAddress={isAddress}>
          {message === null ? null : isAddress ? (
            <p className="mk-question-address" dir="ltr" id={messageId}>
              {message}
            </p>
          ) : (
            <p className="mk-question-size" id={messageId}>
              {message}
            </p>
          )}
          <QuestionBody body={question.body} notesId={notesId} />
          <QuestionFields disabled={pending} fields={question.fields} />
          {isDangerInside ? dangerLine : null}
        </Content>
        {isDangerInside ? null : dangerLine}
        <div className="mk-question-answers">
          {question.answers.map((answer) => (
            <button
              aria-keyshortcuts={answer.letter ?? undefined}
              className="mk-button"
              data-default={answer.default ? '' : undefined}
              data-variant={variantOf(answer)}
              disabled={pending}
              key={answer.key}
              type="button"
              {...pressOf(answer)}
            >
              {answer.label}
              {answer.letter === null ? null : <Letter letter={answer.letter} />}
            </button>
          ))}
        </div>
        {forAll === null ? null : (
          <label className="mk-question-for-all">
            <input
              aria-keyshortcuts={forAll.letter}
              checked={forAll.on}
              disabled={pending}
              onChange={forAll.toggle}
              type="checkbox"
            />
            {forAll.label}
            <Letter letter={forAll.letter} />
          </label>
        )}
      </div>
    </Dialog>
  );
}

/**
 * The part that scrolls. An address higher than its place is a stop of Tab, so that the keys reach its end, and a line
 * under it says that it goes on: a scroll bar may not be drawn, and a cut between two lines is not seen. The line keeps
 * its place at the end, so that nothing moves.
 */
function Content({ children, isAddress }: { readonly children: ReactNode; readonly isAddress: boolean }): ReactElement {
  const { t } = useI18n();
  const ref = useRef<HTMLDivElement>(null);
  const belowId = useId();
  const [isStop, onBlur] = useOutgrown(ref, isHigher);
  const [below, look] = useBelow(ref);
  const stop =
    isAddress && isStop
      ? ({
          'aria-describedby': below === 'more' ? belowId : undefined,
          'aria-label': t('ui.question.address'),
          onBlur,
          role: 'group',
          tabIndex: 0,
        } as const)
      : {};

  return (
    <>
      <div className="mk-question-content" onScroll={isAddress ? look : undefined} ref={ref} {...stop}>
        {children}
      </div>
      {isAddress && below !== 'none' ? (
        <p className="mk-question-below" data-end={below === 'end' ? '' : undefined} id={belowId}>
          {t('ui.question.address-below')}
        </p>
      ) : null}
    </>
  );
}

function Letter({ letter }: { readonly letter: string }): ReactElement {
  const { t } = useI18n();

  return (
    <kbd
      aria-hidden="true"
      className="mk-question-key"
      title={t('ui.question.press', { key: { kind: 'text', value: letter } })}
    >
      {letter}
    </kbd>
  );
}

/**
 * A control disabled while an answer is in flight loses the focus; when the wait ends it goes to the first refused
 * field, else back to the control that had it.
 */
function useFocusAfterWait(
  pending: boolean,
  ref: RefObject<HTMLDivElement | null>,
  lastFocusRef: RefObject<HTMLElement | null>,
): void {
  const waitedRef = useRef(false);

  useEffect(() => {
    if (pending) {
      waitedRef.current = true;

      return;
    }
    if (!waitedRef.current) {
      return;
    }
    waitedRef.current = false;
    const refused = ref.current?.querySelector<HTMLElement>('[aria-invalid="true"]');
    const target = refused ?? lastFocusRef.current;

    if (target?.isConnected === true) {
      target.focus();
    }
  }, [pending, ref, lastFocusRef]);
}
