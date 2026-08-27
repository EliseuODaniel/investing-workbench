import axios from 'axios';
import { useQuery } from '@tanstack/react-query';
import { apiClient } from '../lib/api';

const buildStatusErrorMessage = (loadError: unknown): string => {
  if (axios.isAxiosError(loadError)) {
    if (loadError.response) {
      const detail =
        typeof loadError.response.data === 'string'
          ? loadError.response.data
          : loadError.response.data?.detail;
      return detail ? String(detail) : `Erro ${loadError.response.status} em /system/status`;
    }
    return loadError.message || 'Erro de rede ao consultar /system/status';
  }
  return loadError instanceof Error
    ? `Status indisponível: ${loadError.message}`
    : 'Status indisponível.';
};

export function useSystemStatus() {
  const query = useQuery({
    queryKey: ['system-status'],
    queryFn: ({ signal }) => apiClient.getSystemStatus(signal),
    refetchInterval: 15_000,
    staleTime: 10_000,
  });

  const status = query.data ?? null;
  const isStale = status !== null && query.isError;
  const error = status === null && query.error ? buildStatusErrorMessage(query.error) : null;

  return {
    status,
    isLoading: query.isPending,
    isStale,
    error,
    refresh: query.refetch,
  };
}
