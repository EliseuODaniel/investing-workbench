import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import {
  FALLBACK_ASSISTANT_MODELS,
  cancelAssistantTurn,
  getAssistantStatus,
  getAssistantTurnStatus,
  startAssistantTurn,
  type ActiveStudyContext,
  type AssistantDockMode,
  type AssistantEffort,
  type AssistantMessagePayload,
  type AssistantModelOption,
  type AssistantStatusPayload,
} from '../../lib/assistantApi';
import type { ActionChipVisualSpec } from './IwbVisualBlock';

const MODEL_STORAGE_KEY = 'iwb.assistant.model';
const EFFORT_STORAGE_KEY = 'iwb.assistant.effort';

interface AssistantContextValue {
  messages: AssistantMessagePayload[];
  prompt: string;
  setPrompt: (value: string) => void;
  availableModels: AssistantModelOption[];
  selectedModel: string;
  setSelectedModel: (modelId: string) => void;
  selectedEffort: AssistantEffort;
  setSelectedEffort: (effort: AssistantEffort) => void;
  status: AssistantStatusPayload;
  isCheckingStatus: boolean;
  refreshStatus: () => Promise<void>;
  busy: boolean;
  activeTurnId: string | null;
  error: string | null;
  dockMode: AssistantDockMode;
  setDockMode: (mode: AssistantDockMode) => void;
  openAssistant: (prefill?: string, autoSend?: boolean) => void;
  sendMessage: (value: string) => Promise<void>;
  cancelActiveTurn: () => Promise<void>;
  newConversation: () => void;
  studyContext: ActiveStudyContext;
  syncStudyContext: (partial: Partial<ActiveStudyContext>) => void;
  executeVisualAction: (spec: ActionChipVisualSpec) => void;
}

const AssistantContext = createContext<AssistantContextValue | null>(null);

function defaultStudyContext(pathname: string): ActiveStudyContext {
  return {
    study_kind: pathname.startsWith('/comparar')
      ? 'comparison'
      : pathname.startsWith('/renda-fixa')
        ? 'fixed_income'
        : pathname.startsWith('/simular')
          ? 'backtest'
          : pathname.startsWith('/carteiras')
            ? 'portfolio'
            : pathname.startsWith('/catalogo')
              ? 'catalog'
              : pathname.startsWith('/laboratorio')
                ? 'lab'
                : 'home',
    title: null,
    study_id: null,
    surface_path: pathname,
    asset_ids: [],
    date_range: null,
    metrics: {},
    warnings: [],
  };
}

