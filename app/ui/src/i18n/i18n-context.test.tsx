import { render, renderHook, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { I18nProvider, useI18n } from './i18n-context';

const Probe = (): string => {
  const { t, tText } = useI18n();

  return `${t('ui.app.title', { name: { kind: 'text', value: 'App' }, version: { kind: 'text', value: '1.2.3' } })}|${tText({ args: {}, key: 'core.zone.name' })}`;
};

describe('I18nProvider', () => {
  describe('negative cases', () => {
    it('throws when useI18n is used outside its provider', () => {
      expect(() => renderHook(() => useI18n())).toThrow('I18nProvider');
    });

    it('falls back to English for a missing key', () => {
      render(
        <I18nProvider core={{}} locale="ru">
          <p>{<Probe />}</p>
        </I18nProvider>,
      );
      expect(screen.getByText('App · Version 1.2.3|core.zone.name')).toBeInTheDocument();
    });
  });

  describe('positive cases', () => {
    it('t() resolves a UI key', () => {
      render(
        <I18nProvider core={{ 'core.zone.name': 'Disk' }} locale="en">
          <p>{<Probe />}</p>
        </I18nProvider>,
      );
      expect(screen.getByText('App · Version 1.2.3|Disk')).toBeInTheDocument();
    });

    it('lets the core dictionary override the English fill', () => {
      render(
        <I18nProvider core={{ 'ui.app.title': '{name} · Версия {version}' }} locale="ru">
          <p>{<Probe />}</p>
        </I18nProvider>,
      );
      expect(screen.getByText('App · Версия 1.2.3|core.zone.name')).toBeInTheDocument();
    });
  });
});
