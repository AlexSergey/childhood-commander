import { type ReactElement, useEffect, useId, useRef } from 'react';

import type { DialogProps } from '../../kit';

import { useI18n } from '../../i18n';
import { isComposing } from '../../kit';
import { Icon, type IconName } from './icons';

/**
 * A modal `<dialog>` labelled by its title; `Escape` closes it unless `onKeyDown` handled it. With a `role`, a
 * description and `busy` it draws a question; without them it is the plain dialog of a module view. An `icon` is
 * drawn at the start of the title.
 */
export function Dialog({
  busy,
  children,
  describedBy,
  icon,
  onClose,
  onKeyDown,
  role,
  title,
}: DialogProps & { readonly icon?: IconName }): ReactElement {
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
      aria-busy={busy}
      aria-describedby={describedBy}
      aria-labelledby={titleId}
      className="mk-dialog"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onKeyDown={(event) => {
        onKeyDown?.(event.nativeEvent);
        if (event.key === 'Escape' && !event.nativeEvent.defaultPrevented && !isComposing(event.nativeEvent)) {
          event.preventDefault();
          if (!event.repeat) {
            onClose();
          }
        }
      }}
      ref={ref}
      role={role}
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
      <h2 className="mk-dialog-title" data-icon={icon === undefined ? undefined : ''} id={titleId}>
        {icon === undefined ? null : <Icon name={icon} />}
        {title}
      </h2>
      {children}
    </dialog>
  );
}
