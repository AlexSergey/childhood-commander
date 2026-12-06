import { type ReactElement, useEffect, useId, useRef } from 'react';

import type { DialogProps } from '../../kit';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** A modal `<dialog>` labelled by its title; `Escape` closes it. */
export function Dialog({ children, onClose, title }: DialogProps): ReactElement {
  const { t } = useI18n();
  const titleId = useId();
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    const before = document.activeElement;

    if (dialog !== null && !dialog.open && typeof dialog.showModal === 'function') {
      dialog.showModal();
    }
    // showModal focuses the first control; the safe default of the content wins once the dialog is open.
    dialog?.querySelector<HTMLElement>('[data-default]')?.focus();

    return (): void => {
      if (before instanceof HTMLElement) {
        before.focus();
      }
    };
  }, []);

  return (
    <dialog
      aria-labelledby={titleId}
      className="mk-dialog"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          onClose();
        }
      }}
      ref={ref}
    >
      <button
        aria-label={t('ui.kit.close')}
        className="mk-icon-button mk-dialog-close"
        data-size="small"
        onClick={onClose}
        type="button"
      >
        <Icon name="close" />
      </button>
      <h2 className="mk-dialog-title" id={titleId}>
        {title}
      </h2>
      {children}
    </dialog>
  );
}
