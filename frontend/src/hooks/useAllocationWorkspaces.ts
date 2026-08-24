import { useCallback, useEffect, useState } from 'react';
import { apiClient } from '../lib/api';
import { AllocationWorkspacePayload } from '../types/api';

export function useAllocationWorkspaces(onError: (message: string | null) => void) {
  const [workspaces, setWorkspaces] = useState<AllocationWorkspacePayload[]>([]);
  const [isLoading, setIsLoading] = useState(false);

  const refresh = useCallback(async () => {
    setIsLoading(true);
    try {
      const response = await apiClient.listAllocationWorkspaces();
      setWorkspaces(response);
    } catch {
      onError('Não foi possível carregar os planejamentos de carteira.');
    } finally {
      setIsLoading(false);
    }
  }, [onError]);

  const deleteWorkspace = useCallback(
    async (workspaceId: string) => {
      try {
        await apiClient.deleteAllocationWorkspace(workspaceId);
        await refresh();
      } catch {
        onError('Não foi possível excluir o planejamento de carteira.');
      }
    },
    [onError, refresh]
  );

  useEffect(() => {
    void refresh();
  }, [refresh]);

  return {
    workspaces,
    isLoading,
    refresh,
    deleteWorkspace,
    setWorkspaces,
  };
}
