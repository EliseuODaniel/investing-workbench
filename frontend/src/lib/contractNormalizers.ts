import type {
  BacktestJobPayload,
  PairsBacktestJobPayload,
} from '../types/api';
import type {
  ServerBacktestJob,
  ServerPairsBacktestJob,
} from '../types/server';

const JOB_STATUSES = new Set(['queued', 'running', 'completed', 'failed', 'cancelled']);

const requireJobStatus = (
  value: string
): 'queued' | 'running' | 'completed' | 'failed' | 'cancelled' => {
  if (!JOB_STATUSES.has(value)) {
    throw new Error(`Unknown async job status: ${value}`);
  }
  return value as 'queued' | 'running' | 'completed' | 'failed' | 'cancelled';
};

const normalizeEvents = (
  events: ServerBacktestJob['events'] | ServerPairsBacktestJob['events']
) => (events ?? []).map((event) => ({ ...event, level: event.level ?? 'info' }));

export const normalizeBacktestJob = (job: ServerBacktestJob): BacktestJobPayload => {
  if (job.job_type !== 'backtest') {
    throw new Error(`Unexpected backtest job type: ${job.job_type}`);
  }
  return {
    ...job,
    job_type: 'backtest',
    status: requireJobStatus(job.status),
    attempt_count: job.attempt_count ?? 1,
    cancel_requested: job.cancel_requested ?? false,
    request_payload: job.request_payload ?? {},
    strategy_names: job.strategy_names ?? [],
    result_available: job.result_available ?? false,
    events: normalizeEvents(job.events),
  };
};

export const normalizePairsBacktestJob = (
  job: ServerPairsBacktestJob
): PairsBacktestJobPayload => {
  if (job.job_type !== 'pairs_backtest') {
    throw new Error(`Unexpected pairs job type: ${job.job_type}`);
  }
  return {
    ...job,
    job_type: 'pairs_backtest',
    status: requireJobStatus(job.status),
    attempt_count: job.attempt_count ?? 1,
    batch_mode: job.batch_mode ?? false,
    cancel_requested: job.cancel_requested ?? false,
    request_payload: job.request_payload ?? {},
    requested_tickers: job.requested_tickers ?? [],
    result_available: job.result_available ?? false,
    events: normalizeEvents(job.events),
  };
};
