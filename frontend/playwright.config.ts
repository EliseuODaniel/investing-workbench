import { defineConfig, devices } from '@playwright/test';

const port = Number(process.env.PLAYWRIGHT_PORT ?? 41739);
const baseURL = `http://127.0.0.1:${port}`;

export default defineConfig({
  testDir: './e2e',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 2 : 0,
  workers: process.env.CI ? 1 : undefined,
  reporter: process.env.CI
    ? [['github'], ['html', { open: 'never', outputFolder: 'playwright-report' }]]
    : 'list',
  use: {
    baseURL,
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'desktop-chromium', use: { ...devices['Desktop Chrome'] } },
    { name: 'mobile-chromium', use: { ...devices['Pixel 7'] } },
  ],
  webServer: {
    command: process.env.CI
      ? `npm run preview -- --host 127.0.0.1 --port ${port} --strictPort`
      : `npm run build && npm run preview -- --host 127.0.0.1 --port ${port} --strictPort`,
    env: {
      VITE_API_BASE: '/api',
    },
    url: baseURL,
    // Never validate an unrelated application that happens to own the test port.
    // `strictPort` then turns a collision into an explicit startup failure.
    reuseExistingServer: false,
    timeout: 120_000,
  },
});
