import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter } from 'react-router-dom';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import AssistantDock from './AssistantDock';
import { AssistantProvider } from './AssistantProvider';

describe('AssistantDock', () => {
  beforeEach(() => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => ({
        ok: false,
        status: 503,
        json: async () => ({ detail: 'Bridge offline' }),
      }))
    );
  });

  it('opens in docked mode, expands, and steps down with Escape', async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={['/']}>
        <AssistantProvider>
          <AssistantDock />
        </AssistantProvider>
      </MemoryRouter>
    );

    const launcher = screen.getByRole('button', { name: /Abrir Assistente IA/i });
    await user.click(launcher);

    expect(screen.getByRole('dialog', { name: /Assistente IA/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/Assistente de Pesquisa IA/i)).toHaveClass('docked');
    expect(screen.getByText(/Ponte de IA indisponível/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Modelo de IA/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Esforço de raciocínio/i)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /Expandir assistente/i }));
    expect(screen.getByRole('button', { name: /Restaurar painel lateral/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/Assistente de Pesquisa IA/i)).toHaveClass('expanded');

    // First Escape steps from expanded -> docked
    await user.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: /Expandir assistente/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/Assistente de Pesquisa IA/i)).toHaveClass('docked');

    // Second Escape closes the dock
    await user.keyboard('{Escape}');
    expect(screen.getByRole('button', { name: /Abrir Assistente IA/i })).toBeInTheDocument();
  });

  it('toggles open with Ctrl+J keyboard shortcut', async () => {
    const user = userEvent.setup();
    render(
      <MemoryRouter initialEntries={['/comparar']}>
        <AssistantProvider>
          <AssistantDock />
        </AssistantProvider>
      </MemoryRouter>
    );

    await user.keyboard('{Control>}j{/Control}');
    expect(screen.getByRole('dialog', { name: /Assistente IA/i })).toBeInTheDocument();
  });
});
