import {
  createContext,
  type KeyboardEvent,
  memo,
  type ReactElement,
  type ReactNode,
  use,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from 'react';

import type { Align, Block, DocumentItem, Inline, InlineStyle } from '../../ipc/bindings.generated';
import type { CodeBlock, CodeRunModel, DocumentColours, DocumentModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { stopMenu, useLinkPress } from '../../kit';
import { useSideways } from './use-sideways';

/** What the blocks ask of the page they are on. */
export type PageActs = {
  /** Goes from the text of a footnote back to its mark. */
  readonly backToMark: (label: string) => void;
  readonly colours: DocumentColours;
  readonly follow: DocumentModel['follow'];
  readonly goTo: DocumentModel['goTo'];
  /** Goes from `mark` to the text of its footnote. */
  readonly goToFootnote: (label: string, mark: HTMLElement) => void;
};

type LinkInline = Extract<Inline, { readonly kind: 'link' }>;
type TableBlock = Extract<Block, { readonly kind: 'table' }>;

/** `null` outside a page, where nothing is drawn. */
export const PageContext = createContext<null | PageActs>(null);

/** Whether what is drawn is a part of a link, which holds no button. */
const InLinkContext = createContext(false);

const usePageActs = (): PageActs => {
  const acts = use(PageContext);

  if (acts === null) {
    throw new Error('a block is drawn outside a page');
  }

  return acts;
};

// The viewer has a heading of its own above: those of the file begin below it.
const HEADINGS = ['h2', 'h3', 'h4', 'h5', 'h6'] as const;

const STYLES = {
  emphasis: 'em',
  key: 'kbd',
  strikethrough: 'del',
  strong: 'strong',
  sub: 'sub',
  sup: 'sup',
} as const satisfies Record<InlineStyle, string>;

/** Blocks under each other, each drawn once however much comes after it. */
export function Blocks({ blocks }: { readonly blocks: readonly Block[] }): ReactElement {
  return (
    <>
      {blocks.map((block, index) => (
        // eslint-disable-next-line @eslint-react/no-array-index-key -- a document does not change: its place is what a block is
        <DrawnBlock block={block} key={index} />
      ))}
    </>
  );
}

const DrawnBlock = memo(({ block }: { readonly block: Block }): ReactElement => {
  switch (block.kind) {
    case 'code': {
      return <Code block={block} />;
    }
    case 'details': {
      return <Details blocks={block.blocks} summary={block.summary} />;
    }
    case 'footnote': {
      return <Footnote blocks={block.blocks} label={block.label} />;
    }
    case 'heading': {
      const Heading = HEADINGS[Math.min(Math.max(block.level, 1), HEADINGS.length) - 1] ?? 'h6';

      return (
        <Heading className="mk-md-heading" data-level={block.level} dir="auto">
          <Inlines inlines={block.inlines} />
        </Heading>
      );
    }
    case 'list': {
      const items = block.items.map((item, index) => (
        // eslint-disable-next-line @eslint-react/no-array-index-key -- as the blocks
        <Item item={item} key={index} />
      ));

      return block.start === null ? <ul>{items}</ul> : <ol start={block.start}>{items}</ol>;
    }
    case 'paragraph': {
      return (
        <p dir="auto">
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
      return <Table block={block} />;
    }
  }
});
DrawnBlock.displayName = 'DrawnBlock';

const Item = memo(({ item }: { readonly item: DocumentItem }): ReactElement => {
  const { t } = useI18n();
  const { blocks, task } = item;

  return task === null ? (
    <li>
      <Blocks blocks={blocks} />
    </li>
  ) : (
    <li className="mk-md-task">
      <input aria-label={t(task ? 'ui.viewer.done' : 'ui.viewer.not-done')} checked={task} disabled type="checkbox" />
      <div>
        <Blocks blocks={blocks} />
      </div>
    </li>
  );
});
Item.displayName = 'Item';

const Row = memo(
  ({ align, row }: { readonly align: readonly Align[]; readonly row: readonly Inline[][] }): ReactElement => (
    <tr>
      <Cells align={align} cells={row} of="td" />
    </tr>
  ),
);
Row.displayName = 'Row';

function Cells({
  align,
  cells,
  of: Cell,
}: {
  readonly align: readonly Align[];
  readonly cells: readonly Inline[][];
  readonly of: 'td' | 'th';
}): ReactElement {
  return (
    <>
      {cells.map((cell, index) => (
        <Cell
          data-align={align[index]}
          dir="auto"
          // eslint-disable-next-line @eslint-react/no-array-index-key -- as the blocks
          key={index}
          scope={Cell === 'th' ? 'col' : undefined}
        >
          <Inlines inlines={cell} />
        </Cell>
      ))}
    </>
  );
}

function Details({
  blocks,
  summary,
}: {
  readonly blocks: readonly Block[];
  readonly summary: readonly Inline[];
}): ReactElement {
  // Here and not left to the browser: a key of the panels is taken from it, and Enter is one.
  const onKeyDown = (event: KeyboardEvent<HTMLElement>): void => {
    const details = event.currentTarget.parentElement;

    // A link among the words has its own.
    if (event.target !== event.currentTarget) {
      return;
    }
    if ((event.key === 'Enter' || event.key === ' ') && details instanceof HTMLDetailsElement) {
      event.preventDefault();
      details.open = !details.open;
    }
  };

  return (
    <details>
      <summary dir="auto" onKeyDown={onKeyDown}>
        <Inlines inlines={summary} />
      </summary>
      <Blocks blocks={blocks} />
    </details>
  );
}

function Footnote({ blocks, label }: { readonly blocks: readonly Block[]; readonly label: string }): ReactElement {
  const { backToMark, goTo } = usePageActs();

  return (
    <div className="mk-md-footnote" data-footnote={label}>
      {goTo === null ? (
        <span className="mk-md-label">{label}</span>
      ) : (
        <button
          className="mk-md-mark"
          onClick={() => {
            backToMark(label);
          }}
          type="button"
        >
          {label}
        </button>
      )}
      <div>
        <Blocks blocks={blocks} />
      </div>
    </div>
  );
}

/** `text` with each of `runs` in its class. */
const coloured = (text: string, runs: readonly CodeRunModel[]): ReactNode => {
  const parts: ReactNode[] = [];
  let drawn = 0;

  for (const { classes, from, to } of runs) {
    parts.push(
      text.slice(drawn, from),
      <span className={classes} key={from}>
        {text.slice(from, to)}
      </span>,
    );
    drawn = to;
  }
  parts.push(text.slice(drawn));

  return parts;
};

/** A block of code; its colours are asked for while it is in view. */
function Code({ block }: { readonly block: CodeBlock }): ReactElement {
  const { colours } = usePageActs();
  const { t } = useI18n();
  const ref = useRef<HTMLPreElement>(null);
  const sideways = useSideways(ref, t('ui.viewer.code'));
  const runs = useSyncExternalStore(colours.subscribe, () => colours.runsOf(block));

  useEffect(() => {
    const element = ref.current;

    if (element === null || block.language === null) {
      return;
    }
    let leave: (() => void) | null = null;
    const observer = new IntersectionObserver((entries) => {
      const isSeen = entries.at(-1)?.isIntersecting === true;

      if (isSeen) {
        leave ??= colours.ask(block);
      } else {
        leave?.();
        leave = null;
      }
    });

    observer.observe(element);

    return (): void => {
      observer.disconnect();
      leave?.();
    };
  }, [block, colours]);

  return (
    <pre className="mk-md-code" dir="ltr" ref={ref} {...sideways}>
      <code>{runs.length === 0 ? block.text : coloured(block.text, runs)}</code>
    </pre>
  );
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
      return <Mark label={inline.label} />;
    }
    case 'image': {
      return <Image address={inline.address} alt={inline.alt} />;
    }
    case 'link': {
      return <Link link={inline} />;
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

/** A picture of the folder; its words in a frame when it has no address or does not load. */
function Image({ address, alt }: { readonly address: null | string; readonly alt: string }): ReactElement {
  const { t } = useI18n();
  const [failed, setFailed] = useState<null | string>(null);

  return address === null || address === failed ? (
    <span className="mk-md-no-picture">
      <span className="mk-md-no-picture-why">{t('ui.viewer.picture-not-shown')}</span>
      {alt === '' ? null : <span> {alt}</span>}
    </span>
  ) : (
    <img
      alt={alt}
      draggable={false}
      loading="lazy"
      onContextMenu={stopMenu}
      onError={() => {
        setFailed(address);
      }}
      src={address}
    />
  );
}

function Inlines({ inlines }: { readonly inlines: readonly Inline[] }): ReactElement {
  return (
    <>
      {inlines.map((inline, index) => (
        // eslint-disable-next-line @eslint-react/no-array-index-key -- as the blocks
        <DrawnInline inline={inline} key={index} />
      ))}
    </>
  );
}

/**
 * A link. It has no address, so that nothing the web view does by itself, a drag, a menu or a middle click, has one. And
 * it is no `button`, whose words are a box that the line does not go on from. Text where no link is followed.
 */
function Link({ link: { here, inlines, link } }: { readonly link: LinkInline }): ReactElement {
  const { follow, goTo } = usePageActs();
  const press = useLinkPress(() => {
    if (here === null) {
      follow?.(link);
    } else {
      goTo?.(here);
    }
  });

  if ((here === null ? follow : goTo) === null) {
    return <Inlines inlines={inlines} />;
  }

  return (
    <span className="mk-md-link" role="link" tabIndex={0} {...press}>
      <InLinkContext value={true}>
        <Inlines inlines={inlines} />
      </InLinkContext>
    </span>
  );
}

/**
 * The mark of a footnote, only read inside a link and in a page that goes nowhere. Its label is text of the line, so
 * that no line ends between it and the word before it, as one may before a button; the button lies over it.
 */
function Mark({ label }: { readonly label: string }): ReactElement {
  const { goTo, goToFootnote } = usePageActs();
  const isInLink = use(InLinkContext);

  // Where nothing goes anywhere, as in the quick view, a mark is text as a link is.
  if (isInLink || goTo === null) {
    return <sup>{label}</sup>;
  }

  return (
    <sup className="mk-md-ref">
      <span aria-hidden="true">{label}</span>
      <button
        aria-label={label}
        className="mk-md-mark"
        data-footnote-mark={label}
        onClick={(event) => {
          goToFootnote(label, event.currentTarget);
        }}
        type="button"
      />
    </sup>
  );
}

function Table({ block }: { readonly block: TableBlock }): ReactElement {
  const { t } = useI18n();
  const ref = useRef<HTMLDivElement>(null);
  const sideways = useSideways(ref, t('ui.viewer.table.plain'));

  return (
    <div className="mk-md-table" ref={ref} {...sideways}>
      <table>
        <thead>
          <tr>
            <Cells align={block.align} cells={block.head} of="th" />
          </tr>
        </thead>
        <tbody>
          {block.rows.map((row, index) => (
            // eslint-disable-next-line @eslint-react/no-array-index-key -- as the blocks
            <Row align={block.align} key={index} row={row} />
          ))}
        </tbody>
      </table>
    </div>
  );
}
