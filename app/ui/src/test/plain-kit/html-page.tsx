import { type ReactElement, useRef } from 'react';

import { type HtmlPageProps, PAGE_SANDBOX, usePageFocus } from '../../kit';

export function PlainHtmlPage({ model: { address, quick, title } }: HtmlPageProps): ReactElement {
  const sheetRef = useRef<HTMLDivElement>(null);
  const frameRef = useRef<HTMLIFrameElement>(null);

  usePageFocus(frameRef, sheetRef, !quick);

  return (
    <div aria-label={title} ref={sheetRef} role="document" tabIndex={quick ? undefined : 0}>
      <iframe
        key={address}
        ref={frameRef}
        referrerPolicy="no-referrer"
        sandbox={PAGE_SANDBOX}
        src={address}
        tabIndex={quick ? -1 : undefined}
        title={title}
      />
    </div>
  );
}
