import AxeBuilder from '@axe-core/playwright';
import { expect, test, type Page } from '@playwright/test';

const systemStatus = {
  status: 'ok',
  api_version: '1.0.0',
  checked_at: '2026-08-27T12:00:00Z',
  config_count: 0,
  dataset_count: 0,
  due_dataset_count: 0,
  artifact_counts: {},
  job_counts: { queued: 0, running: 0, completed: 0, failed: 0, cancelled: 0 },
  job_runtime: { execution_mode: 'inline', max_workers: 1, active_futures: 0 },
  pairs_job_counts: { queued: 0, running: 0, completed: 0, failed: 0, cancelled: 0 },
  pairs_job_runtime: { execution_mode: 'inline', max_workers: 1, active_futures: 0 },
  latest_run_id: null,
  latest_backtest_job_id: null,
  latest_pairs_backtest_job_id: null,
  latest_pairs_backtest_id: null,
  latest_research_workspace_id: null,
  warnings: [],
};

async function stubShellApi(page: Page) {
  await page.route('**/api/**', async (route) => {
    const pathname = new URL(route.request().url()).pathname.replace(/^\/api/, '');
    if (pathname === '/system/status') {
      await route.fulfill({ json: systemStatus });
      return;
    }
    if (
      pathname === '/configs' ||
      pathname === '/runs' ||
      pathname === '/research-workspaces' ||
      pathname === '/backtest/jobs'
    ) {
      await route.fulfill({ json: [] });
      return;
    }
    await route.fulfill({ status: 404, json: { detail: 'Not available in shell test' } });
  });
}

test.beforeEach(async ({ page }) => {
  await stubShellApi(page);
  await page.goto('/');
});

test('offers stable, shareable routes for every primary task', async ({ page }) => {
  await expect(page.getByRole('heading', { name: 'O que você quer fazer?' })).toBeVisible();

  const routes = [
    ['Comparar', '/comparar'],
    ['Simular', '/simular'],
    ['Resultados', '/resultados'],
    ['Laboratório', '/laboratorio'],
  ] as const;

  for (const [label, path] of routes) {
    await page.getByRole('link', { name: new RegExp(label, 'i') }).first().click();
    await expect(page).toHaveURL(new RegExp(`${path.replace('/', '\\/')}$`));
    await page.goto('/');
  }
});

test('serves a primary deep link directly from the production build', async ({ page }) => {
  await page.goto('/resultados');

  await expect(page).toHaveURL(/\/resultados$/);
  await expect(page.getByRole('heading', { name: 'Resultados', exact: true })).toBeVisible();
});

test('primary routes have no automatically detectable WCAG A/AA violations', async ({ page }) => {
  for (const path of ['/', '/comparar', '/simular', '/resultados', '/laboratorio']) {
    await page.goto(path);
    const results = await new AxeBuilder({ page })
      .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa'])
      .analyze();
    expect(results.violations, `violações em ${path}`).toEqual([]);
  }
});
