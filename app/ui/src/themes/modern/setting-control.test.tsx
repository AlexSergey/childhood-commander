/* eslint-disable testing-library/no-container, testing-library/no-node-access -- the aria-hidden segment has no role */
import { act, fireEvent, render, screen } from '@testing-library/react';
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it, vi } from 'vitest';

import type { AlwaysControl, ChoiceControl, NumberControl, ToggleControl } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { cssFilesUnder } from '../../test/css';
import { dictionary } from '../../test/fixtures';
import { SettingControl } from './setting-control';

const OPTIONS = ['a', 'b', 'c'].map((value) => ({ label: `Option ${value}`, value }));

const choice = (over: Partial<ChoiceControl> = {}): ChoiceControl => ({
  choose: vi.fn(),
  disabled: false,
  kind: 'choice',
  options: OPTIONS,
  value: 'a',
  ...over,
});

const toggle = (over: Partial<ToggleControl> = {}): ToggleControl => ({
  disabled: false,
  kind: 'toggle',
  set: vi.fn(),
  value: false,
  ...over,
});

const number = (over: Partial<NumberControl> = {}): NumberControl => ({
  disabled: false,
  kind: 'number',
  max: 60,
  min: 1,
  set: vi.fn(() => Promise.resolve()),
  value: 5,
  ...over,
});

const draw = (control: AlwaysControl | ChoiceControl | NumberControl | ToggleControl): ReturnType<typeof render> =>
  render(
    <I18nProvider core={dictionary} locale="en">
      <SettingControl control={control} describedBy={undefined} labelId="label" />
    </I18nProvider>,
  );

