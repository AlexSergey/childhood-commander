import { type ReactElement, useEffect, useId, useRef } from 'react';

import type { SettingsSheetProps } from '../../kit';
import type { SettingRowModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';
import { SettingControl } from './setting-control';

/** The settings as a modal `<dialog>` labelled by its title; `Escape` and the close button close it. */
export function SettingsSheet({ onClose, rows, title }: SettingsSheetProps): ReactElement {
  const { t } = useI18n();
  const titleId = useId();
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const dialog = ref.current;
    const before = document.activeElement;

    if (dialog !== null && !dialog.open && typeof dialog.showModal === 'function') {
      dialog.showModal();
    }

    return (): void => {
      if (before instanceof HTMLElement) {
        before.focus();
      }
    };
  }, []);

  return (
    <dialog
      aria-labelledby={titleId}
      className="mk-dialog mk-settings"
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
      <button aria-label={t('ui.kit.close')} className="mk-button mk-dialog-close" onClick={onClose} type="button">
        <Icon name="close" />
      </button>
      <h2 className="mk-dialog-title" id={titleId}>
        {title}
      </h2>
      <ul className="mk-settings-rows">
        {rows.map((row) => (
          <SettingRow key={row.key} row={row} />
        ))}
      </ul>
    </dialog>
  );
}

function SettingRow({ row }: { readonly row: SettingRowModel }): ReactElement {
  const labelId = useId();
  const problemId = useId();

  return (
    <li className="mk-setting">
      <span className="mk-setting-label" id={labelId}>
        {row.label}
      </span>
      <SettingControl
        control={row.control}
        describedBy={row.problem === null ? undefined : problemId}
        labelId={labelId}
      />
      {row.problem === null ? null : (
        <p className="mk-setting-problem" id={problemId}>
          {row.problem}
        </p>
      )}
    </li>
  );
}
