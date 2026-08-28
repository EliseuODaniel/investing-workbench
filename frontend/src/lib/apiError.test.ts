import { describe, expect, it } from 'vitest';
import { getApiErrorDetail } from './apiError';

describe('getApiErrorDetail', () => {
  it('prefers the actionable API response detail', () => {
    expect(
      getApiErrorDetail({
        message: 'Request failed with status code 400',
        response: { data: { detail: 'O período não possui histórico suficiente.' } },
      })
    ).toBe('O período não possui histórico suficiente.');
  });

  it('summarizes validation details and falls back to transport messages', () => {
    expect(
      getApiErrorDetail({
        response: { data: { detail: [{ msg: 'Capital inicial inválido' }, { msg: 'Data inválida' }] } },
      })
    ).toBe('Capital inicial inválido; Data inválida');
    expect(getApiErrorDetail({ message: 'Network Error' })).toBe('Network Error');
  });

  it('turns capacity saturation into a beginner-friendly retry message', () => {
    expect(
      getApiErrorDetail({
        response: {
          status: 429,
          data: { detail: 'Local compute capacity is busy; retry' },
        },
      })
    ).toBe(
      'O computador está ocupado com outras análises. Aguarde alguns segundos e tente novamente.'
    );
  });
});
