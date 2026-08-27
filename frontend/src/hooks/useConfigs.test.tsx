import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { apiClient } from '../lib/api';
import { useConfigs } from './useConfigs';

function createQueryWrapper() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false, gcTime: 0 } },
  });
  return {
    queryClient,
    wrapper: ({ children }: { children: ReactNode }) => (
      <QueryClientProvider client={queryClient}>{children}</QueryClientProvider>
    ),
  };
}

const configs = [
  {
    name: 'first',
    path: 'configs/first.yaml',
    display_name: 'Primeiro estudo',
    strategies: ['Alpha'],
  },
  {
    name: 'second',
    path: 'configs/second.yaml',
    display_name: 'Segundo estudo',
    strategies: ['Beta'],
  },
];

describe('useConfigs', () => {
  beforeEach(() => vi.clearAllMocks());

  it('inicializa o formulário uma vez e preserva a escolha local após atualizar o cache', async () => {
    vi.mocked(apiClient.getConfigs)
      .mockResolvedValueOnce(configs)
      .mockResolvedValueOnce(configs.map((config) => ({ ...config })))
      .mockResolvedValueOnce([configs[0]]);
    const { queryClient, wrapper } = createQueryWrapper();
    const { result } = renderHook(() => useConfigs(), { wrapper });

    await waitFor(() => expect(result.current.selectedConfig?.name).toBe('first'));
    expect(result.current.backtestRequest).toMatchObject({
      config_path: 'configs/first.yaml',
      start_date: '2020-01-01',
      initial_capital: 30_000,
    });

    act(() => result.current.handleConfigChange(configs[1]));
    await act(async () => {
      await queryClient.invalidateQueries({ queryKey: ['configs'] });
    });

    await waitFor(() => expect(apiClient.getConfigs).toHaveBeenCalledTimes(2));
    expect(result.current.selectedConfig?.name).toBe('second');
    expect(result.current.backtestRequest.config_path).toBe('configs/second.yaml');

    await act(async () => {
      await queryClient.invalidateQueries({ queryKey: ['configs'] });
    });

    await waitFor(() => expect(result.current.selectedConfig?.name).toBe('first'));
    expect(result.current.backtestRequest.config_path).toBe('configs/first.yaml');
    expect(result.current.backtestRequest.strategies).toEqual([]);
  });
});
