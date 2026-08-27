import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { HelpTrigger } from './Help';

describe('HelpTrigger', () => {
  it('keeps detailed guidance hidden until the user asks for it', async () => {
    const user = userEvent.setup();

    render(<HelpTrigger topic="comparison" />);

    expect(screen.queryByRole('dialog')).toBeNull();

    await user.click(screen.getByRole('button', { name: 'Ajuda: Como funciona a comparação' }));

    expect(screen.getByRole('dialog')).toBeTruthy();
    expect(screen.getByRole('heading', { name: 'Como funciona a comparação' })).toBeTruthy();

    await user.click(screen.getByRole('button', { name: 'Fechar ajuda' }));
    expect(screen.queryByRole('dialog')).toBeNull();
  });
});
