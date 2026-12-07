import { type CSSProperties, type KeyboardEvent, type ReactElement, useRef } from 'react';

import type { AlwaysControl, ChoiceControl, ToggleControl } from '../../logic/models';

import { Icon } from './icons';

/** Up to this many options a choice is a segmented control; above it, a select. */
const SEGMENTED_MAX = 3;

type ControlProps<Control> = {
  readonly control: Control;
  readonly describedBy: string | undefined;
  readonly labelId: string;
};

const STEP: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowLeft: -1, ArrowRight: 1, ArrowUp: -1 };

/** The control of one setting row: segmented, select or switch, labelled by the row's label. */
export function SettingControl({
  control,
  describedBy,
  labelId,
}: {
  readonly control: AlwaysControl | ChoiceControl | ToggleControl;
  readonly describedBy: string | undefined;
  readonly labelId: string;
}): ReactElement {
  if (control.kind === 'always') {
    return <span className="mk-setting-always">{control.text}</span>;
  }

  if (control.kind === 'toggle') {
    return <Switch control={control} describedBy={describedBy} labelId={labelId} />;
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
