import { describe, expect, it, vi } from 'vitest';
import { loadRunAndNavigate } from './appNavigation';

describe('loadRunAndNavigate', () => {
  it('abre Simular depois de carregar uma execução', async () => {
    const calls: string[] = [];
    await loadRunAndNavigate(
      'run_1',
      async (runId) => { calls.push(`carregar:${runId}`); },
      (section) => { calls.push(`navegar:${section}`); }
    );
    expect(calls).toEqual(['carregar:run_1', 'navegar:simulate']);
  });

  it('não navega quando o carregamento falha', async () => {
    const navigate = vi.fn();
    await expect(loadRunAndNavigate('run_1', async () => { throw new Error('falha'); }, navigate)).rejects.toThrow('falha');
    expect(navigate).not.toHaveBeenCalled();
  });
});
