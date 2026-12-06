import { type KeyboardEvent, type ReactElement, type ReactNode, useRef } from 'react';

import type { SettingsSectionModel } from '../../logic/models';

import { useI18n } from '../../i18n';
import { Icon } from './icons';

/** Where each key moves in the section list, from the section at `index` of `count`. */
const target = (key: string, index: number, count: number): null | number => {
  switch (key) {
    case 'ArrowDown': {
      return Math.min(index + 1, count - 1);
    }
    case 'ArrowUp': {
      return Math.max(index - 1, 0);
    }
    case 'End': {
      return count - 1;
    }
    case 'Home': {
      return 0;
    }
    default: {
      return null;
    }
  }
};

/** The Back button, the search slot and the `<nav>` of sections, one Tab stop for the list. */
export function SettingsSidebar({
  back,
  label,
  search,
  sections,
}: {
  readonly back: () => void;
  readonly label: string;
  readonly search: ReactNode;
  readonly sections: readonly SettingsSectionModel[];
}): ReactElement {
  const { t } = useI18n();
  const buttonsRef = useRef<(HTMLButtonElement | null)[]>([]);
  const firstModule = sections.findIndex((section) => section.kind === 'module');

  const onKeyDown = (event: KeyboardEvent, index: number): void => {
    const next = target(event.key, index, sections.length);

    if (next === null) {
      return;
    }

    event.preventDefault();

    if (next !== index) {
      sections[next]?.open();
      buttonsRef.current[next]?.focus();
    }
  };

  return (
    <div className="mk-settings-sidebar">
      <button className="mk-button mk-settings-back" data-variant="ghost" onClick={back} type="button">
        <Icon name="chevron-left" />
        {t('ui.settings.back')}
      </button>
      {search}
      <nav aria-label={label} className="mk-settings-nav">
        {sections.map((section, index) => (
          <SectionItem
            index={index}
            key={section.id}
            modulesHeading={index === firstModule ? t('ui.settings.modules') : null}
            onKeyDown={onKeyDown}
            refs={buttonsRef}
            section={section}
          />
        ))}
      </nav>
    </div>
  );
}

function SectionItem({
  index,
  modulesHeading,
  onKeyDown,
  refs,
  section,
}: {
  readonly index: number;
  readonly modulesHeading: null | string;
  readonly onKeyDown: (event: KeyboardEvent, index: number) => void;
  readonly refs: { readonly current: (HTMLButtonElement | null)[] };
  readonly section: SettingsSectionModel;
}): ReactElement {
  const { t } = useI18n();
  const { matches } = section;

  return (
    <>
      {modulesHeading === null ? null : <h2 className="mk-settings-nav-heading">{modulesHeading}</h2>}
      <button
        aria-current={section.current ? 'page' : undefined}
        className="mk-settings-section"
        onClick={section.open}
        onKeyDown={(event) => {
          onKeyDown(event, index);
        }}
        ref={(element) => {
          refs.current[index] = element;
        }}
        tabIndex={section.current ? 0 : -1}
        type="button"
      >
        <span className="mk-settings-section-title">{section.title}</span>
        {matches === null || matches === 0 ? null : (
          <span
            aria-label={t('ui.settings.search.matches', { count: { kind: 'count', value: matches } })}
            className="mk-settings-section-count"
          >
            {matches}
          </span>
        )}
      </button>
    </>
  );
}
