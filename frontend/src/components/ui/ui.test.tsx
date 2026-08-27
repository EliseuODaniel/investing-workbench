import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import Badge from './Badge';
import Button from './Button';
import Card from './Card';
import EmptyState from './EmptyState';
import ErrorState from './ErrorState';
import FormField from './FormField';
import LoadingState from './LoadingState';
import Tabs, { TabPanel } from './Tabs';
import WorkspaceHeader from './WorkspaceHeader';

describe('Tabs', () => {
  const tabs = [
    { id: 'a' as const, label: 'Aba A' },
    { id: 'b' as const, label: 'Aba B', badge: 3 },
    { id: 'c' as const, label: 'Aba C' },
  ];

  it('marks only the active tab as selected', () => {
    render(<Tabs tabs={tabs} activeTab="a" onChange={() => undefined} ariaLabel="Secoes" />);
    const rendered = screen.getAllByRole('tab');
    expect(rendered).toHaveLength(3);
    expect(rendered[0]).toHaveAttribute('aria-selected', 'true');
    expect(rendered[1]).toHaveAttribute('aria-selected', 'false');
  });

  it('calls onChange when a tab is clicked', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Tabs tabs={tabs} activeTab="a" onChange={onChange} />);
    await user.click(screen.getByRole('tab', { name: /Aba B/ }));
    expect(onChange).toHaveBeenCalledWith('b');
  });

  it('supports arrow-key navigation', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Tabs tabs={tabs} activeTab="a" onChange={onChange} />);
    screen.getByRole('tab', { name: 'Aba A' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(onChange).toHaveBeenCalledWith('b');
    await user.keyboard('{ArrowLeft}');
    expect(onChange).toHaveBeenCalledWith('a');
  });

  it('keeps ids and keyboard focus scoped to each tab list', async () => {
    const user = userEvent.setup();
    render(
      <>
        <Tabs tabs={tabs} activeTab="a" onChange={() => undefined} ariaLabel="Principal" />
        <Tabs tabs={tabs} activeTab="a" onChange={() => undefined} ariaLabel="Interna" />
      </>
    );

    const allTabs = screen.getAllByRole('tab');
    expect(new Set(allTabs.map((tab) => tab.id)).size).toBe(6);
    allTabs[3].focus();
    await user.keyboard('{ArrowRight}');
    expect(allTabs[4]).toHaveFocus();
  });

  it('renders badges in both variants', () => {
    const { rerender } = render(<Tabs tabs={tabs} activeTab="a" onChange={() => undefined} />);
    expect(screen.getByText('3')).toBeTruthy();
    rerender(<Tabs tabs={tabs} activeTab="a" onChange={() => undefined} variant="underline" />);
    expect(screen.getByText('3')).toBeTruthy();
  });

  it('links tabs to panels and only mounts the active panel content', () => {
    render(
      <>
        <Tabs id="example" tabs={tabs} activeTab="a" onChange={() => undefined} />
        <TabPanel tabsId="example" tabId="a" activeTab="a">Conteúdo A</TabPanel>
        <TabPanel tabsId="example" tabId="b" activeTab="a">Conteúdo B</TabPanel>
      </>
    );
    expect(screen.getByRole('tab', { name: 'Aba A' })).toHaveAttribute(
      'aria-controls',
      'example-panel-a'
    );
    expect(screen.getByRole('tabpanel')).toHaveTextContent('Conteúdo A');
    expect(screen.queryByText('Conteúdo B')).not.toBeInTheDocument();
  });
});

describe('Button', () => {
  it('defaults to type="button" to avoid accidental form submits', () => {
    render(<Button>Enviar</Button>);
    expect(screen.getByRole('button', { name: 'Enviar' })).toHaveAttribute('type', 'button');
  });

  it('respects the disabled state', () => {
    render(<Button disabled>Enviar</Button>);
    expect(screen.getByRole('button', { name: 'Enviar' })).toBeDisabled();
  });
});

