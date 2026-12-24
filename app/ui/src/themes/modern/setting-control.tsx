import { type CSSProperties, type KeyboardEvent, type ReactElement, useId, useRef } from 'react';

import type { AlwaysControl, ChoiceControl, NumberControl, ToggleControl } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** Up to this many options a choice is a segmented control; above it, a select. */
const SEGMENTED_MAX = 3;

type ControlProps<Control> = {
  readonly control: Control;
  readonly describedBy: string | undefined;
  readonly labelId: string;
};

const STEP: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowLeft: -1, ArrowRight: 1, ArrowUp: -1 };

/** The control of one setting row: segmented, select, stepper or switch, labelled by the row's label. */
export function SettingControl({
  control,
  describedBy,
  labelId,
}: {
  readonly control: AlwaysControl | ChoiceControl | NumberControl | ToggleControl;
  readonly describedBy: string | undefined;
  readonly labelId: string;
}): ReactElement {
  if (control.kind === 'always') {
    return <span className="mk-setting-always">{control.text}</span>;
  }

  if (control.kind === 'toggle') {
    return <Switch control={control} describedBy={describedBy} labelId={labelId} />;
  }

  if (control.kind === 'number') {
    return <Stepper control={control} describedBy={describedBy} labelId={labelId} />;
  }

  return control.options.length > SEGMENTED_MAX ? (
    <Select control={control} describedBy={describedBy} labelId={labelId} />
  ) : (
    <Segmented control={control} describedBy={describedBy} labelId={labelId} />
  );
}

function Segmented({ control, describedBy, labelId }: ControlProps<ChoiceControl>): ReactElement {
  const segmentsRef = useRef<(HTMLButtonElement | null)[]>([]);
  const { options } = control;

  const onKeyDown = (event: KeyboardEvent, index: number): void => {
    const step = STEP[event.key];

    if (step === undefined) {
      return;
    }

    event.preventDefault();

    if (control.disabled) {
      return;
    }

    const next = options[(index + step + options.length) % options.length];

    if (next !== undefined) {
      control.choose(next.value);
      segmentsRef.current[options.indexOf(next)]?.focus();
    }
  };

  const chosen = options.findIndex((option) => option.value === control.value);
  const style = { '--segment-count': options.length, '--segment-index': chosen } as CSSProperties;

  return (
    <div
      aria-describedby={describedBy}
      aria-disabled={control.disabled ? true : undefined}
      aria-labelledby={labelId}
      className="mk-track mk-segmented"
      role="radiogroup"
      style={style}
    >
      {chosen < 0 ? null : <span aria-hidden="true" className="mk-track-segment mk-segment-indicator" />}
      {options.map((option, index) => (
        <button
          aria-checked={option.value === control.value}
          className="mk-segment"
          disabled={control.disabled}
          key={option.value}
          onClick={() => {
            control.choose(option.value);
          }}
          onKeyDown={(event) => {
            onKeyDown(event, index);
          }}
          ref={(element) => {
            segmentsRef.current[index] = element;
          }}
          role="radio"
          tabIndex={option.value === control.value ? 0 : -1}
          type="button"
        >
          {option.label}
        </button>
      ))}
    </div>
  );
}

function Select({ control, describedBy, labelId }: ControlProps<ChoiceControl>): ReactElement {
  return (
    <span className="mk-select-box">
      <select
        aria-describedby={describedBy}
        aria-labelledby={labelId}
        className="mk-select"
        disabled={control.disabled}
        onChange={(event) => {
          control.choose(event.target.value);
        }}
        value={control.value}
      >
        {control.options.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <span aria-hidden="true" className="mk-select-chevron">
        <Icon name="chevron-down" />
      </span>
    </span>
  );
}

function Switch({ control, describedBy, labelId }: ControlProps<ToggleControl>): ReactElement {
  return (
    <button
      aria-checked={control.value}
      aria-describedby={describedBy}
      aria-labelledby={labelId}
      className="mk-switch"
      disabled={control.disabled}
      onClick={() => {
        control.set(!control.value);
      }}
      role="switch"
      type="button"
    >
      <span aria-hidden="true" className="mk-switch-thumb" />
    </button>
  );
}

/** Where a key takes the number `from`; `null` for another key. */
const numberAt = (key: string, from: number, { max, min }: NumberControl): null | number => {
  switch (key) {
    case 'ArrowDown': {
      return from - 1;
    }
    case 'ArrowUp': {
      return from + 1;
    }
    case 'End': {
      return max;
    }
    case 'Home': {
      return min;
    }
    default: {
      return null;
    }
  }
};

/** The number between its two buttons; the number has the keys, so the buttons are no stops of Tab. */
function Stepper({ control, describedBy, labelId }: ControlProps<NumberControl>): ReactElement {
  const { t } = useI18n();
  const { disabled, max, min, set, value } = control;

  const [lessId, moreId] = [useId(), useId()];
  // The number asked for last, while the core has not answered: the next step counts from it, not from the one drawn.
  const askedRef = useRef<null | number>(null);

  const go = (nextOf: (from: number) => number): void => {
    const from = askedRef.current ?? value;
    const next = nextOf(from);

    if (disabled || next < min || next > max || next === from) {
      return;
    }
    askedRef.current = next;
    void set(next).finally(() => {
      if (askedRef.current === next) {
        askedRef.current = null;
      }
    });
  };

  return (
    <div className="mk-stepper">
      <button
        aria-label={t('ui.settings.less')}
        aria-labelledby={`${lessId} ${labelId}`}
        className="mk-icon-button"
        data-size="small"
        disabled={disabled || value <= min}
        id={lessId}
        onClick={() => {
          go((from) => from - 1);
        }}
        tabIndex={-1}
        type="button"
      >
        <Icon name="minus" />
      </button>
      <span
        aria-describedby={describedBy}
        aria-disabled={disabled ? true : undefined}
        aria-labelledby={labelId}
        aria-valuemax={max}
        aria-valuemin={min}
        aria-valuenow={value}
        className="mk-stepper-value"
        onKeyDown={(event) => {
          if (numberAt(event.key, value, control) !== null) {
            event.preventDefault();
            go((from) => numberAt(event.key, from, control) ?? from);
          }
        }}
        role="spinbutton"
        tabIndex={disabled ? -1 : 0}
      >
        {value}
      </span>
      <button
        aria-label={t('ui.settings.more')}
        aria-labelledby={`${moreId} ${labelId}`}
        className="mk-icon-button"
        data-size="small"
        disabled={disabled || value >= max}
        id={moreId}
        onClick={() => {
          go((from) => from + 1);
        }}
        tabIndex={-1}
        type="button"
      >
        <Icon name="plus" />
      </button>
    </div>
  );
}
