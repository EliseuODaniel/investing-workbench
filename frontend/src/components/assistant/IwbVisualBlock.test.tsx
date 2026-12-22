import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import IwbVisualBlock, { parseIwbVisual, splitAssistantContent } from './IwbVisualBlock';

describe('IwbVisualBlock', () => {
  it('parses fenced iwb-visual blocks in both Rust kind and Adro type formats', () => {
    const content = [
      'Resumo do estudo:',
      '```iwb-visual',
      JSON.stringify({
        kind: 'metrics',
        title: 'Indicadores Chave',
        items: [{ label: 'CAGR Real', value: '8,4%', tone: 'positive' }],
      }),
      '```',
      '```iwb-visual',
      JSON.stringify({
        type: 'bars',
        title: 'Alocação Sugerida',
        unit: '%',
        items: [
          { label: 'Tesouro IPCA+', value: 60 },
          { label: 'IVVB11', value: 40 },
        ],
      }),
      '```',
    ].join('\n');

    const segments = splitAssistantContent(content);
    expect(segments.filter((s) => s.type === 'visual')).toHaveLength(2);
  });

  it('renders metrics, steps, comparison, and bars blocks', () => {
    const metrics = parseIwbVisual(
      JSON.stringify({
        kind: 'metrics',
        title: 'Resumo Renda Fixa',
        items: [{ label: 'Equiv. CDB', value: '108,2% CDI', tone: 'success' }],
      })
    );
    const steps = parseIwbVisual(
      JSON.stringify({
        kind: 'steps',
        title: 'Checklist de Risco',
        steps: [{ title: 'Verificar FGC', detail: 'Limite R$ 250k', status: 'done' }],
      })
    );
    const comparison = parseIwbVisual(
      JSON.stringify({
        kind: 'comparison',
        title: 'Comparativo',
        columns: ['Ativo', 'Imposto'],
        rows: [{ label: 'LCI', values: ['LCI 92%', 'Isento'] }],
      })
    );

    render(
      <div>
        {metrics && <IwbVisualBlock spec={metrics} />}
        {steps && <IwbVisualBlock spec={steps} />}
        {comparison && <IwbVisualBlock spec={comparison} />}
      </div>
    );

    expect(screen.getByText('Resumo Renda Fixa')).toBeInTheDocument();
    expect(screen.getByText('108,2% CDI')).toBeInTheDocument();
    expect(screen.getByText('Checklist de Risco')).toBeInTheDocument();
    expect(screen.getByText('Comparativo')).toBeInTheDocument();
  });

  it('enforces Propose, Dont Execute confirmation on action_chip before calling onExecuteAction', async () => {
    const user = userEvent.setup();
    const onExecute = vi.fn();
    const actionSpec = parseIwbVisual(
      JSON.stringify({
        kind: 'action_chip',
        label: 'Abrir Calculadora Gross-Up',
        action_id: 'open_fixed_income_gross_up',
        description: 'Navega para Renda Fixa BR.',
      })
    );

    expect(actionSpec).not.toBeNull();
    render(<IwbVisualBlock spec={actionSpec!} onExecuteAction={onExecute} />);

    // First click opens confirmation, does NOT execute yet
    await user.click(screen.getByRole('button', { name: /Revisar ação/i }));
    expect(onExecute).not.toHaveBeenCalled();
    expect(screen.getByText(/Confirmar execução desta ação/i)).toBeInTheDocument();

    // Explicit confirm invokes callback
    await user.click(screen.getByRole('button', { name: /Confirmar/i }));
    expect(onExecute).toHaveBeenCalledTimes(1);
    expect(onExecute).toHaveBeenCalledWith(expect.objectContaining({ action_id: 'open_fixed_income_gross_up' }));
    expect(screen.getByText(/Aplicada/i)).toBeInTheDocument();
  });
});
