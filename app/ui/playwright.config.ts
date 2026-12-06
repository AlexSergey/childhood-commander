import { defineConfig, devices } from '@playwright/test';

// UI e2e and visual tests (docs/testing.md): the production build served by `vite preview` with the app's production
// CSP, the Rust core mocked. WebKit is the reference engine: the app runs in WebKit on macOS.
const viewport = { height: 760, width: 1200 };

export default defineConfig({
  // A changed word is a few hundred pixels: the tolerance only absorbs anti-aliasing noise.
  expect: { toHaveScreenshot: { maxDiffPixels: 50 } },
  forbidOnly: true,
  fullyParallel: true,
  outputDir: '../../test-results/ui',
  projects: [
    { name: 'webkit', use: { ...devices['Desktop Safari'], viewport } },
    { name: 'chromium', use: { ...devices['Desktop Chrome'], viewport } },
  ],
  reporter: [['list'], ['html', { open: 'never', outputFolder: '../../playwright-report' }]],
  snapshotPathTemplate: '{testDir}/screenshots/{testFilePath}/{arg}-{projectName}{ext}',
  testDir: 'e2e',
  // The dates and the numbers on the screenshots are the same in every place the tests run.
  use: { baseURL: 'http://localhost:4173', locale: 'en-US', timezoneId: 'UTC' },
  webServer: {
    command: 'npm run build && npm run preview -- --port 4173 --strictPort',
    reuseExistingServer: false,
    url: 'http://localhost:4173',
  },
});
