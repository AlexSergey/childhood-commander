import { type CSSProperties, type ReactElement, useRef, useState } from 'react';

import type { FrameProps } from '../../kit';

import { Divider } from './divider';
import { Icon } from './icons';

// Whole steps of the divider, so the two tracks always add up to a whole `fr` and fill the width.
const columnsOf = (fraction: number, steps: number): CSSProperties => {
  const left = Math.round(fraction * steps);

  return {
    columnGap: 0,
    gridTemplateColumns: `minmax(0, ${left}fr) var(--size-divider) minmax(0, ${steps - left}fr)`,
  };
};

/** The screen: title and settings button, both panels, the notice line, the operation, the action bar, the views and the settings sheet. */
export function Frame({
  actionBar,
  divider,
  left,
  notice,
  operation,
  right,
  settings,
  settingsButton,
  title,
  views,
}: FrameProps): ReactElement {
  const areaRef = useRef<HTMLElement>(null);
  const [preview, setPreview] = useState<null | number>(null);

  return (
    <div className="mk-frame">
      <header className="mk-titlebar" data-tauri-drag-region>
        <h1 className="mk-titlebar-title" data-tauri-drag-region>
          {title}
        </h1>
        <button
          aria-label={settingsButton.label}
          className="mk-titlebar-settings"
          onClick={(event) => {
            // A click does not focus a button in WebKit; the sheet gives the focus back to what had it when it opened.
            event.currentTarget.focus();
            settingsButton.open();
          }}
          type="button"
        >
          <Icon name="gear" />
        </button>
      </header>
      <main
        className="mk-frame-panels"
        ref={areaRef}
        style={divider === null ? undefined : columnsOf(preview ?? divider.fraction, divider.steps)}
      >
        {left}
        {divider === null ? null : <Divider areaRef={areaRef} divider={divider} onPreview={setPreview} />}
        {right}
      </main>
      {notice === null ? null : (
        <p className="mk-frame-notice" role="status">
          {notice}
        </p>
      )}
      <div className="mk-frame-operation">{operation}</div>
      <div className="mk-frame-actions">{actionBar}</div>
      {views}
      {settings}
    </div>
  );
}
