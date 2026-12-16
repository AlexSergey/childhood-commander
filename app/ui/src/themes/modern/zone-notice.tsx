import type { ReactElement, Ref } from 'react';

export type ZoneNoticeProps = {
  /** What there is to say of the place, each a paragraph. */
  readonly lines: readonly string[];
  /** The whole name of the place, when its tab is too narrow for it. */
  readonly name: null | string;
  /** The place cannot be used now. */
  readonly warning: boolean;
};

type Placed = ZoneNoticeProps & {
  /** The bubble, for its tabs to put it under the tab it speaks of. */
  readonly ref?: Ref<HTMLDivElement>;
};

/** What a place's tab has no room for, in a small bubble under its tab. */
export function ZoneNotice({ lines, name, ref, warning }: Placed): ReactElement {
  return (
    <div className="mk-zone-notice" data-tone={warning ? 'warning' : undefined} ref={ref} role="tooltip">
      {name === null ? null : <p>{name}</p>}
      {lines.map((line) => (
        <p key={line}>{line}</p>
      ))}
    </div>
  );
}