export function AssistantProvider({ children }: { children: ReactNode }) {
  const location = useLocation();
  const navigate = useNavigate();

  const [dockMode, setDockMode] = useState<AssistantDockMode>('closed');
  const [threadId, setThreadId] = useState<string | null>(null);
  const [messages, setMessages] = useState<AssistantMessagePayload[]>([]);
  const [prompt, setPrompt] = useState('');
  const [busy, setBusy] = useState(false);
  const [activeTurnId, setActiveTurnId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isCheckingStatus, setIsCheckingStatus] = useState(false);
  const [status, setStatus] = useState<AssistantStatusPayload>({
    available: false,
    bridge_status: 'offline',
    provider_label: 'Ponte Adro',
    available_models: FALLBACK_ASSISTANT_MODELS,
  });

  const [selectedModel, setSelectedModelState] = useState<string>(() => {
    try {
      return window.localStorage.getItem(MODEL_STORAGE_KEY) || FALLBACK_ASSISTANT_MODELS[0].id;
    } catch {
      return FALLBACK_ASSISTANT_MODELS[0].id;
    }
  });

  const [selectedEffort, setSelectedEffortState] = useState<AssistantEffort>(() => {
    try {
      const saved = window.localStorage.getItem(EFFORT_STORAGE_KEY) as AssistantEffort | null;
      return saved && ['low', 'medium', 'high', 'xhigh'].includes(saved) ? saved : 'high';
    } catch {
      return 'high';
    }
  });

  const [studyContext, setStudyContext] = useState<ActiveStudyContext>(() =>
    defaultStudyContext(location.pathname)
  );

  const pollTimerRef = useRef<number | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  const availableModels = useMemo(
    () =>
      status.available_models && status.available_models.length > 0
        ? status.available_models
        : FALLBACK_ASSISTANT_MODELS,
    [status.available_models]
  );

  const setSelectedModel = useCallback((modelId: string) => {
    setSelectedModelState(modelId);
    try {
      window.localStorage.setItem(MODEL_STORAGE_KEY, modelId);
    } catch {
      // Ignore storage error
    }
  }, []);

  const setSelectedEffort = useCallback((effort: AssistantEffort) => {
    setSelectedEffortState(effort);
    try {
      window.localStorage.setItem(EFFORT_STORAGE_KEY, effort);
    } catch {
      // Ignore storage error
    }
  }, []);

  const refreshStatus = useCallback(async () => {
    setIsCheckingStatus(true);
    try {
      const next = await getAssistantStatus();
      setStatus(next);
    } finally {
      setIsCheckingStatus(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  const previousPathnameRef = useRef(location.pathname);

  useEffect(() => {
    setStudyContext((prev) => ({
      ...prev,
      surface_path: location.pathname,
    }));
    if (previousPathnameRef.current !== location.pathname) {
      previousPathnameRef.current = location.pathname;
      setDockMode((current) => (current === 'expanded' ? 'docked' : current));
    }
  }, [location.pathname]);

  // Global Ctrl+J shortcut to toggle AssistantDock
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'j') {
        event.preventDefault();
        setDockMode((current) => (current === 'closed' ? 'docked' : 'closed'));
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  useEffect(() => {
    return () => {
      if (pollTimerRef.current !== null) {
        window.clearTimeout(pollTimerRef.current);
      }
      abortRef.current?.abort();
    };
  }, []);

  const syncStudyContext = useCallback((partial: Partial<ActiveStudyContext>) => {
    setStudyContext((prev) => ({
      ...prev,
      ...partial,
      metrics: partial.metrics ?? prev.metrics,
      warnings: partial.warnings ?? prev.warnings,
      asset_ids: partial.asset_ids ?? prev.asset_ids,
    }));
  }, []);

  const cancelActiveTurn = useCallback(async () => {
    if (pollTimerRef.current !== null) {
      window.clearTimeout(pollTimerRef.current);
      pollTimerRef.current = null;
    }
    abortRef.current?.abort();
    if (activeTurnId) {
      await cancelAssistantTurn(activeTurnId);
    }
    setActiveTurnId(null);
    setBusy(false);
  }, [activeTurnId]);

  const sendMessage = useCallback(
    async (rawText: string) => {
      const text = rawText.trim();
      if (!text || busy) return;

      setError(null);
      setPrompt('');
      setBusy(true);

      const userEntry: AssistantMessagePayload = {
        id: `user-${Date.now()}`,
        role: 'user',
        content: text,
      };
      setMessages((prev) => [...prev, userEntry]);

      const controller = new AbortController();
      abortRef.current = controller;

      try {
        const started = await startAssistantTurn({
          thread_id: threadId,
          prompt: text,
          model: selectedModel,
          effort: selectedEffort,
          study_context: studyContext,
          signal: controller.signal,
        });

        setThreadId(started.thread_id);
        setActiveTurnId(started.turn_id);

        if (started.status === 'completed' && started.reply) {
          setMessages((prev) => [
            ...prev,
            {
              id: `assistant-${started.turn_id}`,
              role: 'assistant',
              content: started.reply ?? '',
              model_label: started.model_label,
              warnings: started.warnings,
            },
          ]);
          setActiveTurnId(null);
          setBusy(false);
          return;
        }

        const poll = async (turnId: string, attempts: number) => {
          if (attempts > 90) {
            setError('Tempo limite excedido aguardando resposta do assistente.');
            setActiveTurnId(null);
            setBusy(false);
            return;
          }
          try {
            const turn = await getAssistantTurnStatus(turnId, controller.signal);
            if (turn.status === 'completed') {
              setMessages((prev) => [
                ...prev,
                {
                  id: `assistant-${turn.turn_id}`,
                  role: 'assistant',
                  content: turn.reply ?? 'Resposta concluída sem conteúdo textual.',
                  model_label: turn.model_label,
                  warnings: turn.warnings,
                },
              ]);
              setActiveTurnId(null);
              setBusy(false);
            } else if (turn.status === 'failed' || turn.status === 'cancelled') {
              setError(turn.error ?? 'A execução do assistente foi interrompida.');
              setActiveTurnId(null);
              setBusy(false);
            } else {
              pollTimerRef.current = window.setTimeout(() => {
                void poll(turnId, attempts + 1);
              }, 900);
            }
          } catch (pollErr) {
            if (controller.signal.aborted) return;
            setError(pollErr instanceof Error ? pollErr.message : 'Falha na comunicação com a IA.');
            setActiveTurnId(null);
            setBusy(false);
          }
        };

        pollTimerRef.current = window.setTimeout(() => {
          void poll(started.turn_id, 1);
        }, 650);
      } catch (err) {
        if (controller.signal.aborted) return;
        const message =
          err instanceof Error
            ? err.message
            : 'Assistente indisponível no momento. Verifique a Ponte Adro ou API Cloud.';
        setError(message);
        setBusy(false);
        setActiveTurnId(null);
      }
    },
    [busy, selectedEffort, selectedModel, studyContext, threadId]
  );

  const openAssistant = useCallback(
    (prefill?: string, autoSend = false) => {
      setDockMode((current) => (current === 'closed' ? 'docked' : current));
      if (prefill) {
        if (autoSend) {
          void sendMessage(prefill);
        } else {
          setPrompt(prefill);
        }
      }
    },
    [sendMessage]
  );

  const newConversation = useCallback(() => {
    void cancelActiveTurn();
    setThreadId(null);
    setMessages([]);
    setError(null);
    setPrompt('');
  }, [cancelActiveTurn]);

  const executeVisualAction = useCallback(
    (spec: ActionChipVisualSpec) => {
      switch (spec.action_id) {
        case 'open_fixed_income_gross_up':
          navigate('/renda-fixa?aba=gross-up');
          break;
        case 'open_stress_test':
          navigate('/renda-fixa?aba=stress');
          break;
        case 'open_preset':
        case 'apply_comparison': {
          const preset = typeof spec.payload?.preset_id === 'string' ? spec.payload.preset_id : '';
          navigate(preset ? `/comparar?preset=${encodeURIComponent(preset)}` : '/comparar');
          break;
        }
        case 'open_simulator':
          navigate('/simular');
          break;
        case 'open_portfolios':
          navigate('/carteiras');
          break;
        case 'open_catalog':
          navigate('/catalogo');
          break;
        default:
          navigate('/comparar');
          break;
      }
    },
    [navigate]
  );

  const value = useMemo<AssistantContextValue>(
    () => ({
      messages,
      prompt,
      setPrompt,
      availableModels,
      selectedModel,
      setSelectedModel,
      selectedEffort,
      setSelectedEffort,
      status,
      isCheckingStatus,
      refreshStatus,
      busy,
      activeTurnId,
      error,
      dockMode,
      setDockMode,
      openAssistant,
      sendMessage,
      cancelActiveTurn,
      newConversation,
      studyContext,
      syncStudyContext,
      executeVisualAction,
    }),
    [
      messages,
      prompt,
      availableModels,
      selectedModel,
      setSelectedModel,
      selectedEffort,
      setSelectedEffort,
      status,
      isCheckingStatus,
      refreshStatus,
      busy,
      activeTurnId,
      error,
      dockMode,
      openAssistant,
      sendMessage,
      cancelActiveTurn,
      newConversation,
      studyContext,
      syncStudyContext,
      executeVisualAction,
    ]
  );

  return <AssistantContext.Provider value={value}>{children}</AssistantContext.Provider>;
}

const NOOP_CONTEXT: AssistantContextValue = {
  messages: [],
  prompt: '',
  setPrompt: () => undefined,
  availableModels: FALLBACK_ASSISTANT_MODELS,
  selectedModel: FALLBACK_ASSISTANT_MODELS[0].id,
  setSelectedModel: () => undefined,
  selectedEffort: 'high',
  setSelectedEffort: () => undefined,
  status: {
    available: false,
    bridge_status: 'offline',
    provider_label: 'Ponte Adro',
    available_models: FALLBACK_ASSISTANT_MODELS,
  },
  isCheckingStatus: false,
  refreshStatus: async () => undefined,
  busy: false,
  activeTurnId: null,
  error: null,
  dockMode: 'closed',
  setDockMode: () => undefined,
  openAssistant: () => undefined,
  sendMessage: async () => undefined,
  cancelActiveTurn: async () => undefined,
  newConversation: () => undefined,
  studyContext: defaultStudyContext('/'),
  syncStudyContext: () => undefined,
  executeVisualAction: () => undefined,
};

export function useAssistant(): AssistantContextValue {
  return useContext(AssistantContext) ?? NOOP_CONTEXT;
}
