import type { ReactElement } from 'react';

import { Icon } from './icons';

export type NoticeProps = { readonly text: null | string; readonly title: string; readonly tone: 'warning' };

export function Notice({ text, title, tone }: NoticeProps): ReactElement {
  return (
    <div className="mk-notice" data-tone={tone} role="status">
      <span className="mk-notice-icon">
        <Icon name="alert" />
      </span>
      <div className="mk-notice-body">
        <p className="mk-notice-title">{title}</p>
        {text !== null && <p className="mk-notice-text">{text}</p>}
      </div>
    </div>
  );
}
