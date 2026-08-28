import createClient from 'openapi-fetch';

import type { ApiPaths } from '../types/server';

const normalizeApiBase = (value: string | undefined): string => {
  if (!value) {
    return '';
  }
  const trimmed = value.trim();
  return trimmed.endsWith('/') && trimmed !== '/' ? trimmed.slice(0, -1) : trimmed;
};

export const CONTRACT_API_BASE_URL =
  normalizeApiBase(
    (import.meta as ImportMeta & { env: Record<string, string | undefined> }).env.VITE_API_BASE
  ) || '/api';

export const contractApi = createClient<ApiPaths>({
  baseUrl: CONTRACT_API_BASE_URL,
  headers: { Accept: 'application/json' },
});

export const requireContractData = <T>(result: {
  data?: T;
  error?: unknown;
  response: Response;
}): T => {
  if (result.data !== undefined) {
    return result.data;
  }
  const detail =
    typeof result.error === 'object' && result.error !== null && 'detail' in result.error
      ? String(result.error.detail)
      : `API request failed with status ${result.response.status}`;
  const error = new Error(detail) as Error & {
    response: { status: number; data: unknown };
  };
  error.response = { status: result.response.status, data: result.error };
  throw error;
};
