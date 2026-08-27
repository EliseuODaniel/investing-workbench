import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { apiClient } from '../lib/api';
import { useResearchWorkspaces } from './useResearchWorkspaces';

function createWrapper() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  return ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
  );
}

describe('useResearchWorkspaces', () => {
  beforeEach(() => vi.clearAllMocks());

  it('revalida explicitamente e troca os dados remotos sem um refresh token local', async () => {
    vi.mocked(apiClient.listResearchWorkspaces)
      .mockResolvedValueOnce([{ workspace_id: 'workspace_1', name: 'Primeiro' }] as never)
      .mockResolvedValueOnce([{ workspace_id: 'workspace_2', name: 'Segundo' }] as never);
    const onError = vi.fn();
    const { result } = renderHook(() => useResearchWorkspaces(onError), {
      wrapper: createWrapper(),
    });

    await waitFor(() => expect(result.current.workspaces[0]?.workspace_id).toBe('workspace_1'));
    await act(async () => {
      await result.current.refresh();
    });

    await waitFor(() => expect(result.current.workspaces[0]?.workspace_id).toBe('workspace_2'));
    expect(apiClient.listResearchWorkspaces).toHaveBeenCalledTimes(2);
    expect(onError).toHaveBeenCalledWith(null);
  });
});
