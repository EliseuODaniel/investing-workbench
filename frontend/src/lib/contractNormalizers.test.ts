import { describe, expect, it } from 'vitest';

import type { ServerBacktestJob, ServerPairsBacktestJob } from '../types/server';
import { normalizeBacktestJob, normalizePairsBacktestJob } from './contractNormalizers';

const progress = {
  phase: 'queued',
  message: 'queued',
  percent: 0,
  updated_at: '2026-08-28T12:00:00Z',
};

it('normalizes Pydantic defaults omitted by OpenAPI clients', () => {
  const normalized = normalizeBacktestJob({
    job_id: 'job_1',
    job_type: 'backtest',
    status: 'queued',
    created_at: '2026-08-28T12:00:00Z',
    updated_at: '2026-08-28T12:00:00Z',
    progress,
  } satisfies ServerBacktestJob);

  expect(normalized).toMatchObject({
    attempt_count: 1,
    cancel_requested: false,
    request_payload: {},
    strategy_names: [],
    events: [],
    result_available: false,
  });
});

it('normalizes pairs defaults and event levels', () => {
  const normalized = normalizePairsBacktestJob({
    job_id: 'pairs_job_1',
    job_type: 'pairs_backtest',
    status: 'running',
    created_at: '2026-08-28T12:00:00Z',
    updated_at: '2026-08-28T12:00:00Z',
    progress,
    events: [
      {
        timestamp: '2026-08-28T12:00:00Z',
        phase: 'running',
        message: 'running',
      },
    ],
  } satisfies ServerPairsBacktestJob);

  expect(normalized.batch_mode).toBe(false);
  expect(normalized.events[0].level).toBe('info');
});

describe('invalid job contracts', () => {
  it('rejects unknown statuses instead of leaking them into UI state', () => {
    expect(() =>
      normalizeBacktestJob({
        job_id: 'job_1',
        job_type: 'backtest',
        status: 'mystery',
        created_at: '2026-08-28T12:00:00Z',
        updated_at: '2026-08-28T12:00:00Z',
        progress,
      })
    ).toThrow('Unknown async job status');
  });
});
