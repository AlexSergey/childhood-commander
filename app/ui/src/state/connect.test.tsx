import { render, waitFor } from '@testing-library/react';
import { StrictMode, useEffect } from 'react';
import { describe, expect, it } from 'vitest';

import type { AppInfo, Dictionary, SettingsView, Snapshot } from '../ipc/bindings.generated';

import { activatePanel } from '../ipc';
import { calls, mockCore, pushEvents, refuse } from '../ipc/mock';
import { dictionary, events, settingsView, snapshot, text } from '../test/fixtures';
import { connectCore, send } from './connect';
import { CoreContext, type CoreStore, createCoreStore } from './store';

const answers = {
  appInfo: (): AppInfo => ({ build: { kind: 'release' }, name: 'Childhood Commander', version: '0.1.0' }),
  getDictionary: (): Dictionary => dictionary,
  getSettings: (): SettingsView => settingsView,
  hello: (): Snapshot => snapshot,
};

const names = (): readonly string[] => calls().map((call) => call.command);

const Connector = ({ store }: { readonly store: CoreStore }): null => {
  useEffect(() => {
    void connectCore(store);
  }, [store]);

  return null;
};

describe('connectCore', () => {
  describe('negative cases', () => {
    it('connects once under StrictMode', async () => {
      mockCore(answers);
      const store = createCoreStore();

      render(
        <StrictMode>
          <CoreContext value={store}>
            <Connector store={store} />
          </CoreContext>
        </StrictMode>,
      );

      await waitFor(() => {
        expect(store.getState().appInfo).not.toBeNull();
      });
      expect(names().filter((name) => name === 'hello')).toHaveLength(1);
      expect(names().filter((name) => name === 'subscribe')).toHaveLength(1);
    });

    it('surfaces an unexpected failure once instead of rejecting', async () => {
      mockCore(answers);
      const base = createCoreStore();
      const store: CoreStore = {
        ...base,
        dispatch: (action) => {
          if (action.type === 'snapshot-loaded') {
            throw new Error('broken');
          }

          base.dispatch(action);
        },
      };

      await expect(connectCore(store)).resolves.toBeUndefined();

      expect(base.getState().refusal?.code).toBe('internal');
    });

    it('records an internal refusal and no snapshot when the core does not answer hello', async () => {
      mockCore({});
      const store = createCoreStore();

      await connectCore(store);

      expect(store.getState().snapshot).toBeNull();
      expect(store.getState().refusal?.code).toBe('internal');
    });

    it('a refused get_settings shows the notice and keeps the settings null', async () => {
      const refused = text('core.error.internal');
      mockCore({ ...answers, getSettings: () => refuse('internal', refused) });
      const store = createCoreStore();

      await connectCore(store);

      expect(store.getState().notice).toEqual(refused);
      expect(store.getState().settings).toBeNull();
      expect(store.getState().appInfo).not.toBeNull();
    });

    it('applies the events that come after a failed start instead of holding them', async () => {
      mockCore({});
      const store = createCoreStore();

      await connectCore(store);
      pushEvents(events.moduleShows);

      expect(store.getState().views).toHaveLength(1);
    });
  });

  describe('positive cases', () => {
    it('connects a store once and hands the same connection to a second call', async () => {
      mockCore(answers);
      const store = createCoreStore();

      const first = connectCore(store);

      expect(connectCore(store)).toBe(first);
      await first;
      expect(names().filter((name) => name === 'hello')).toHaveLength(1);
    });

    it('connecting reads the settings once after hello', async () => {
      mockCore(answers);
      const store = createCoreStore();

      await connectCore(store);

      await waitFor(() => {
        expect(store.getState().settings).toEqual(settingsView);
      });
      expect(names().filter((name) => name === 'get_settings')).toHaveLength(1);
      expect(names().indexOf('get_settings')).toBeGreaterThan(names().indexOf('hello'));
    });

    it('subscribes before hello', async () => {
      mockCore(answers);

      await connectCore(createCoreStore());

      expect(names().slice(0, 2)).toEqual(['subscribe', 'hello']);
    });

    it('loads the snapshot, the dictionary and the app info', async () => {
      mockCore(answers);
      const store = createCoreStore();

      await connectCore(store);

      expect(store.getState().snapshot).toEqual(snapshot);
      expect(store.getState().dictionary).toEqual(dictionary);
      expect(store.getState().appInfo?.name).toBe('Childhood Commander');
    });

    it('applies an event delivered before hello resolves', async () => {
      mockCore({
        ...answers,
        hello: (): Snapshot => {
          pushEvents(events.themeChanged);

          return snapshot;
        },
      });
      const store = createCoreStore();

      await connectCore(store);

      expect(store.getState().snapshot?.theme).toBe('dark');
    });

    it('keeps the newer dictionary when an older load answers last', async () => {
      const russian = { 'core.files.count.one': '{count} файл' };
      const resolvers: Record<string, (value: Dictionary) => void> = {};
      const pending = (locale: string): Promise<Dictionary> =>
        new Promise((resolve) => {
          resolvers[locale] = resolve;
        });
      mockCore({ ...answers, getDictionary: (args): Promise<Dictionary> => pending(String(args.locale)) });
      const store = createCoreStore();
      const connected = connectCore(store);

      await waitFor(() => {
        expect(resolvers.en).toBeDefined();
      });
      pushEvents(events.localeChanged);
      await waitFor(() => {
        expect(resolvers.ru).toBeDefined();
      });
      resolvers.ru?.(russian);
      await waitFor(() => {
        expect(store.getState().dictionary).toEqual(russian);
      });
      resolvers.en?.(dictionary);
      await connected;

      expect(store.getState().dictionary).toEqual(russian);
    });

    it('loads the new dictionary on locale-changed', async () => {
      const russian = { 'core.files.count.one': '{count} файл' };
      mockCore({ ...answers, getDictionary: (args): Dictionary => (args.locale === 'ru' ? russian : dictionary) });
      const store = createCoreStore();

      await connectCore(store);
      pushEvents(events.localeChanged);

      await waitFor(() => {
        expect(store.getState().dictionary).toEqual(russian);
      });
      expect(store.getState().snapshot?.locale).toBe('ru');
    });
  });
});

