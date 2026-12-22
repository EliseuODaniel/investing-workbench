import { useEffect, useRef } from 'react';
import {
  AlertTriangle,
  Maximize2,
  Minimize2,
  RefreshCw,
  RotateCcw,
  Send,
  Sparkles,
  Square,
  X,
} from 'lucide-react';
import { useAssistant } from './AssistantProvider';
import IwbVisualBlock, { splitAssistantContent } from './IwbVisualBlock';
import type { AssistantEffort } from '../../lib/assistantApi';

const EFFORT_LABELS: Record<AssistantEffort, string> = {
  low: 'Baixo',
  medium: 'Médio',
  high: 'Alto',
  xhigh: 'Máximo',
};

const QUICK_PROMPTS = [
  'Compare CDB 110% CDI vs LCI 92% CDI em 2 anos',
  'Qual o risco de marcação a mercado no Tesouro IPCA+?',
  'Explique os limites metodológicos do estudo atual',
];

export default function AssistantDock() {
  const {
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
    error,
    dockMode,
    setDockMode,
    sendMessage,
    cancelActiveTurn,
    newConversation,
    studyContext,
    executeVisualAction,
  } = useAssistant();

  const isOpen = dockMode !== 'closed';
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!isOpen) return;
    const onEscape = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      setDockMode(dockMode === 'expanded' ? 'docked' : 'closed');
    };
    window.addEventListener('keydown', onEscape);
    return () => window.removeEventListener('keydown', onEscape);
  }, [dockMode, isOpen, setDockMode]);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [messages, busy]);

  const currentModelObj =
    availableModels.find((m) => m.id === selectedModel) ?? availableModels[0];

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    void sendMessage(prompt);
  };

  if (!isOpen) {
    return (
      <div className="iwb-assistant-launcher">
        <button
          type="button"
          onClick={() => setDockMode('docked')}
          aria-expanded={false}
          aria-label="Abrir Assistente IA"
          title="Abrir Assistente IA (Ctrl+J)"
          className="inline-flex min-h-12 items-center gap-2 rounded-full px-4 py-2.5 text-sm font-medium text-white shadow-lg transition hover:opacity-95"
          style={{
            backgroundColor: 'var(--accent)',
            boxShadow: 'var(--shadow-md)',
          }}
        >
          <Sparkles className="h-4 w-4" aria-hidden="true" />
          <span>Assistente IA</span>
          <kbd className="hidden rounded bg-white/15 px-1.5 py-0.5 font-mono text-[10px] sm:inline">
            Ctrl+J
          </kbd>
        </button>
      </div>
    );
  }

  const contentWidthClass = dockMode === 'expanded' ? 'mx-auto w-full max-w-4xl' : 'w-full';

  return (
    <aside className={`iwb-assistant-dock ${dockMode}`} aria-label="Assistente de Pesquisa IA">
      <div className={`iwb-assistant-panel ${dockMode}`} role="dialog" aria-label="Assistente IA">
          <header
            className="flex items-center justify-between gap-2 px-4 py-3"
            style={{ borderBottom: '1px solid var(--border)', backgroundColor: 'var(--bg-elevated)' }}
          >
            <div className="flex min-w-0 items-center gap-2.5">
              <span
                className="grid h-7 w-7 shrink-0 place-items-center rounded-lg"
                style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
              >
                <Sparkles className="h-4 w-4" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <div className="truncate text-sm font-semibold" style={{ color: 'var(--text)' }}>
                  Assistente Quant &amp; Pesquisa
                </div>
                <div className="flex items-center gap-1.5 text-[11px]" style={{ color: 'var(--muted)' }}>
                  <span
                    className="h-1.5 w-1.5 rounded-full"
                    style={{
                      backgroundColor: status.available ? 'var(--success)' : 'var(--warning)',
                    }}
                  />
                  <span className="truncate">
                    {status.available
                      ? `${currentModelObj.providerLabel} online`
                      : 'Modo degradado (ponte offline)'}
                  </span>
                </div>
              </div>
            </div>

            <div className="flex items-center gap-1">
              <button
                type="button"
                onClick={newConversation}
                className="grid h-8 w-8 place-items-center rounded-lg transition hover:opacity-80"
                style={{ color: 'var(--muted)' }}
                aria-label="Nova conversa"
                title="Nova conversa"
              >
                <RotateCcw className="h-4 w-4" />
              </button>
              <button
                type="button"
                onClick={() => setDockMode(dockMode === 'expanded' ? 'docked' : 'expanded')}
                className="grid h-8 w-8 place-items-center rounded-lg transition hover:opacity-80"
                style={{ color: 'var(--muted)' }}
                aria-label={dockMode === 'expanded' ? 'Restaurar painel lateral' : 'Expandir assistente'}
                title={dockMode === 'expanded' ? 'Restaurar painel lateral' : 'Expandir'}
              >
                {dockMode === 'expanded' ? (
                  <Minimize2 className="h-4 w-4" />
                ) : (
                  <Maximize2 className="h-4 w-4" />
                )}
              </button>
              <button
                type="button"
                onClick={() => setDockMode('closed')}
                className="grid h-8 w-8 place-items-center rounded-lg transition hover:opacity-80"
                style={{ color: 'var(--muted)' }}
                aria-label="Fechar assistente"
                title="Fechar (Esc)"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
          </header>

          {/* Model & Effort Bar + Active Study Context */}
          <div
            className="flex flex-wrap items-center justify-between gap-2 px-4 py-2 text-xs"
            style={{ borderBottom: '1px solid var(--border-soft)', backgroundColor: 'var(--surface)' }}
          >
            <div className="flex flex-wrap items-center gap-2">
              <label className="flex items-center gap-1.5">
                <span className="sr-only">Modelo de IA</span>
                <select
                  aria-label="Modelo de IA"
                  value={selectedModel}
                  onChange={(e) => setSelectedModel(e.target.value)}
                  className="rounded-md px-2 py-1 text-xs font-medium"
                  style={{
                    backgroundColor: 'var(--surface-2)',
                    border: '1px solid var(--border-strong)',
                    color: 'var(--text)',
                  }}
                >
                  {availableModels.map((model) => (
                    <option key={model.id} value={model.id}>
                      {model.label} ({model.providerLabel})
                    </option>
                  ))}
                </select>
              </label>

              <label className="flex items-center gap-1">
                <span className="sr-only">Esforço de raciocínio</span>
                <select
                  aria-label="Esforço de raciocínio"
                  value={selectedEffort}
                  onChange={(e) => setSelectedEffort(e.target.value as AssistantEffort)}
                  className="rounded-md px-2 py-1 text-xs font-medium"
                  style={{
                    backgroundColor: 'var(--surface-2)',
                    border: '1px solid var(--border-strong)',
                    color: 'var(--text)',
                  }}
                >
                  {currentModelObj.efforts.map((eff) => (
                    <option key={eff} value={eff}>
                      {EFFORT_LABELS[eff]}
                    </option>
                  ))}
                </select>
              </label>
            </div>

            {studyContext.title || studyContext.asset_ids.length > 0 ? (
              <span
                className="max-w-full truncate rounded-full px-2 py-0.5 text-[11px]"
                style={{ backgroundColor: 'var(--surface-2)', color: 'var(--text-soft)' }}
                title={`Contexto ativo: ${studyContext.title ?? studyContext.surface_path}`}
              >
                Contexto: {studyContext.title ?? studyContext.asset_ids.slice(0, 3).join(', ')}
              </span>
            ) : null}
          </div>

          {/* Degraded Bridge Notice */}
          {!status.available ? (
            <div
              className="mx-4 mt-3 flex items-start justify-between gap-3 rounded-xl px-3 py-2.5 text-xs"
              style={{
                backgroundColor: 'var(--warning-soft)',
                border: '1px solid var(--border)',
                color: 'var(--text)',
              }}
              role="status"
            >
              <div className="flex items-start gap-2">
                <AlertTriangle
                  className="mt-0.5 h-4 w-4 shrink-0"
                  style={{ color: 'var(--warning)' }}
                />
                <div>
                  <div className="font-semibold">Ponte de IA indisponível</div>
                  <p className="mt-0.5 leading-relaxed" style={{ color: 'var(--text-soft)' }}>
                    {status.message ??
                      'Conecte a Ponte Adro local ou configure GEMINI_API_KEY / OPENAI_API_KEY no servidor. Todos os cálculos determinísticos seguem ativos.'}
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={() => void refreshStatus()}
                disabled={isCheckingStatus}
                className="inline-flex shrink-0 items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium"
                style={{
                  backgroundColor: 'var(--surface)',
                  border: '1px solid var(--border-strong)',
                  color: 'var(--text)',
                }}
              >
                <RefreshCw className={`h-3 w-3 ${isCheckingStatus ? 'animate-spin' : ''}`} />
                Testar
              </button>
            </div>
          ) : null}

          {/* Messages */}
          <div ref={scrollRef} className="flex-1 overflow-y-auto px-4 py-3">
            <div className={`space-y-3 ${contentWidthClass}`}>
            {messages.length === 0 ? (
              <div className="space-y-3 py-4">
                <p className="text-xs leading-relaxed" style={{ color: 'var(--muted)' }}>
                  Pesquisa histórica fundamentada no estudo aberto na tela. Nenhuma ordem é executada
                  sem sua confirmação explícita.
                </p>
                <div className="space-y-1.5">
                  {QUICK_PROMPTS.map((suggestion) => (
                    <button
                      key={suggestion}
                      type="button"
                      onClick={() => void sendMessage(suggestion)}
                      className="block w-full rounded-xl px-3 py-2 text-left text-xs transition hover:opacity-90"
                      style={{
                        backgroundColor: 'var(--surface-2)',
                        border: '1px solid var(--border)',
                        color: 'var(--text-soft)',
                      }}
                    >
                      {suggestion}
                    </button>
                  ))}
                </div>
              </div>
            ) : (
              messages.map((entry) => {
                const segments =
                  entry.role === 'assistant'
                    ? splitAssistantContent(entry.content)
                    : [{ type: 'text' as const, text: entry.content }];
                return (
                  <div
                    key={entry.id}
                    className={`rounded-xl px-3.5 py-2.5 text-sm leading-relaxed ${
                      entry.role === 'user' ? 'ml-6' : 'mr-2'
                    }`}
                    style={
                      entry.role === 'user'
                        ? {
                            backgroundColor: 'var(--accent-soft)',
                            border: '1px solid var(--accent-ring)',
                            color: 'var(--text)',
                          }
                        : {
                            backgroundColor: 'var(--surface-2)',
                            border: '1px solid var(--border)',
                            color: 'var(--text)',
                          }
                    }
                  >
                    {entry.model_label ? (
                      <div
                        className="mb-1 text-[10px] font-medium uppercase tracking-wider"
                        style={{ color: 'var(--muted)' }}
                      >
                        {entry.model_label}
                      </div>
                    ) : null}
                    <div className="space-y-2 whitespace-pre-wrap">
                      {segments.map((seg, idx) =>
                        seg.type === 'visual' ? (
                          <IwbVisualBlock
                            key={`${entry.id}-vis-${idx}`}
                            spec={seg.spec}
                            onExecuteAction={executeVisualAction}
                          />
                        ) : (
                          <p key={`${entry.id}-txt-${idx}`} className="text-xs leading-relaxed">
                            {seg.text}
                          </p>
                        )
                      )}
                    </div>
                  </div>
                );
              })
            )}

            {busy ? (
              <div
                className="flex items-center justify-between rounded-xl px-3 py-2 text-xs"
                style={{ backgroundColor: 'var(--surface-2)', color: 'var(--muted)' }}
              >
                <span>Analisando estudo com {currentModelObj.label}...</span>
                <button
                  type="button"
                  onClick={() => void cancelActiveTurn()}
                  className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium"
                  style={{
                    backgroundColor: 'var(--danger-soft)',
                    color: 'var(--danger)',
                  }}
                >
                  <Square className="h-3 w-3" /> Cancelar
                </button>
              </div>
            ) : null}

            {error ? (
              <div
                className="rounded-xl px-3 py-2 text-xs"
                style={{
                  backgroundColor: 'var(--danger-soft)',
                  color: 'var(--danger)',
                }}
                role="alert"
              >
                {error}
              </div>
            ) : null}
            </div>
          </div>

          {/* Composer */}
          <div
            className="p-3"
            style={{ borderTop: '1px solid var(--border)', backgroundColor: 'var(--bg-elevated)' }}
          >
            <form onSubmit={handleSubmit} className={`flex items-end gap-2 ${contentWidthClass}`}>
            <textarea
              rows={2}
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault();
                  void sendMessage(prompt);
                }
              }}
              placeholder="Pergunte sobre ativos, impostos, drawdown ou metodologia..."
              aria-label="Mensagem para o assistente"
              className="flex-1 resize-none rounded-xl px-3 py-2 text-xs focus:outline-none"
              style={{
                backgroundColor: 'var(--surface-2)',
                border: '1px solid var(--border-strong)',
                color: 'var(--text)',
              }}
            />
            <button
              type="submit"
              disabled={busy || !prompt.trim()}
              aria-label="Enviar mensagem"
              className="grid h-10 w-10 shrink-0 place-items-center rounded-xl text-white transition disabled:opacity-40"
              style={{ backgroundColor: 'var(--accent)' }}
            >
              <Send className="h-4 w-4" />
            </button>
          </form>
          </div>
        </div>
    </aside>
  );
}
