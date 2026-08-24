import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import QuickActions from './QuickActions';

describe('QuickActions', () => {
  it('concentra CSV, PNG e HTML em um único menu de exportação', async () => {
    const user = userEvent.setup();
    const onDownloadPNG = vi.fn();
    render(
      <QuickActions
        strategies={['Estratégia A']}
        onDownloadCSV={vi.fn()}
        onDownloadPNG={onDownloadPNG}
        onDownloadHTML={vi.fn()}
        onSaveProject={vi.fn()}
        onShareResults={vi.fn()}
        onCopySummary={vi.fn()}
        onCopyLink={vi.fn()}
      />
    );
    await user.click(screen.getByText('Exportar'));
    expect(screen.getAllByRole('button', { name: 'Gráfico em PNG' })).toHaveLength(1);
    expect(screen.queryByText('Captura de Tela')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Gráfico em PNG' }));
    expect(onDownloadPNG).toHaveBeenCalledOnce();
  });
});
