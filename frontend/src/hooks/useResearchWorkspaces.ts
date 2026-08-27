import { useQuery } from '@tanstack/react-query';
import { useEffect } from 'react';
import { apiClient } from '../lib/api';

export function useResearchWorkspaces(onError: (message: string | null) => void) {
  const workspacesQuery = useQuery({
    queryKey: ['research-workspaces'],
    queryFn: ({ signal }) => apiClient.listResearchWorkspaces(signal),
    staleTime: 30_000,
  });

  useEffect(() => {
    if (workspacesQuery.isSuccess) {
      onError(null);
    } else if (workspacesQuery.isError) {
      onError('Não foi possível carregar os estudos de pesquisa.');
    }
  }, [onError, workspacesQuery.isError, workspacesQuery.isSuccess]);

  return {
    workspaces: workspacesQuery.data ?? [],
    isLoading: workspacesQuery.isFetching,
    refresh: workspacesQuery.refetch,
  };
}
