import { type ReactElement, useEffect, useRef } from 'react';

import type { SettingsScreenProps } from '../../kit';

import { useI18n } from '../../i18n';
import { SearchField } from './search-field';
import { SettingsPage } from './settings-page';
import { SettingsSidebar } from './settings-sidebar';

/** What takes the focus inside a row: its first control, the checked radio of a segmented control. */
const FOCUSABLE = 'input, select, button:not([tabindex="-1"]), [tabindex="0"]';

const focusSearch = (root: HTMLElement | null): void => {
  root?.querySelector<HTMLInputElement>('input[type="search"]')?.focus();
};

/**
 * The settings as a full-window section: the sidebar and the page. An `Escape` nothing else used clears a query and
 * gives the search the focus, wherever the focus is on the screen; with no query it closes the screen.
 */
export function SettingsScreen({ editor, model }: SettingsScreenProps): ReactElement {
  const { t } = useI18n();
  const rootRef = useRef<HTMLElement>(null);
  const pageRef = useRef<HTMLDivElement>(null);
  const { close, search } = model;
  const { change, query } = search;

  useEffect(() => {
    const before = document.activeElement;
    // The current section takes the focus, not the search: an open screen shows no cursor in an empty field.
    rootRef.current?.querySelector<HTMLElement>('[aria-current="page"]')?.focus();

    return (): void => {
      if (before instanceof HTMLElement) {
        before.focus();
      }
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent): void => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.target instanceof HTMLSelectElement) {
        return;
      }
      if (query === '') {
        close();

        return;
      }
      // The query is cleared here, once: WebKit's own clearing of a search field is not wanted on top.
      event.preventDefault();
      change('');
      focusSearch(rootRef.current);
    };
    window.addEventListener('keydown', onKeyDown);

    return (): void => {
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [change, close, query]);

  const focusFirstControl = (): void => {
    pageRef.current?.querySelector('[data-setting]')?.querySelector<HTMLElement>(FOCUSABLE)?.focus();
  };

  return (
    <section aria-label={model.title} className="mk-settings-screen" ref={rootRef}>
      <SettingsSidebar
        back={close}
        label={t('ui.settings.sections')}
        search={
          <SearchField
            clearLabel={t('ui.settings.search.clear')}
            label={t('ui.settings.search.label')}
            onChange={change}
            onEnter={focusFirstControl}
            value={query}
          />
        }
        sections={model.sections}
      />
      <div className="mk-settings-scroll">
        <div className="mk-settings-page" ref={pageRef}>
          {search.hint === null ? null : <p className="mk-settings-hint">{search.hint}</p>}
          {model.page === null ? (
            <h1 className="mk-settings-title">{search.nothing}</h1>
          ) : (
            <SettingsPage editor={editor} notice={model.notice} page={model.page} />
          )}
        </div>
      </div>
    </section>
  );
}
