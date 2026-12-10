import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';

import type { ButtonBarModel, ButtonModel } from '../../logic/models';

import { I18nProvider } from '../../i18n';
import { dictionary } from '../../test/fixtures';
import { ButtonBar } from './button-bar';

const button = (id: number, label: string, over: Partial<ButtonModel> = {}): ButtonModel => ({
  enabled: true,
  id,
  label,
  run: vi.fn(),
  symbol: null,
  title: `${label} title`,
  ...over,
});

const bar = (over: Partial<ButtonBarModel> = {}): ButtonBarModel => ({
  arrangeHint: 'Drag a button, or move it with ⇧← and ⇧→.',
  arrangeLabel: 'Arrange the buttons',
  arranging: false,
  buttons: [button(1, 'New folder', { symbol: 'folder' }), button(2, 'Edit', { enabled: false }), button(3, 'Menu')],
  doneLabel: 'Done',
  label: 'Buttons',
  move: vi.fn(),
  startArranging: vi.fn(),
  stopArranging: vi.fn(),
  ...over,
});

const show = (model: ButtonBarModel): void => {
  render(
    <I18nProvider core={dictionary} locale="en">
      <ButtonBar model={model} />
    </I18nProvider>,
  );
};

const named = (name: string): HTMLElement => screen.getByRole('button', { name });

describe('ButtonBar', () => {
  describe('negative cases', () => {
    it('a greyed button is aria-disabled and keeps its focus', () => {
      const model = bar();
      show(model);

      named('Edit').focus();

      expect(named('Edit')).toHaveAttribute('aria-disabled', 'true');
      expect(named('Edit')).toHaveFocus();
      expect(named('Edit')).not.toBeDisabled();
    });

    it('Shift+ArrowRight outside the arranging mode moves nothing', () => {
      const model = bar();
      show(model);

      fireEvent.keyDown(named('New folder'), { key: 'ArrowRight', shiftKey: true });

      expect(model.move).not.toHaveBeenCalled();
    });

    it('Escape outside the arranging mode ends nothing', () => {
      const model = bar();
      show(model);

      fireEvent.keyDown(named('New folder'), { key: 'Escape' });

      expect(model.stopArranging).not.toHaveBeenCalled();
    });

    it('shows no hint outside the arranging mode', () => {
      show(bar());

      expect(screen.queryByText('Drag a button, or move it with ⇧← and ⇧→.')).not.toBeInTheDocument();
    });

    it('a button dropped on its own place moves nothing', () => {
      const model = bar({ arranging: true });
      show(model);
      const transfer = { effectAllowed: '', setData: vi.fn() };

      fireEvent.dragStart(named('New folder'), { dataTransfer: transfer });
      fireEvent.drop(named('New folder'), { dataTransfer: transfer });

      expect(model.move).not.toHaveBeenCalled();
    });
  });

  describe('positive cases', () => {
    it('draws a toolbar labelled Buttons', () => {
      show(bar());

      expect(screen.getByRole('toolbar', { name: 'Buttons' })).toBeInTheDocument();
      expect(named('New folder')).toHaveAttribute('title', 'New folder title');
      expect(named('Arrange the buttons')).toBeInTheDocument();
    });

    it('many buttons keep Arrange the buttons outside the scrolling list', () => {
      const many = Array.from({ length: 40 }, (_, id) => button(id + 1, `Button ${id + 1}`));
      show(bar({ buttons: many }));

      // eslint-disable-next-line testing-library/no-node-access -- the list's wrapper has no role to query
      expect(named('Arrange the buttons').closest('.mk-buttons-list')).toBeNull();
      // eslint-disable-next-line testing-library/no-node-access -- the list's wrapper has no role to query
      expect(named('Button 40').closest('.mk-buttons-list')).not.toBeNull();
    });

    it('a click runs the button', () => {
      const model = bar();
      show(model);

      fireEvent.click(named('Menu'));

      expect(model.buttons[2]?.run).toHaveBeenCalledOnce();
    });

    it('ArrowRight moves the focus to the next button', () => {
      show(bar());
      named('New folder').focus();

      fireEvent.keyDown(named('New folder'), { key: 'ArrowRight' });

      expect(named('Edit')).toHaveFocus();
    });

    it('ArrowLeft on the first button keeps the focus', () => {
      show(bar());
      named('New folder').focus();

      fireEvent.keyDown(named('New folder'), { key: 'ArrowLeft' });

      expect(named('New folder')).toHaveFocus();
    });

    it('the arrange button starts the arranging', () => {
      const model = bar();
      show(model);

      fireEvent.click(named('Arrange the buttons'));

      expect(model.startArranging).toHaveBeenCalledOnce();
    });

    it('Shift+ArrowRight while arranging moves the button', () => {
      const model = bar({ arranging: true });
      show(model);

      fireEvent.keyDown(named('New folder'), { key: 'ArrowRight', shiftKey: true });

      expect(model.move).toHaveBeenCalledExactlyOnceWith(1, 1);
    });

    it('Shift+ArrowLeft while arranging moves the button before', () => {
      const model = bar({ arranging: true });
      show(model);

      fireEvent.keyDown(named('Menu'), { key: 'ArrowLeft', shiftKey: true });

      expect(model.move).toHaveBeenCalledExactlyOnceWith(3, 1);
    });

    it('dropping a button on another one sends its place', () => {
      const model = bar({ arranging: true });
      show(model);
      const transfer = { effectAllowed: '', setData: vi.fn() };

      fireEvent.dragStart(named('New folder'), { dataTransfer: transfer });
      fireEvent.dragOver(named('Menu'), { dataTransfer: transfer });
      fireEvent.drop(named('Menu'), { dataTransfer: transfer });

      expect(model.move).toHaveBeenCalledExactlyOnceWith(1, 2);
    });

    it('while arranging the buttons are draggable, the hint and Done show', () => {
      show(bar({ arranging: true }));

      expect(named('New folder')).toHaveAttribute('draggable', 'true');
      expect(screen.getByText('Drag a button, or move it with ⇧← and ⇧→.')).toBeInTheDocument();
      expect(named('Done')).toBeInTheDocument();
      expect(screen.queryByRole('button', { name: 'Arrange the buttons' })).not.toBeInTheDocument();
    });

    it('Done and Escape end the arranging', () => {
      const model = bar({ arranging: true });
      show(model);

      fireEvent.click(named('Done'));
      fireEvent.keyDown(named('Menu'), { key: 'Escape' });

      expect(model.stopArranging).toHaveBeenCalledTimes(2);
    });
  });
});
