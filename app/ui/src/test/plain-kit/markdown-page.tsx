import {
  createContext,
  Fragment,
  type ReactElement,
  type ReactNode,
  use,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';

import type { Block, Inline } from '../../ipc/bindings.generated';
import type { MarkdownPageProps } from '../../kit';

import { useI18n } from '../../i18n';
import { stopMenu, useLinkPress } from '../../kit';

const HEADINGS = ['h2', 'h3', 'h4', 'h5', 'h6', 'h6'] as const;
const STYLES = {
  emphasis: 'em',
  key: 'kbd',
  strikethrough: 'del',
  strong: 'strong',
  sub: 'sub',
  sup: 'sup',
} as const;

/** What a press of a link does; `null` where none is followed. */
const LinkContext = createContext<((link: Extract<Inline, { readonly kind: 'link' }>) => void) | null>(null);

/** All of the document at once, plain, with the outline above it. */
export function PlainMarkdownPage({ model }: MarkdownPageProps): ReactElement {
  const { t } = useI18n();
  const { all, document, follow, goTo, name, outline, press, said } = model;
  const followOrGo = useMemo(
    () =>
      follow === null
        ? null
        : ({ here, link }: { readonly here: null | string; readonly link: number }): void => {
            if (here === null) {
              follow(link);
            } else {
              goTo?.(here);
            }
          },
    [follow, goTo],
  );
  const listRef = useRef<HTMLDivElement>(null);
  const isOpen = outline !== null;

  useEffect(() => {
    if (isOpen) {
      listRef.current?.focus();
    }
  }, [isOpen]);

  return (
    <>
      {outline === null ? null : (
        <div aria-label={t('ui.viewer.outline')} ref={listRef} role="listbox" tabIndex={0}>
          {outline.map(({ go, text }, index) => (
            // eslint-disable-next-line jsx-a11y-x/click-events-have-key-events, @eslint-react/no-array-index-key -- plain
            <div aria-selected={false} key={index} onClick={go} role="option" tabIndex={-1}>
              {text}
            </div>
          ))}
        </div>
      )}
      {/* eslint-disable-next-line jsx-a11y-x/no-noninteractive-element-interactions -- only says that a selection begins */}
      <div
        aria-label={name}
        data-all={all || undefined}
        onMouseDown={press}
        role="document"
        // eslint-disable-next-line jsx-a11y-x/no-noninteractive-tabindex -- it scrolls by the keys
        tabIndex={0}
      >
        <table>
          <tbody>
            {document.frontMatter.map(([key, value]) => (
              <tr key={key}>
                <th scope="row">{key}</th>
                <td>{value}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <LinkContext value={followOrGo}>
          <Blocks blocks={document.blocks} />
        </LinkContext>
      </div>
      <p aria-live="polite">{said}</p>
    </>
  );
}

const each = <T,>(list: readonly T[], draw: (item: T) => ReactNode): ReactNode =>
  // eslint-disable-next-line @eslint-react/no-array-index-key -- a document does not change
  list.map((item, index) => <Fragment key={index}>{draw(item)}</Fragment>);

const Blocks = ({ blocks }: { readonly blocks: readonly Block[] }): ReactElement => (
  <>
    {each(blocks, (block) => (
      <DrawnBlock block={block} />
    ))}
  </>
);

const Inlines = ({ inlines }: { readonly inlines: readonly Inline[] }): ReactElement => (
  <>
    {each(inlines, (inline) => (
      <DrawnInline inline={inline} />
    ))}
  </>
);

function DrawnBlock({ block }: { readonly block: Block }): ReactElement {
  const { t } = useI18n();

  switch (block.kind) {
    case 'code': {
      return (
        <pre>
          <code>{block.text}</code>
        </pre>
      );
    }
    case 'details': {
      return (
        <details>
          <summary>
            <Inlines inlines={block.summary} />
          </summary>
          <Blocks blocks={block.blocks} />
        </details>
      );
    }
    case 'footnote': {
      return (
        <section>
          {block.label} <Blocks blocks={block.blocks} />
        </section>
      );
    }
    case 'heading': {
      const Heading = HEADINGS[block.level - 1] ?? 'h6';

      return (
        <Heading>
          <Inlines inlines={block.inlines} />
        </Heading>
      );
    }
    case 'list': {
      const items = each(block.items, ({ blocks, task }) => (
        <li>
          {task === null ? null : (
            <input
              aria-label={t(task ? 'ui.viewer.done' : 'ui.viewer.not-done')}
              checked={task}
              disabled
              type="checkbox"
            />
          )}
          <Blocks blocks={blocks} />
        </li>
      ));

      return block.start === null ? <ul>{items}</ul> : <ol start={block.start}>{items}</ol>;
    }
    case 'paragraph': {
      return (
        <p>
          <Inlines inlines={block.inlines} />
        </p>
      );
    }
    case 'quote': {
      return (
        <blockquote>
          <Blocks blocks={block.blocks} />
        </blockquote>
      );
    }
    case 'rule': {
      return <hr />;
    }
    case 'table': {
      return (
        <table>
          <thead>
            <tr>
              {each(block.head, (cell) => (
                <th scope="col">
                  <Inlines inlines={cell} />
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {each(block.rows, (row) => (
              <tr>
                {each(row, (cell) => (
                  <td>
                    <Inlines inlines={cell} />
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
    }
  }
}

function DrawnInline({ inline }: { readonly inline: Inline }): ReactNode {
  switch (inline.kind) {
    case 'break': {
      return <br />;
    }
    case 'code': {
      return <code>{inline.text}</code>;
    }
    case 'footnote-ref': {
      return <sup>{inline.label}</sup>;
    }
    case 'image': {
      return <Image address={inline.address} alt={inline.alt} />;
    }
    case 'link': {
      return <Link inline={inline} />;
    }
    case 'styled': {
      const Style = STYLES[inline.style];

      return (
        <Style>
          <Inlines inlines={inline.inlines} />
        </Style>
      );
    }
    case 'text': {
      return inline.text;
    }
  }
}

function Image({ address, alt }: { readonly address: null | string; readonly alt: string }): ReactElement {
  const { t } = useI18n();
  const [failed, setFailed] = useState(false);

  return address === null || failed ? (
    <span>
      {t('ui.viewer.picture-not-shown')} <span>{alt}</span>
    </span>
  ) : (
    <img
      alt={alt}
      loading="lazy"
      onContextMenu={stopMenu}
      onError={() => {
        setFailed(true);
      }}
      src={address}
    />
  );
}

function Link({ inline }: { readonly inline: Extract<Inline, { readonly kind: 'link' }> }): ReactElement {
  const go = use(LinkContext);
  const press = useLinkPress(() => {
    go?.(inline);
  });

  return go === null ? (
    <Inlines inlines={inline.inlines} />
  ) : (
    <span role="link" tabIndex={0} {...press}>
      <Inlines inlines={inline.inlines} />
    </span>
  );
}
