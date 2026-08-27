import { expect, test, type Page, type Route } from '@playwright/test';

const configs = [
  {
    name: 'sota_demo',
    path: 'configs/sota_demo.yaml',
    display_name: 'Estudo demonstrativo',
    strategies: ['Fixed Martingale'],
  },
];

const runs = [
  buildRun('run_alpha', 'alpha.yaml', 'Estratégia Alpha', '2026-08-25T12:00:00Z'),
  buildRun('run_beta', 'beta.yaml', 'Estratégia Beta', '2026-08-26T12:00:00Z'),
];

const investmentCatalog = {
  generated_at: '2026-08-27T12:00:00Z',
  categories: [{ category_id: 'etfs', label: 'ETFs', count: 2 }],
  instruments: [
    buildInstrument('BOVA11', 'BOVA11', 'Renda variável'),
    buildInstrument('IVVB11', 'IVVB11', 'Exterior'),
  ],
  presets: [
    {
      preset_id: 'sardinha_40_plus',
      label: 'Brasil versus exterior',
      description: 'Compara duas exposições simples e líquidas.',
      asset_ids: ['BOVA11', 'IVVB11'],
      goal_label: 'Entender diversificação geográfica.',
      default_start_date: '2021-01-01',
      default_benchmark_ids: ['selic_cash'],
    },
  ],
  benchmark_options: [
    {
      benchmark_id: 'selic_cash',
      label: 'SELIC / caixa',
      description: 'Referência conservadora.',
    },
  ],
  notes: [],
  sources: [],
};

const comparisonResponse = {
  generated_at: '2026-08-27T12:05:00Z',
  request: {
    asset_ids: ['BOVA11', 'IVVB11'],
    custom_portfolios: [],
    start_date: '2021-01-01',
    end_date: null,
    initial_capital: 10_000,
    monthly_contribution: 500,
    benchmark_ids: ['selic_cash'],
    fixed_income_study_mode: 'auto',
    fixed_income_tax_treatment: 'gross',
    fixed_income_window_frequency: 'monthly',
    decision_profile: {
      objective: 'balanced',
      horizon_years: 5,
      liquidity_need: 'monthly',
      mark_to_market_tolerance: 'medium',
      tax_view: 'gross',
      monthly_income_target: 0,
    },
    force_download: false,
  },
  catalog_snapshot: {},
  assumptions: ['Mesmo fluxo de aportes.'],
  results: [
    buildInvestmentResult('BOVA11', 'BOVA11', 18_500, 0.09, -0.18),
    buildInvestmentResult('IVVB11', 'IVVB11', 21_000, 0.12, -0.14),
  ],
  benchmarks: [],
  chart: { reference_series_id: null, series: [], points: [] },
  real_chart: { reference_series_id: null, series: [], points: [] },
  inflation: {
    label: 'IPCA acumulado',
    accumulated_rate: 0.32,
    purchasing_power_loss: 0.24,
    availability_start: '2021-01-01',
    availability_end: '2026-08-27',
    source_label: 'BCB',
  },
  class_summary: [],
  highlights: {
    best_final_value: buildInvestmentResult('IVVB11', 'IVVB11', 21_000, 0.12, -0.14),
    best_real_cagr: buildInvestmentResult('IVVB11', 'IVVB11', 21_000, 0.12, -0.14),
    most_defensive: buildInvestmentResult('IVVB11', 'IVVB11', 21_000, 0.12, -0.14),
    beats_inflation_count: 2,
    insights: ['IVVB11 terminou com o maior valor final nesta simulação.'],
  },
  warnings: [],
};

test('Comparar: preset, cenário, revisão e resultado formam uma jornada completa', async ({ page }) => {
  let receivedComparisonRequest: Record<string, unknown> | null = null;
  await installApiFixtures(page, async (route, pathname) => {
    if (pathname === '/investments/catalog') return fulfillJson(route, investmentCatalog);
    if (pathname === '/investments/workspaces/portfolios') return fulfillJson(route, []);
    if (pathname === '/investments/compare' && route.request().method() === 'POST') {
      receivedComparisonRequest = route.request().postDataJSON();
      return fulfillJson(route, comparisonResponse);
    }
    return false;
  });

  await page.goto('/comparar');
  await expect(page.getByRole('button', { name: /Brasil versus exterior/ })).toBeVisible();
  await page.getByRole('button', { name: 'Continuar' }).click();
  await expect(page.getByText('2. Defina o dinheiro e o periodo')).toBeVisible();
  await page.getByRole('button', { name: 'Continuar' }).click();
  await expect(page.getByText('3. Revise quem entra na comparacao')).toBeVisible();
  await page.getByRole('button', { name: 'Rodar estudo' }).click();

  await expect(page.getByText('Resultado didático')).toBeVisible();
  await expect(page.getByText('Melhor valor final')).toBeVisible();
  expect(receivedComparisonRequest).toMatchObject({
    asset_ids: ['BOVA11', 'IVVB11'],
    benchmark_ids: ['selic_cash'],
  });
});