describe('FormField', () => {
  it('associates the label with the control', () => {
    render(
      <FormField label="Capital inicial">
        {(id) => <input id={id} type="number" />}
      </FormField>
    );
    expect(screen.getByLabelText('Capital inicial')).toBeTruthy();
  });

  it('shows the error with role="alert" and hides the hint', () => {
    render(
      <FormField label="Capital" hint="Use apenas numeros" error="Informe um valor valido">
        {(id) => <input id={id} />}
      </FormField>
    );
    const control = screen.getByRole('textbox', { name: /Capital/ });
    const alert = screen.getByRole('alert');
    expect(alert).toHaveTextContent('Informe um valor valido');
    expect(control).toHaveAttribute('aria-describedby', alert.id);
    expect(control).toHaveAttribute('aria-invalid', 'true');
    expect(screen.queryByText('Use apenas numeros')).not.toBeTruthy();
  });

  it('marks required fields', () => {
    render(
      <FormField label="Capital" required>
        {(id) => <input id={id} />}
      </FormField>
    );
    const control = screen.getByRole('textbox', { name: /Capital/ });
    expect(screen.getByText('*')).toBeInTheDocument();
    expect(control).toBeRequired();
    expect(control).toHaveAttribute('aria-required', 'true');
  });
});

describe('EmptyState', () => {
  it('renders title, description and action', () => {
    render(
      <EmptyState
        title="Nenhum resultado"
        description="Rode um backtest para ver algo aqui."
        action={<Button>Simular</Button>}
      />
    );
    expect(screen.getByText('Nenhum resultado')).toBeTruthy();
    expect(screen.getByText('Rode um backtest para ver algo aqui.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Simular' })).toBeTruthy();
  });
});

describe('ErrorState', () => {
  it('renders a pt-BR default title with role="alert"', () => {
    render(<ErrorState message="Falha ao carregar." />);
    expect(screen.getByRole('alert')).toHaveTextContent('Algo deu errado');
    expect(screen.getByRole('alert')).toHaveTextContent('Falha ao carregar.');
  });

  it('calls onRetry from the retry button', async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();
    render(<ErrorState message="Falha" onRetry={onRetry} />);
    await user.click(screen.getByRole('button', { name: 'Tentar novamente' }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it('omits the retry button when no handler is given', () => {
    render(<ErrorState message="Falha" />);
    expect(screen.queryByRole('button')).not.toBeTruthy();
  });
});

describe('LoadingState', () => {
  it('exposes role="status" for screen readers', () => {
    render(<LoadingState message="Carregando" />);
    expect(screen.getByRole('status')).toHaveTextContent('Carregando');
  });

  it('renders a progressbar when progress is provided', () => {
    render(<LoadingState message="Rodando" progress={42} />);
    const bar = screen.getByRole('progressbar');
    expect(bar).toHaveAttribute('aria-valuenow', '42');
  });

  it('clamps out-of-range progress values', () => {
    render(<LoadingState progress={140} />);
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '100');
  });
});

describe('Card, Badge and WorkspaceHeader', () => {
  it('Card renders children inside a bordered container', () => {
    render(<Card data-testid="card">conteudo</Card>);
    expect(screen.getByTestId('card')).toHaveTextContent('conteudo');
  });

  it('Badge applies the tone classes', () => {
    render(<Badge tone="warning">3 alertas</Badge>);
    expect(screen.getByText('3 alertas').className).toContain('bg-amber-100');
  });

  it('WorkspaceHeader renders eyebrow, title, description and actions', () => {
    render(
      <WorkspaceHeader
        eyebrow="Avancado"
        title="Monte Carlo"
        description="Reamostragem de trades."
        actions={<Button size="sm">Atualizar</Button>}
      />
    );
    expect(screen.getByText('Avancado')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Monte Carlo' })).toBeTruthy();
    expect(screen.getByText('Reamostragem de trades.')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Atualizar' })).toBeTruthy();
  });
});
