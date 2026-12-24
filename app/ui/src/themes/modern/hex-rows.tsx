import { memo, type ReactElement } from 'react';

import type { HexRowsProps } from '../../kit';
import type { HexRowModel, SelectedModel } from '../../logic/models';

import { byteColumns, bytesText } from './hex-columns';
import { hexPointAt } from './hex-point';
import { RowText } from './row-text';
import { RowsDocument } from './rows-document';

type RowProps = { readonly digits: number; readonly row: HexRowModel };

const offsetText = (offset: number, digits: number): string => offset.toString(16).toUpperCase().padStart(digits, '0');

const selectedOf = (selected: HexRowModel['selected']): null | SelectedModel =>
  selected === null ? null : { ...selected, lineEnd: false };

const isSame = (one: RowProps, other: RowProps): boolean =>
  one.digits === other.digits &&
  one.row.bytes === other.row.bytes &&
  one.row.marks === other.row.marks &&
  one.row.offset === other.row.offset &&
  one.row.selected?.from === other.row.selected?.from &&
  one.row.selected?.to === other.row.selected?.to;

/** Drawn again only when what is seen of it is other: a drag changes a few rows of all. */
const Row = memo(({ digits, row: { bytes, marks, offset, selected, text } }: RowProps): ReactElement => {
  const inText = selectedOf(selected);

  return (
    <div className="mk-text-row" data-offset={offset}>
      <span aria-hidden="true" className="mk-text-number mk-hex-offset">
        {offsetText(offset, digits)}
      </span>
      <span className="mk-text-line mk-hex-bytes">
        <RowText
          code={[]}
          marks={marks.map(byteColumns)}
          selected={inText === null ? null : byteColumns(inText)}
          text={bytesText(bytes)}
        />
      </span>
      <span className="mk-text-line mk-hex-text">
        <RowText code={[]} marks={marks} selected={inText} text={text} />
      </span>
    </div>
  );
}, isSame);
Row.displayName = 'Row';

/** The bytes of a file in rows of sixteen: the offset, the bytes and their characters. */
export function HexRows({ model }: HexRowsProps): ReactElement {
  const { digits, pane, rows, said } = model;

  return (
    <RowsDocument
      at={hexPointAt}
      foot={() => (
        <div className="mk-text-foot mk-hex-foot">
          <span aria-live="polite" className="mk-text-said">
            {said}
          </span>
        </div>
      )}
      model={model}
      pane={pane}
      wrapped={false}
    >
      {rows.map((row) => (
        <Row digits={digits} key={row.offset} row={row} />
      ))}
    </RowsDocument>
  );
}