test('Simular: seleciona estratégia, revisa parâmetros e enfileira o backtest', async ({ page }) => {
  let receivedBacktestRequest: Record<string, unknown> | null = null;
  const queuedJob = {
    job_id: 'job_e2e',
    job_type: 'backtest',
    status: 'queued',
    created_at: '2026-08-27T12:00:00Z',
    updated_at: '2026-08-27T12:00:00Z',
    attempt_count: 1,
    cancel_requested: false,
    request_payload: {},
    config_path: configs[0].path,
    strategy_names: ['Fixed Martingale'],
    progress: {
      phase: 'queued',
      message: 'Backtest na fila de execução.',
      percent: 0,
      updated_at: '2026-08-27T12:00:00Z',
    },
    result_available: false,
    events: [],
  };

  await installApiFixtures(page, async (route, pathname) => {
    if (pathname === '/backtests/strategy-catalog') {
      return fulfillJson(route, {
        title: 'Catálogo de estratégias',
        plain_language_summary: 'Escolha uma estratégia antes de configurar o teste.',
        generated_at: '2026-08-27T12:00:00Z',
        strategies: [],
        score_dimensions: [],
        radar_plan: [],
      });
    }
    if (pathname === '/strategy-setups/runs' || pathname === '/strategy-setups/scores') {
      return fulfillJson(route, []);
    }
    if (pathname === '/backtest/jobs' && route.request().method() === 'POST') {
      receivedBacktestRequest = route.request().postDataJSON();
      return fulfillJson(route, queuedJob);
    }
    if (pathname === '/backtest/jobs') return fulfillJson(route, receivedBacktestRequest ? [queuedJob] : []);
    return false;
  });

  await page.goto('/simular');
  await page.getByRole('button', { name: 'Continuar para parâmetros' }).click();
  await page.getByRole('checkbox', { name: /Fixed Martingale/ }).check();
  await page.getByRole('button', { name: 'Próximo: Período e SELIC' }).click();
  await page.getByRole('button', { name: 'Próximo: Executar' }).click();
  await page.getByRole('button', { name: 'Executar Backtest' }).click();

  await expect(page.getByRole('heading', { name: 'Processamento em segundo plano' })).toBeVisible();
  await expect(page.getByText('Backtest na fila de execução.').first()).toBeVisible();
  expect(receivedBacktestRequest).toMatchObject({
    config_path: 'configs/sota_demo.yaml',
    strategies: ['Fixed Martingale'],
    initial_capital: 30_000,
  });
});

test('Resultados: seleciona duas execuções e compara métricas lado a lado', async ({ page }) => {
  await installApiFixtures(page, async (route, pathname) => {
    if (pathname === '/runs') return fulfillJson(route, runs);
    const responseMatch = pathname.match(/^\/runs\/(run_alpha|run_beta)\/response$/);
    if (responseMatch) {
      const isAlpha = responseMatch[1] === 'run_alpha';
      return fulfillJson(route, buildBacktestResponse(isAlpha ? 0.18 : 0.12, isAlpha ? 1.4 : 0.9));
    }
    return false;
  });

  await page.goto('/resultados');
  if ((page.viewportSize()?.width ?? 0) < 768) {
    await page.getByRole('button', { name: 'Comparar', exact: true }).first().dispatchEvent('click');
  } else {
    await page
      .getByRole('table')
      .getByRole('checkbox', { name: 'Comparar alpha.yaml' })
      .nth(0)
      .dispatchEvent('click');
  }
  await expect(page.getByRole('tab', { name: /Comparar 1/ })).toBeVisible();
  if ((page.viewportSize()?.width ?? 0) < 768) {
    await page.getByRole('button', { name: 'Comparar', exact: true }).first().dispatchEvent('click');
  } else {
    await page
      .getByRole('table')
      .getByRole('checkbox', { name: 'Comparar beta.yaml' })
      .nth(0)
      .dispatchEvent('click');
  }
  await expect(page.getByRole('tab', { name: /Comparar 2/ })).toBeVisible();
  await page.getByRole('tab', { name: /Comparar/ }).click();

  await expect(page.getByRole('heading', { name: 'Comparação de resultados' })).toBeVisible();
  await expect(page.getByRole('columnheader', { name: /alpha.yaml/ })).toBeVisible();
  await expect(page.getByRole('columnheader', { name: /beta.yaml/ })).toBeVisible();
  await expect(page.getByRole('cell', { name: 'Retorno' })).toBeVisible();
});

