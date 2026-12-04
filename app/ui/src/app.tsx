import { type JSX, useEffect, useState } from 'react';

import type { AppInfo } from './ipc/bindings.generated';

import { getAppInfo } from './ipc';

export const App = (): JSX.Element => {
  const [info, setInfo] = useState<AppInfo | null>(null);

  useEffect(() => {
    getAppInfo()
      .then(setInfo)
      .catch(() => {
        setInfo(null);
      });
  }, []);

  return (
    <main className="app">
      <h1 className="app-title">{info?.name ?? 'Childhood Commander'}</h1>
      <p className="app-version">{info === null ? 'Connecting to the core…' : `Version ${info.version}`}</p>
    </main>
  );
};
