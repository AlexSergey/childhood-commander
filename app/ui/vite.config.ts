import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

import tauriConfig from '../tauri/tauri.conf.json' with { type: 'json' };

// The Tauri dev server: a fixed port the shell's `devUrl` points at.
export default defineConfig({
  build: {
    // macOS 13's WebKit, the minimum system version of the app: the baseline is Safari 16.0.
    cssTarget: 'safari16',
    target: 'safari16',
  },
  clearScreen: false,
  plugins: [react()],
  // The built page is served with the app's production policy, so a breach fails the e2e tests.
  preview: { headers: { 'Content-Security-Policy': tauriConfig.app.security.csp } },
  server: {
    // Tauri injects its CSP only into the pages it serves itself; the dev server's page gets the shell's `devCsp` here.
    headers: { 'Content-Security-Policy': tauriConfig.app.security.devCsp },
    port: 1420,
    strictPort: true,
  },
  // The worker of the viewer's colours is a module: it loads the parser of one language as a chunk of its own.
  worker: { format: 'es' },
});
