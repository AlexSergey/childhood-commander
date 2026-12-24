import { type ReactElement, useRef } from 'react';

import { type HtmlPageProps, PAGE_SANDBOX, usePageFocus } from '../../kit';

/** An HTML file as its page, in a frame with every restriction; a new frame for each address. */
export function HtmlPage({ model: { address, quick, title } }: HtmlPageProps): ReactElement {
  const sheetRef = useRef<HTMLDivElement>(null);
  const frameRef = useRef<HTMLIFrameElement>(null);

  usePageFocus(frameRef, sheetRef, !quick);

  return (
    <div aria-label={title} className="mk-html" ref={sheetRef} role="document" tabIndex={quick ? undefined : 0}>
      <iframe
        className="mk-html-frame"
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
