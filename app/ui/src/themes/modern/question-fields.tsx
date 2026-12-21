import { type KeyboardEvent, type ReactElement, type RefObject, useId, useLayoutEffect, useRef } from 'react';

import type { FieldModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { isComposing } from '../../kit';
import { SettingControl } from './setting-control';

type FieldOf<Kind extends FieldModel['kind']> = Extract<FieldModel, { readonly kind: Kind }>;

const describedBy = (...ids: readonly (false | string)[]): string | undefined => {
  const listed = ids.filter((id) => id !== false);

  return listed.length === 0 ? undefined : listed.join(' ');
};

/** The question's fields, stacked: a text or secret input, a choice, a check box. */
export function QuestionFields({
  disabled,
  fields,
}: {
  readonly disabled: boolean;
  readonly fields: readonly FieldModel[];
}): ReactElement {
  return (
    <>
      {fields.map((field, index) =>
        field.kind === 'text' || field.kind === 'secret' ? (
          <TextInput disabled={disabled} field={field} first={index === 0} key={field.id} />
        ) : (
          <OptionField disabled={disabled} field={field} key={field.id} />
        ),
      )}
    </>
  );
}

function OptionField({
  disabled,
  field,
}: {
  readonly disabled: boolean;
  readonly field: FieldOf<'check' | 'choice'>;
}): ReactElement {
  const labelId = useId();
  const hintId = useId();
  const problemId = useId();
  const described = describedBy(field.hint !== null && hintId, field.problem !== null && problemId);

  return (
    <div className="mk-field mk-field-option" data-kind={field.kind}>
      <p className="mk-field-label" id={labelId}>
        {field.label}
      </p>
      <SettingControl
        control={
          field.kind === 'choice'
            ? { choose: field.choose, disabled, kind: 'choice', options: field.options, value: field.selected }
            : {
                disabled,
                kind: 'toggle',
                set: (): void => {
                  field.toggle();
                },
                value: field.on,
              }
        }
        describedBy={described}
        labelId={labelId}
      />
      {field.hint === null ? null : (
        <p className="mk-field-hint" id={hintId}>
          {field.hint}
        </p>
      )}
      {field.problem === null ? null : (
        <p className="mk-field-problem" id={problemId}>
          {field.problem}
        </p>
      )}
    </div>
  );
}

/** The texts a field offers, under it: a click, Enter or Space puts one in the field; the arrows move between them. */
function Suggestions({
  disabled,
  inputRef,
  label,
  listRef,
  pick,
  suggestions,
}: {
  readonly disabled: boolean;
  readonly inputRef: RefObject<HTMLInputElement | null>;
  /** The dictionary key of the list's name. */
  readonly label: 'ui.question.completions' | 'ui.question.suggestions';
  readonly listRef: RefObject<HTMLUListElement | null>;
  readonly pick: (text: string) => void;
  readonly suggestions: readonly string[];
}): ReactElement {
  const { t } = useI18n();
  const move = (event: KeyboardEvent<HTMLButtonElement>): void => {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') {
      return;
    }
    event.preventDefault();
    const buttons = Array.from(listRef.current?.querySelectorAll('button') ?? []);
    const at = buttons.indexOf(event.currentTarget) + (event.key === 'ArrowDown' ? 1 : -1);

    if (at < 0) {
      inputRef.current?.focus();
    } else {
      buttons[Math.min(at, buttons.length - 1)]?.focus();
    }
  };

  return (
    <ul aria-label={t(label)} className="mk-field-suggestions" ref={listRef}>
      {suggestions.map((text) => (
        <li key={text}>
          <button
            className="mk-field-suggestion"
            disabled={disabled}
            onClick={() => {
              pick(text);
              inputRef.current?.focus();
            }}
            onKeyDown={move}
            type="button"
          >
            {text}
          </button>
        </li>
      ))}
    </ul>
  );
}

function TextInput({
  disabled,
  field,
  first,
}: {
  readonly disabled: boolean;
  readonly field: FieldOf<'secret' | 'text'>;
  readonly first: boolean;
}): ReactElement {
  const id = useId();
  const hintId = useId();
  const problemId = useId();
  // The core's selection is applied the first time the field takes the focus, on open.
  const selectedRef = useRef(false);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLUListElement>(null);
  const completionsRef = useRef<HTMLUListElement>(null);
  const secret = field.kind === 'secret' ? field.value : null;

  // A secret is set as the input's property only: React would mirror a controlled value into the `value` attribute.
  useLayoutEffect(() => {
    const input = inputRef.current;

    if (secret !== null && input !== null && input.value !== secret) {
      input.value = secret;
    }
  }, [secret]);

  return (
    <div className="mk-field">
      <label htmlFor={id}>{field.label}</label>
      <input
        aria-describedby={describedBy(field.hint !== null && hintId, field.problem !== null && problemId)}
        aria-invalid={field.problem === null ? undefined : true}
        className="mk-field-input"
        data-default={first ? '' : undefined}
        disabled={disabled}
        id={id}
        onChange={(event) => {
          field.change(event.target.value);
        }}
        onFocus={(event) => {
          if (field.kind === 'text' && !selectedRef.current) {
            selectedRef.current = true;
            event.currentTarget.setSelectionRange(field.selection[0], field.selection[1]);
          }
        }}
        onKeyDown={(event) => {
          if (field.kind !== 'text' || isComposing(event.nativeEvent)) {
            return;
          }
          if (event.key === 'ArrowDown' && (field.completions.length > 0 || field.suggestions.length > 0)) {
            event.preventDefault();
            (completionsRef.current ?? listRef.current)?.querySelector('button')?.focus();
          }
          // Tab takes the start the folders share, and waits while they are asked for; else it moves the focus.
          if (event.key === 'Tab' && !event.shiftKey && (field.completing || field.complete !== null)) {
            event.preventDefault();
            field.complete?.();
          }
        }}
        ref={inputRef}
        {...(field.kind === 'text'
          ? { placeholder: field.placeholder ?? undefined, type: 'text', value: field.value }
          : { autoComplete: 'off', type: 'password' })}
      />
      {field.kind === 'text' && field.completions.length > 0 ? (
        <Suggestions
          disabled={disabled}
          inputRef={inputRef}
          label="ui.question.completions"
          listRef={completionsRef}
          pick={field.change}
          suggestions={field.completions}
        />
      ) : null}
      {field.kind === 'text' && field.suggestions.length > 0 ? (
        <Suggestions
          disabled={disabled}
          inputRef={inputRef}
          label="ui.question.suggestions"
          listRef={listRef}
          pick={field.change}
          suggestions={field.suggestions}
        />
      ) : null}
      {field.hint === null ? null : (
        <p className="mk-field-hint" id={hintId}>
          {field.hint}
        </p>
      )}
      {field.problem === null ? null : (
        <p className="mk-field-problem" id={problemId}>
          {field.problem}
        </p>
      )}
    </div>
  );
}
