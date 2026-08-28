import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import RunArtifactsPanel from './RunArtifactsPanel';

describe('RunArtifactsPanel', () => {
  it('shows concise integrity and market-calendar evidence', () => {
    render(
      <RunArtifactsPanel
        runId="run_20260828"
        isLoading={false}
        configSnapshot={null}
        dataProfile={{
          asset: 'PETR4.SA',
          cache_path: 'data/PETR4.parquet',
          row_count: 250,
          columns: ['Open', 'High', 'Low', 'Close', 'Volume'],
          start_timestamp: '2025-08-28T00:00:00Z',
          end_timestamp: '2026-08-28T00:00:00Z',
          data_fingerprint: 'sha256:example',
          assurance: {
            status: 'passed',
            requirement: 'authoritative_point_in_time',
            observed_level: 'authoritative_point_in_time',
            requirement_met: true,
            manifest_path: 'data/PETR4.parquet.manifest.json',
            checks: [],
            limitations: [],
          },
          research_readiness: {
            schema_version: 'iwb.research-readiness.v1',
            level: 'controlled_backtest',
            promotion_allowed: false,
            execution_grade: false,
            checks: [],
            blocking_checks: ['observed_fill_calibration', 'live_or_paper_reconciliation'],
            next_required_actions: [],
          },
          calendar: {
            name: 'BVMF',
            expected_session_count: 251,
            observed_session_count: 250,
            coverage_ratio: 0.996,
            missing_session_count: 1,
            missing_sessions: ['2026-01-02'],
            unexpected_session_count: 0,
            unexpected_sessions: [],
          },
          artifact_integrity: {
            status: 'verified',
            verified: true,
            files: {},
          },
        }}
      />
    );

    expect(screen.getByText('Íntegra')).toBeInTheDocument();
    expect(screen.getByText('BVMF · 99,6%')).toBeInTheDocument();
    expect(screen.getByText('PIT com recibo')).toBeInTheDocument();
    expect(screen.getByText('Controlada')).toBeInTheDocument();
    expect(screen.getByText('Detalhes técnicos')).toBeInTheDocument();
    expect(screen.queryByText('sha256:example')).not.toBeInTheDocument();
  });

  it('warns when persisted evidence no longer verifies', () => {
    render(
      <RunArtifactsPanel
        isLoading={false}
        configSnapshot={null}
        dataProfile={{
          asset: 'BTC-USD',
          cache_path: 'data/BTC.parquet',
          row_count: 2,
          columns: ['Close'],
          start_timestamp: '2026-08-27T00:00:00Z',
          end_timestamp: '2026-08-28T00:00:00Z',
          data_fingerprint: 'sha256:changed',
          artifact_integrity: {
            status: 'failed',
            verified: false,
            files: {},
          },
        }}
      />
    );

    expect(screen.getByText('Alterada')).toBeInTheDocument();
  });
});
