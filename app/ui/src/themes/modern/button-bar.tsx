import { type KeyboardEvent, type ReactElement, useEffect, useRef } from 'react';

import type { ButtonBarProps } from '../../kit';
import type { ButtonModel } from '../../logic/models';

import { Icon, iconForSymbol } from './icons';

// The toolbar's buttons in order, the arrange or Done button last.
const buttonsOf = (bar: HTMLElement): readonly HTMLElement[] => [...bar.querySelectorAll<HTMLElement>('button')];

/**
 * The user's buttons above the panels. ← → move the focus along the bar; while arranging a button is dragged to
 * another one's place or moved by ⇧← and ⇧→, and Escape or Done ends it.
 */
export function ButtonBar({ model }: ButtonBarProps): ReactElement {
  const barRef = useRef<HTMLDivElement>(null);
  const draggedRef = useRef<null | number>(null);
  // A moved button keeps the focus: the keyed list may take it out of the page for a moment.
  const focusedRef = useRef<null | number>(null);
  const order = model.buttons.map((button) => button.id).join();

  useEffect(() => {
    if (focusedRef.current !== null) {
      barRef.current?.querySelector<HTMLElement>(`[data-button="${focusedRef.current}"]`)?.focus();
      focusedRef.current = null;
    }
  }, [order]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>): void => {
    const bar = event.currentTarget;
    const target = event.target instanceof HTMLElement ? event.target : null;

    if (event.key === 'Escape' && model.arranging) {
      event.preventDefault();
      event.stopPropagation();
      model.stopArranging();

      return;
    }

    if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') {
      return;
    }
    const step = event.key === 'ArrowLeft' ? -1 : 1;
    const id = target?.dataset.button === undefined ? null : Number(target.dataset.button);
    const index = model.buttons.findIndex((button) => button.id === id);

    if (event.shiftKey) {
      // Shift outside the arranging mode is not the bar's key.
      if (model.arranging && index >= 0 && model.buttons[index + step] !== undefined) {
        event.preventDefault();
        event.stopPropagation();
        focusedRef.current = model.buttons[index]?.id ?? null;
        model.move(model.buttons[index]?.id ?? 0, index + step);
      }

      return;
    }
    if (event.altKey || event.ctrlKey || event.metaKey || target === null) {
      return;
    }

    const all = buttonsOf(bar);
    const next = all[all.indexOf(target) + step];

    event.preventDefault();
    event.stopPropagation();
    next?.focus();
  };

  return (
    <div
      aria-label={model.label}
      className="mk-buttons"
      data-arranging={model.arranging ? '' : undefined}
      onKeyDown={onKeyDown}
      ref={barRef}
      role="toolbar"
    >
      <div className="mk-buttons-list">
        {model.buttons.map((button, index) => (
          <BarButton button={button} draggedRef={draggedRef} index={index} key={button.id} model={model} />
        ))}
      </div>
      {model.arranging ? (
        <>
          <span className="mk-buttons-hint">{model.arrangeHint}</span>
          <button
            className="mk-button mk-buttons-arrange"
            data-size="small"
            data-variant="secondary"
            onClick={model.stopArranging}
            type="button"
          >
            {model.doneLabel}
          </button>
        </>
      ) : (
        <button
          className="mk-button mk-buttons-arrange"
          data-size="small"
          data-variant="ghost"
          onClick={model.startArranging}
          type="button"
        >
          {model.arrangeLabel}
        </button>
      )}
    </div>
  );
}

function BarButton({
  button,
  draggedRef,
  index,
  model,
}: {
  readonly button: ButtonModel;
  readonly draggedRef: { current: null | number };
  readonly index: number;
  readonly model: ButtonBarProps['model'];
}): ReactElement {
  return (
    <button
      aria-disabled={button.enabled ? undefined : true}
      className="mk-button mk-buttons-button"
      data-button={button.id}
      data-size="small"
      data-variant="ghost"
      draggable={model.arranging}
      onClick={button.run}
      onDragEnd={() => {
        draggedRef.current = null;
      }}
      onDragOver={(event) => {
        if (model.arranging && draggedRef.current !== null) {
          event.preventDefault();
        }
      }}
      onDragStart={(event) => {
        draggedRef.current = button.id;
        event.dataTransfer.effectAllowed = 'move';
        event.dataTransfer.setData('text/plain', String(button.id));
      }}
      onDrop={(event) => {
        event.preventDefault();
        const from = draggedRef.current;

        draggedRef.current = null;
        if (model.arranging && from !== null && from !== button.id) {
          model.move(from, index);
        }
      }}
      title={button.title}
      type="button"
    >
      {button.symbol === null ? null : <Icon name={iconForSymbol(button.symbol)} />}
      <span>{button.label}</span>
    </button>
  );
}
