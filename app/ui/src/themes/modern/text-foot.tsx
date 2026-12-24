import { type ReactElement, useEffect, useRef } from 'react';

import type { TextFootModel } from '../../logic/models';

import { Icon } from './icons';

type TextFootProps = {
  readonly model: TextFootModel;
  /** Gives the focus back to the rows. */
  readonly onLeave: () => void;
};

/** The line under a text: the encoding it is read in, as a list of them all, how its lines end and what came of a copy. */
export function TextFoot({ model: { encoding, endings, said }, onLeave }: TextFootProps): ReactElement {
  const listRef = useRef<HTMLSelectElement>(null);
  const { choose, onFocus, options, value } = encoding;

  useEffect(
    () =>
      choose === null
        ? undefined
        : onFocus(() => {
            listRef.current?.focus();
          }),
    [choose, onFocus],
  );

  return (
    <div className="mk-text-foot">
      {choose === null ? (
        <span className="mk-text-encoding">
          {encoding.label}
          <span>{options.find((option) => option.value === value)?.label}</span>
        </span>
      ) : (
        <label className="mk-text-encoding">
          {encoding.label}
          <span className="mk-select-box">
            <select
              className="mk-select"
              onChange={(event) => {
                choose(event.target.value);
              }}
              onKeyDown={(event) => {
                if (event.key === 'Escape') {
                  event.preventDefault();
                  onLeave();
                }
              }}
              ref={listRef}
              value={value}
            >
              {options.map((option) => (
                <option key={option.value} value={option.value}>
                  {option.label}
                </option>
              ))}
            </select>
            <span aria-hidden="true" className="mk-select-chevron">
              <Icon name="chevron-down" />
            </span>
          </span>
        </label>
      )}
      {endings === null ? null : <span>{endings}</span>}
      <span aria-live="polite" className="mk-text-said">
        {said}
      </span>
    </div>
  );
}
