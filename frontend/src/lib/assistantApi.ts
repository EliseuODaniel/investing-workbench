import { CONTRACT_API_BASE_URL } from './contractApi';

export type AssistantEffort = 'low' | 'medium' | 'high' | 'xhigh';
export type AssistantDockMode = 'closed' | 'docked' | 'expanded';

export interface AssistantModelOption {
  id: string;
  label: string;
  provider: 'adro-bridge' | 'codex' | 'cloud-api';
  providerLabel: string;
  efforts: AssistantEffort[];
  default_effort: AssistantEffort;
}

export interface ActiveStudyWarning {
  code: string;
  message: string;
  severity?: string;
}

export interface ActiveStudyContext {
  study_kind: 'home' | 'comparison' | 'fixed_income' | 'backtest' | 'portfolio' | 'catalog' | 'lab' | 'general';
  study_id?: string | null;
  title?: string | null;
  surface_path: string;
  asset_ids: string[];
  date_range?: { start: string; end: string } | null;
  metrics: Record<string, string | number | boolean | null>;
  warnings: ActiveStudyWarning[];
}

export interface AssistantStatusPayload {
  available: boolean;
  bridge_status: 'online' | 'degraded' | 'offline';
  provider_label?: string;
  message?: string;
  available_models?: AssistantModelOption[];
}

export interface AssistantMessagePayload {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  model_label?: string;
  created_at?: string;
  warnings?: string[];
}

export interface AssistantTurnStartPayload {
  turn_id: string;
  thread_id: string;
  status: 'queued' | 'running' | 'completed' | 'failed' | 'cancelled';
  reply?: string;
  model_label?: string;
  warnings?: string[];
}

export interface AssistantTurnStatusPayload {
  turn_id: string;
  thread_id: string;
  status: 'queued' | 'running' | 'completed' | 'failed' | 'cancelled';
  reply?: string;
  error?: string;
  model_label?: string;
  warnings?: string[];
}

export const FALLBACK_ASSISTANT_MODELS: AssistantModelOption[] = [
  {
    id: 'gemini-4-neon',
    label: 'Gemini 4 Neon',
    provider: 'adro-bridge',
    providerLabel: 'Ponte Adro',
    efforts: ['low', 'medium', 'high', 'xhigh'],
    default_effort: 'high',
  },
  {
    id: 'gemini-4-carbon',
    label: 'Gemini 4 Carbon',
    provider: 'adro-bridge',
    providerLabel: 'Ponte Adro',
    efforts: ['low', 'medium', 'high'],
    default_effort: 'medium',
  },
  {
    id: 'gemini-4-hydrogen',
    label: 'Gemini 4 Hydrogen',
    provider: 'adro-bridge',
    providerLabel: 'Ponte Adro',
    efforts: ['low', 'medium', 'high', 'xhigh'],
    default_effort: 'high',
  },
  {
    id: 'claude-sonnet-5-5',
    label: 'Claude Sonnet 5.5',
    provider: 'adro-bridge',
    providerLabel: 'Ponte Adro',
    efforts: ['low', 'medium', 'high'],
    default_effort: 'medium',
  },
  {
    id: 'codex-chatgpt',
    label: 'Codex ChatGPT',
    provider: 'codex',
    providerLabel: 'Codex',
    efforts: ['low', 'medium', 'high'],
    default_effort: 'medium',
  },
  {
    id: 'cloud-gemini',
    label: 'Gemini Cloud API',
    provider: 'cloud-api',
    providerLabel: 'Cloud API',
    efforts: ['low', 'medium', 'high'],
    default_effort: 'medium',
  },
];

function assistantEndpoint(path: string): string {
  const base = CONTRACT_API_BASE_URL.replace(/\/+$/, '');
  if (base.endsWith('/v1')) {
    return `${base}/assistant${path}`;
  }
  return `${base}/v1/assistant${path}`;
}

export async function getAssistantStatus(signal?: AbortSignal): Promise<AssistantStatusPayload> {
  try {
    const response = await fetch(assistantEndpoint('/status'), {
      headers: { Accept: 'application/json' },
      signal,
    });
    if (!response.ok) {
      return {
        available: false,
        bridge_status: 'offline',
        message: 'Ponte de IA (Ponte Adro / Cloud) indisponível neste servidor.',
        available_models: FALLBACK_ASSISTANT_MODELS,
      };
    }
    const data = (await response.json()) as Partial<AssistantStatusPayload>;
    return {
      available: Boolean(data.available ?? data.bridge_status === 'online'),
      bridge_status: data.bridge_status ?? (data.available ? 'online' : 'degraded'),
      provider_label: data.provider_label ?? 'Ponte Adro',
      message: data.message,
      available_models:
        data.available_models && data.available_models.length > 0
          ? data.available_models
          : FALLBACK_ASSISTANT_MODELS,
    };
  } catch {
    return {
      available: false,
      bridge_status: 'offline',
      message: 'Assistente offline: inicie o servidor Rust com a Ponte Adro ou chave Cloud API.',
      available_models: FALLBACK_ASSISTANT_MODELS,
    };
  }
}

export async function startAssistantTurn(params: {
  thread_id?: string | null;
  prompt: string;
  model: string;
  effort: AssistantEffort;
  study_context?: ActiveStudyContext | null;
  signal?: AbortSignal;
}): Promise<AssistantTurnStartPayload> {
  const response = await fetch(assistantEndpoint('/turns'), {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json',
    },
    body: JSON.stringify({
      thread_id: params.thread_id ?? undefined,
      prompt: params.prompt,
      model: params.model,
      effort: params.effort,
      study_context: params.study_context ?? undefined,
    }),
    signal: params.signal,
  });

  if (!response.ok) {
    let detail = `Assistente indisponível (HTTP ${response.status})`;
    try {
      const errBody = (await response.json()) as { detail?: string; message?: string };
      if (errBody.detail || errBody.message) {
        detail = errBody.detail || errBody.message || detail;
      }
    } catch {
      // Ignore non-JSON error body
    }
    throw new Error(detail);
  }

  return (await response.json()) as AssistantTurnStartPayload;
}

export async function getAssistantTurnStatus(
  turnId: string,
  signal?: AbortSignal
): Promise<AssistantTurnStatusPayload> {
  const response = await fetch(assistantEndpoint(`/turns/${encodeURIComponent(turnId)}`), {
    headers: { Accept: 'application/json' },
    signal,
  });
  if (!response.ok) {
    throw new Error(`Falha ao consultar turno do assistente (HTTP ${response.status})`);
  }
  return (await response.json()) as AssistantTurnStatusPayload;
}

export async function cancelAssistantTurn(turnId: string): Promise<void> {
  await fetch(assistantEndpoint(`/turns/${encodeURIComponent(turnId)}/cancel`), {
    method: 'POST',
    headers: { Accept: 'application/json' },
  }).catch(() => undefined);
}