async function installApiFixtures(
  page: Page,
  routeOverride: (route: Route, pathname: string) => Promise<boolean | void>
) {
  await page.route('**/api/**', async (route) => {
    const pathname = new URL(route.request().url()).pathname.replace(/^\/api/, '');
    const handled = await routeOverride(route, pathname);
    if (handled !== false && handled !== undefined) return;
    if (pathname === '/system/status') return fulfillJson(route, buildSystemStatus());
    if (pathname === '/configs') return fulfillJson(route, configs);
    if (pathname === '/runs') return fulfillJson(route, []);
    if (pathname === '/research-workspaces') return fulfillJson(route, []);
    if (pathname === '/backtest/jobs') return fulfillJson(route, []);
    await route.fulfill({ status: 404, json: { detail: `Fixture ausente para ${pathname}` } });
  });
}

async function fulfillJson(route: Route, json: unknown): Promise<true> {
  await route.fulfill({ json });
  return true;
}

function buildSystemStatus() {
  const counts = { queued: 0, running: 0, completed: 0, failed: 0, cancelled: 0 };
  return {
    status: 'ok',
    api_version: '1.0.0',
    checked_at: '2026-08-27T12:00:00Z',
    config_count: 1,
    dataset_count: 0,
    due_dataset_count: 0,
    artifact_counts: {},
    job_counts: counts,
    job_runtime: { execution_mode: 'inline', max_workers: 1, active_futures: 0 },
    pairs_job_counts: counts,
    pairs_job_runtime: { execution_mode: 'inline', max_workers: 1, active_futures: 0 },
    warnings: [],
  };
}

function buildInstrument(instrumentId: string, label: string, regionLabel: string) {
  return {
    instrument_id: instrumentId,
    label,
    ticker: instrumentId,
    category_id: 'etfs',
    category_label: 'ETFs',
    description: `Exposição simples por meio de ${label}.`,
    rationale: 'Comparação geográfica.',
    risk_label: 'Alta',
    region_label: regionLabel,
    source_kind: 'listed_security',
    listed_on_b3: true,
    uses_adjusted_close: true,
    components: [],
    notes: [],
  };
}

function buildInvestmentResult(
  instrumentId: string,
  label: string,
  finalValue: number,
  cagr: number,
  maxDrawdown: number
) {
  return {
    instrument_id: instrumentId,
    label,
    category_id: 'etfs',
    category_label: 'ETFs',
    description: `Resultado de ${label}.`,
    rationale: 'Comparação geográfica.',
    risk_label: 'Alta',
    region_label: 'Global',
    source_kind: 'listed_security',
    invested_total: 15_000,
    final_value: finalValue,
    net_profit: finalValue - 15_000,
    total_return_on_invested: finalValue / 15_000 - 1,
    time_weighted_return: cagr,
    cagr,
    annual_volatility: 0.2,
    max_drawdown: maxDrawdown,
    availability_start: '2021-01-01',
    availability_end: '2026-08-27',
    invested_total_real: 13_000,
    final_value_real: finalValue * 0.82,
    net_profit_real: finalValue * 0.82 - 13_000,
    real_total_return_on_invested: 0.2,
    real_time_weighted_return: cagr - 0.04,
    real_cagr: cagr - 0.04,
    final_value_net: finalValue,
    net_profit_net: finalValue - 15_000,
    cagr_net: cagr,
    final_value_real_net: finalValue * 0.82,
    net_profit_real_net: finalValue * 0.82 - 13_000,
    real_cagr_net: cagr - 0.04,
    component_breakdown: [],
    category_breakdown: [],
  };
}

function buildRun(runId: string, configFile: string, strategyName: string, createdAt: string) {
  return {
    run_id: runId,
    created_at: createdAt,
    config_path: `configs/${configFile}`,
    artifact_dir: `runs/${runId}`,
    strategy_names: [strategyName],
    benchmark_names: ['Buy & Hold'],
    request_payload: {},
    data_info: {},
    config_snapshot_path: `runs/${runId}/config_resolved.json`,
    data_profile_path: `runs/${runId}/data_profile.json`,
    data_fingerprint: `fingerprint-${runId}`,
  };
}

function buildBacktestResponse(totalReturn: number, sharpeRatio: number) {
  const metrics = {
    total_return: totalReturn,
    cagr: totalReturn / 2,
    sharpe_ratio: sharpeRatio,
    sortino_ratio: sharpeRatio + 0.2,
    max_drawdown: -0.12,
    hit_rate: 0.55,
    profit_factor: 1.3,
    total_trades: 1,
    avg_trade_pnl: 100,
    volatility: 0.18,
    total_interest_earned: 0,
  };
  return {
    results: {
      Estratégia: {
        strategy_name: 'Estratégia',
        equity: [],
        trades: [{ timestamp: '2026-01-01', action: 'BUY', price: 100, quantity: 1 }],
        metrics,
        start_price: 100,
        end_price: 110,
      },
    },
    buy_hold_equity: [],
    data_info: {
      start_date: '2024-01-01',
      end_date: '2026-01-01',
      total_days: 730,
      initial_price: 100,
      final_price: 110,
    },
  };
}