describe('send', () => {
  describe('negative cases', () => {
    it('records the refusal of a command', async () => {
      mockCore({ ...answers, activatePanel: () => refuse('unknown-panel', text('core.error.unknown-panel')) });
      const store = createCoreStore();

      await send(store, () => activatePanel('left'));

      expect(store.getState().refusal?.code).toBe('unknown-panel');
      expect(store.getState().notice?.key).toBe('core.error.unknown-panel');
    });

    it('an unexpected failure of a command is not swallowed', async () => {
      const store = createCoreStore();

      await expect(
        send(store, () => {
          throw new Error('broken');
        }),
      ).rejects.toThrow('broken');
      expect(store.getState().refusal).toBeNull();
    });

    it('a failure that arrives before the reply stays', async () => {
      mockCore({
        ...answers,
        activatePanel: () => {
          pushEvents(events.actionFailed);
        },
      });
      const store = createCoreStore();
      await connectCore(store);

      await send(store, () => activatePanel('left'));

      expect(store.getState().notice).toEqual(events.actionFailed.reason);
    });

    it('a successful row request keeps the notice', async () => {
      mockCore({ ...answers, activatePanel: () => undefined });
      const store = createCoreStore();
      store.dispatch({ refusal: { code: 'x', fields: [], text: text('core.error.x') }, type: 'command-refused' });

      await send(store, () => activatePanel('left'), 'keeps');

      expect(store.getState().notice?.key).toBe('core.error.x');
      expect(store.getState().refusal?.code).toBe('x');
    });
  });

  describe('positive cases', () => {
    it('a refused row request still shows its refusal', async () => {
      mockCore({ ...answers, activatePanel: () => refuse('unknown-panel', text('core.error.unknown-panel')) });
      const store = createCoreStore();

      await send(store, () => activatePanel('left'), 'keeps');

      expect(store.getState().notice?.key).toBe('core.error.unknown-panel');
    });

    it('a successful command clears the notice', async () => {
      mockCore({ ...answers, activatePanel: () => undefined });
      const store = createCoreStore();

      store.dispatch({ refusal: { code: 'x', fields: [], text: text('core.error.x') }, type: 'command-refused' });
      await send(store, () => activatePanel('left'));

      expect(store.getState().notice).toBeNull();
    });
  });
});
