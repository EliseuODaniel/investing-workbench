import { useEffect } from 'react';
import { useQuery } from '@tanstack/react-query';
import { apiClient } from '../lib/api';
import {
  BacktestResponse,
  RunConfigSnapshot,
  RunDataProfile,
  RunSummary,
} from '../types/api';

export function useRunHistory(onError?: (message: string | null) => void) {
  const runsQuery = useQuery({
    queryKey: ['runs'],
    queryFn: ({ signal }) => apiClient.listRuns(signal),
    staleTime: 30_000,
  });

  useEffect(() => {
    if (runsQuery.isError) {
      console.error('Failed to load run history:', runsQuery.error);
      onError?.('Não foi possível carregar as execuções persistidas.');
    } else if (runsQuery.isSuccess) {
      onError?.(null);
    }
  }, [onError, runsQuery.error, runsQuery.isError, runsQuery.isSuccess]);

  const loadRunResponse = async (runId: string): Promise<BacktestResponse | null> => {
    try {
      return await apiClient.getRunResponse(runId);
    } catch (error) {
      console.error('Failed to load persisted run:', error);
      onError?.('Não foi possível carregar a execução persistida.');
      return null;
    }
  };

  const loadRunArtifacts = async (
    runId: string
  ): Promise<{ configSnapshot: RunConfigSnapshot; dataProfile: RunDataProfile } | null> => {
    try {
      const [configSnapshot, dataProfile] = await Promise.all([
        apiClient.getRunConfig(runId),
        apiClient.getRunDataProfile(runId),
      ]);
      return { configSnapshot, dataProfile };
    } catch (error) {
      console.error('Failed to load persisted run artifacts:', error);
      onError?.('Não foi possível carregar os artefatos da execução.');
      return null;
    }
  };

  return {
    runs: runsQuery.data ?? ([] as RunSummary[]),
    isLoadingRuns: runsQuery.isFetching,
    refreshRuns: runsQuery.refetch,
    loadRunResponse,
    loadRunArtifacts,
  };
}
