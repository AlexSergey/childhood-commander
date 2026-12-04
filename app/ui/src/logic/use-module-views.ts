import type { ViewBody } from '../ipc/bindings.generated';
import type { OpenView } from '../state/core-state';
import type { ModuleViewModel, ViewBodyModel } from './models';

import { useI18n } from '../i18n';
import { closeView } from '../ipc';
import { useCore } from '../state/store';
import { useSend } from './use-send';

type Resolve = ReturnType<typeof useI18n>['tText'];

const bodyModel = (body: ViewBody, tText: Resolve, close: () => void): ViewBodyModel => {
  switch (body.kind) {
    case 'confirm': {
      return {
        // Until plan 006 both buttons close the view.
        answer: close,
        confirm: tText(body.confirm),
        items: body.items.map(tText),
        kind: 'confirm',
        question: tText(body.question),
        tone: body.tone,
      };
    }
    case 'list': {
      return { items: body.items.map((item) => tText(item.text)), kind: 'list' };
    }
    case 'progress': {
      return { done: body.done, kind: 'progress', label: tText(body.label), total: body.total };
    }
    case 'text': {
      return { kind: 'text', text: tText(body.text) };
    }
  }
};

/** The open module views, in the order shown, with their texts resolved. */
export const useModuleViews = (): readonly ModuleViewModel[] => {
  const views = useCore((state) => state.views);
  const { tText } = useI18n();
  const send = useSend();

  return views.map((view: OpenView) => {
    const close = (): void => {
      send(() => closeView(view.id));
    };

    return { body: bodyModel(view.content.body, tText, close), close, id: view.id, title: tText(view.content.title) };
  });
};
