import { type CSSProperties, type ReactElement, useRef, useState } from 'react';

import type { FrameProps } from '../../kit';

import { Divider } from './divider';
import { Icon } from './icons';
import { Notice } from './notice';

// Whole steps of the divider, so the two tracks always add up to a whole `fr` and fill the width.
const columnsOf = (fraction: number, steps: number): CSSProperties => {
  const left = Math.round(fraction * steps);

  return {
    columnGap: 0,
    gridTemplateColumns: `minmax(0, ${left}fr) var(--size-divider) minmax(0, ${steps - left}fr)`,
  };
};

/**
 * The screen: title and gear (and the agent's mark at the strip's end), the button bar, both panels, the agent's list,
 * the notice line, the operation, the action bar, the views and the question over everything. The settings screen or the
 * viewer takes the panels' area while it is open; the panels and the action bar stay laid out, `inert` and hidden. With
 * both, the settings are drawn.
 */
export function Frame({
  actionBar,
  agent,
  banner,
  buttonBar,
  divider,
  left,
  notice,
  operation,
  question,
  right,
  settings,
  settingsButton,
  title,
  viewer,
  views,
}: FrameProps): ReactElement {
  const areaRef = useRef<HTMLElement>(null);
  const [preview, setPreview] = useState<null | number>(null);
  const covered = settings !== null || viewer !== null;

  return (
    <div className="mk-frame">
      <header className="mk-titlebar" data-tauri-drag-region>
        <h1 className="mk-titlebar-title" data-tauri-drag-region>
          {title}
        </h1>
        <button
          aria-label={settingsButton.label}
          aria-pressed={settingsButton.pressed}
          className="mk-icon-button mk-titlebar-settings"
          onClick={(event) => {
            // A click does not focus a button in WebKit; the screen gives the focus back to what had it when it opened.
            event.currentTarget.focus();
            settingsButton.press();
          }}
          type="button"
        >
          <Icon name="gear" />
        </button>
      </header>
      {banner === null ? null : (
        <p className="mk-build-banner" role="note" title={banner}>
          {banner}
        </p>
      )}
      {buttonBar === null ? null : (
        <div className="mk-frame-buttons" data-covered={covered ? '' : undefined} inert={covered}>
          {buttonBar}
        </div>
      )}
      <main
        className="mk-frame-panels"
        data-covered={covered ? '' : undefined}
        inert={covered}
        ref={areaRef}
        style={divider === null ? undefined : columnsOf(preview ?? divider.fraction, divider.steps)}
      >
        {left}
        {divider === null ? null : <Divider areaRef={areaRef} divider={divider} onPreview={setPreview} />}
        {right}
      </main>
      {notice === null ? null : (
        <div className="mk-frame-notice">
          <Notice text={null} title={notice} tone="warning" />
        </div>
      )}
      {agent === null ? null : agent.mark}
      {agent === null ? null : agent.log}
      <div className="mk-frame-operation">{operation}</div>
      <div className="mk-frame-actions" data-covered={covered ? '' : undefined} inert={covered}>
        {actionBar}
      </div>
      {settings === null ? null : <div className="mk-frame-settings">{settings}</div>}
      {settings !== null || viewer === null ? null : <div className="mk-frame-viewer">{viewer}</div>}
      {views}
      {question}
    </div>
  );
}