const controlsCss =
  cssFilesUnder(dirname(fileURLToPath(import.meta.url)))
    .find((file) => file.path.endsWith('controls.css'))
    ?.text.replaceAll(/\/\*[\s\S]*?\*\//g, '') ?? '';

describe('SettingControl', () => {
  describe('negative cases', () => {
    it('draws an always-asked row with no input', () => {
      const { container } = draw({ kind: 'always', text: 'Always asked' });

      expect(container.querySelector('input, button, select')).toBeNull();
      expect(screen.queryByRole('switch')).toBeNull();
    });

    it('a disabled segmented control chooses nothing on a click or an arrow', () => {
      const control = choice({ disabled: true });
      draw(control);

      const second = screen.getByRole('radio', { name: 'Option b' });
      fireEvent.click(second);
      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'ArrowRight' });

      expect(second).toBeDisabled();
      expect(screen.getByRole('radiogroup')).toHaveAttribute('aria-disabled', 'true');
      expect(control.choose).not.toHaveBeenCalled();
    });

    it('a value none of the options has draws no segment', () => {
      const { container } = draw(choice({ value: 'zzz' }));

      expect(container.querySelector('.mk-segment-indicator')).toBeNull();
    });

    it('the chosen option is not accent-filled', () => {
      const rules = [...controlsCss.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter((m) =>
        (m[1] ?? '').includes('.mk-segment'),
      );

      expect(rules.length).toBeGreaterThan(0);
      expect(rules.some((m) => (m[2] ?? '').includes('--accent-'))).toBe(false);
    });

    it('a disabled switch sets nothing on a click', () => {
      const control = toggle({ disabled: true });
      draw(control);

      fireEvent.click(screen.getByRole('switch'));

      expect(control.set).not.toHaveBeenCalled();
    });

    it('a number goes past neither of its bounds', () => {
      const low = number({ value: 1 });
      const { unmount } = draw(low);
      expect(screen.getByRole('button', { name: 'Less' })).toBeDisabled();
      fireEvent.keyDown(screen.getByRole('spinbutton'), { key: 'ArrowDown' });
      expect(low.set).not.toHaveBeenCalled();
      unmount();

      const high = number({ value: 60 });
      draw(high);
      expect(screen.getByRole('button', { name: 'More' })).toBeDisabled();
      fireEvent.keyDown(screen.getByRole('spinbutton'), { key: 'ArrowUp' });

      expect(high.set).not.toHaveBeenCalled();
    });

    it('a disabled number sets nothing', () => {
      const control = number({ disabled: true });
      draw(control);

      fireEvent.click(screen.getByRole('button', { name: 'More' }));
      fireEvent.keyDown(screen.getByRole('spinbutton'), { key: 'ArrowUp' });

      expect(screen.getByRole('spinbutton')).toHaveAttribute('aria-disabled', 'true');
      expect(control.set).not.toHaveBeenCalled();
    });

    it("the switch's glow is the only value of its shadow", () => {
      const shadows = [...controlsCss.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .filter((m) => (m[1] ?? '').includes('.mk-switch::after') && (m[2] ?? '').includes('box-shadow'))
        .map((m) => m[2]?.match(/box-shadow: ([^;]+);/)?.[1]);

      expect(shadows).toEqual(['var(--glow-accent)']);
    });

    it('the chevron is hidden from assistive technology', () => {
      const { container } = draw(choice({ options: [...OPTIONS, { label: 'Option d', value: 'd' }] }));

      expect(container.querySelector('.mk-select-chevron')).toHaveAttribute('aria-hidden', 'true');
      expect(screen.getByRole('combobox')).toBeInTheDocument();
    });

    it('a disabled select and switch are disabled', () => {
      draw(choice({ disabled: true, options: [...OPTIONS, { label: 'Option d', value: 'd' }] }));
      draw(toggle({ disabled: true }));

      expect(screen.getByRole('combobox')).toBeDisabled();
      expect(screen.getByRole('switch')).toBeDisabled();
    });
  });

  describe('positive cases', () => {
    it('draws the always-asked text', () => {
      draw({ kind: 'always', text: 'Always asked' });

      expect(screen.getByText('Always asked')).toHaveClass('mk-setting-always');
    });

    it('the switch is on with aria-checked and its thumb', () => {
      const { container } = draw(toggle({ value: true }));

      expect(screen.getByRole('switch')).toHaveAttribute('aria-checked', 'true');
      expect(screen.getByRole('switch')).toHaveClass('mk-switch');
      expect(container.querySelector('.mk-switch > .mk-switch-thumb')).toHaveAttribute('aria-hidden', 'true');
    });

    it('a click sets the opposite value', () => {
      const control = toggle({ value: false });
      draw(control);

      fireEvent.click(screen.getByRole('switch'));

      expect(control.set).toHaveBeenCalledWith(true);
    });

    it('quick clicks count from the number asked for last, and later ones from the one drawn', async () => {
      const control = number();
      draw(control);
      const more = screen.getByRole('button', { name: 'More' });

      fireEvent.click(more);
      fireEvent.click(more);
      expect(vi.mocked(control.set).mock.calls).toEqual([[6], [7]]);
      await act(() => Promise.resolve());
      // The core refused both: the number drawn is still 5.
      fireEvent.click(more);

      expect(vi.mocked(control.set)).toHaveBeenLastCalledWith(6);
    });

    it('its buttons are named after the setting', () => {
      render(
        <I18nProvider core={dictionary} locale="en">
          <p id="label">Seconds</p>
          <SettingControl control={number()} describedBy={undefined} labelId="label" />
        </I18nProvider>,
      );

      expect(screen.getByRole('button', { name: 'Less Seconds' })).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'More Seconds' })).toBeInTheDocument();
    });

    it('a number is changed by its buttons and by the keys', () => {
      const control = number();
      draw(control);
      const field = screen.getByRole('spinbutton');
      expect(field).toHaveAttribute('aria-valuenow', '5');
      expect(field).toHaveTextContent('5');

      fireEvent.click(screen.getByRole('button', { name: 'More' }));
      fireEvent.click(screen.getByRole('button', { name: 'Less' }));
      for (const key of ['ArrowUp', 'ArrowDown', 'Home', 'End']) {
        fireEvent.keyDown(field, { key });
      }

      expect(vi.mocked(control.set).mock.calls).toEqual([[6], [5], [6], [5], [1], [60]]);
    });

    it('a choice of four is a select with its chevron', () => {
      const { container } = draw(choice({ options: [...OPTIONS, { label: 'Option d', value: 'd' }] }));

      expect(screen.getByRole('combobox')).toHaveClass('mk-select');
      expect(container.querySelector('.mk-select-box > .mk-select-chevron')).not.toBeNull();
    });

    it('a select chooses the option picked', () => {
      const control = choice({ options: [...OPTIONS, { label: 'Option d', value: 'd' }] });
      draw(control);

      fireEvent.change(screen.getByRole('combobox'), { target: { value: 'd' } });

      expect(control.choose).toHaveBeenCalledWith('d');
    });

    it('the segment sits under the chosen option', () => {
      const { container } = draw(choice({ value: 'b' }));
      const group = screen.getByRole('radiogroup');

      expect(group).toHaveClass('mk-track');
      expect(group.style.getPropertyValue('--segment-index')).toBe('1');
      expect(group.style.getPropertyValue('--segment-count')).toBe('3');
      expect(container.querySelector('.mk-track-segment.mk-segment-indicator')).not.toBeNull();
    });

    it('an arrow moves the choice and the segment', () => {
      const control = choice();
      const { rerender } = draw(control);

      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'ArrowRight' });

      expect(control.choose).toHaveBeenCalledWith('b');

      rerender(<SettingControl control={{ ...control, value: 'b' }} describedBy={undefined} labelId="label" />);

      expect(screen.getByRole('radiogroup').style.getPropertyValue('--segment-index')).toBe('1');
    });

    it('the arrows wrap at the ends', () => {
      const control = choice();
      draw(control);

      fireEvent.keyDown(screen.getByRole('radio', { name: 'Option a' }), { key: 'ArrowLeft' });

      expect(control.choose).toHaveBeenCalledWith('c');
    });

    it('only the chosen option is in the tab order', () => {
      draw(choice({ value: 'b' }));

      expect(screen.getByRole('radio', { name: 'Option a' })).toHaveAttribute('tabindex', '-1');
      expect(screen.getByRole('radio', { name: 'Option b' })).toHaveAttribute('tabindex', '0');
      expect(screen.getByRole('radio', { name: 'Option c' })).toHaveAttribute('tabindex', '-1');
    });
  });
});
