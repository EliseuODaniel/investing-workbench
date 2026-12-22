import { useEffect, useState } from 'react';
import {
  Activity,
  ArrowRight,
  BarChart3,
  Briefcase,
  FlaskConical,
  History,
  Landmark,
  Scale,
  Sparkles,
} from 'lucide-react';
import { useSystemStatus } from '../../hooks/useSystemStatus';
import { useAssistant } from '../assistant/AssistantProvider';
import Card from '../ui/Card';

interface HomeSectionProps {
  runsCount: number;
  workspaceCount: number;
  onOpenInvestments: () => void;
  onOpenFixedIncome: () => void;
  onOpenPortfolios: () => void;
  onStartSimulation: () => void;
  onOpenResults: () => void;
  onOpenAdvanced: () => void;
}

export default function HomeSection({
  runsCount,
  workspaceCount,
  onOpenInvestments,
  onOpenFixedIncome,
  onOpenPortfolios,
  onStartSimulation,
  onOpenResults,
  onOpenAdvanced,
}: HomeSectionProps) {
  const [question, setQuestion] = useState('');
  const { openAssistant, syncStudyContext } = useAssistant();
  const { status, isStale, error } = useSystemStatus();

  useEffect(() => {
    syncStudyContext({
      study_kind: 'home',
      surface_path: '/',
      title: 'Painel Inicial Investing Workbench',
      asset_ids: [],
      metrics: { runs_count: runsCount, workspace_count: workspaceCount },
      warnings: [],
    });
  }, [runsCount, syncStudyContext, workspaceCount]);

  const handleAsk = (event: React.FormEvent) => {
    event.preventDefault();
    const trimmed = question.trim();
    if (!trimmed) {
      openAssistant();
      return;
    }
    openAssistant(trimmed, true);
    setQuestion('');
  };

  const anchorStudies = [
    {
      id: 'compare-ipca-cdi',
      eyebrow: 'Comparador',
      title: 'IPCA+ vs CDI vs Bolsa BR',
      description: 'Compare poder de compra real, drawdown em Reais e impostos lado a lado.',
      action: 'Abrir comparador',
      icon: Scale,
      onClick: onOpenInvestments,
    },
    {
      id: 'rf-gross-up',
      eyebrow: 'Renda Fixa BR',
      title: 'CDB % CDI vs LCI/LCA & Tesouro',
      description: 'Calcule gross-up com IR/IOF regressivo e estresse de marcação a mercado (Δbps).',
      action: 'Calcular Renda Fixa',
      icon: Landmark,
      onClick: onOpenFixedIncome,
    },
    {
      id: 'portfolios-rebalance',
      eyebrow: 'Carteiras & Metas',
      title: 'Aportes Inteligentes & Rebalanceamento',
      description: 'Aloque novos aportes sem giro desnecessário e exporte lâmina executiva.',
      action: 'Gerenciar carteiras',
      icon: Briefcase,
      onClick: onOpenPortfolios,
    },
    {
      id: 'simulate-strategy',
      eyebrow: 'Simulador Causal',
      title: 'Testar Estratégia na B3',
      description: 'Backtest causal next-open com custos de execução, liquidez e selo de prontidão.',
      action: 'Abrir simulador',
      icon: BarChart3,
      onClick: onStartSimulation,
    },
  ];

  return (
    <div className="space-y-8">
      {/* Natural-Language Investigation Bar */}
      <section className="space-y-4 pt-2">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h1
              className="text-2xl font-semibold tracking-tight sm:text-3xl"
              style={{ color: 'var(--text)' }}
            >
              O que você quer investigar hoje?
            </h1>
            <p className="mt-1 text-sm" style={{ color: 'var(--muted)' }}>
              Faça uma pergunta em português ao Assistente ou inicie um estudo determinístico em um clique.
            </p>
          </div>

          <div
            className="inline-flex items-center gap-2 rounded-full px-3 py-1 text-xs"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border)',
              color: 'var(--text-soft)',
            }}
          >
            <Activity
              className="h-3.5 w-3.5"
              style={{ color: error || isStale ? 'var(--warning)' : 'var(--success)' }}
            />
            <span>
              {error
                ? 'Modo offline parcial'
                : status
                  ? `${status.dataset_count} base(s) · ${status.config_count} config(s)`
                  : 'Dados sincronizados'}
            </span>
          </div>
        </div>

        <form
          onSubmit={handleAsk}
          className="iwb-surface flex flex-col gap-2 rounded-2xl p-2 sm:flex-row sm:items-center"
        >
          <div className="flex flex-1 items-center gap-2.5 px-2.5">
            <Sparkles className="h-4 w-4 shrink-0" style={{ color: 'var(--accent)' }} />
            <input
              type="text"
              value={question}
              onChange={(e) => setQuestion(e.target.value)}
              placeholder="Ex.: Vale mais um CDB 112% CDI ou uma LCI 92% CDI em 2 anos? Ou quanto o Tesouro IPCA+ cai se o juro subir +150 bps?"
              aria-label="O que você quer investigar hoje?"
              className="h-11 w-full bg-transparent text-sm focus:outline-none"
              style={{ color: 'var(--text)' }}
            />
          </div>
          <button
            type="submit"
            className="inline-flex min-h-11 shrink-0 items-center justify-center gap-2 rounded-xl px-4 text-sm font-semibold text-white transition hover:opacity-95"
            style={{ backgroundColor: 'var(--accent)' }}
          >
            <span>Investigar com IA</span>
            <ArrowRight className="h-4 w-4" aria-hidden="true" />
          </button>
        </form>
      </section>

      {/* 4 One-Click Anchor Studies */}
      <section aria-label="Estudos âncora" className="grid gap-4 md:grid-cols-2 xl:grid-cols-4">
        {anchorStudies.map((study) => {
          const Icon = study.icon;
          return (
            <Card
              key={study.id}
              className="flex flex-col justify-between rounded-2xl p-5 transition hover:border-[var(--accent-ring)]"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span
                    className="grid h-10 w-10 place-items-center rounded-xl"
                    style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                  >
                    <Icon className="h-5 w-5" aria-hidden="true" />
                  </span>
                  <span
                    className="text-[11px] font-semibold uppercase tracking-wider"
                    style={{ color: 'var(--muted)' }}
                  >
                    {study.eyebrow}
                  </span>
                </div>
                <h2 className="mt-4 text-base font-semibold" style={{ color: 'var(--text)' }}>
                  {study.title}
                </h2>
                <p className="mt-1.5 text-xs leading-relaxed" style={{ color: 'var(--text-soft)' }}>
                  {study.description}
                </p>
              </div>

              <button
                type="button"
                onClick={study.onClick}
                className="mt-5 inline-flex min-h-10 w-full items-center justify-between rounded-xl px-3.5 text-xs font-semibold transition"
                style={{
                  backgroundColor: 'var(--surface-2)',
                  border: '1px solid var(--border)',
                  color: 'var(--text)',
                }}
              >
                <span>{study.action}</span>
                <ArrowRight className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
            </Card>
          );
        })}
      </section>

      {/* Recent Runs & Saved Studies Strip */}
      <section className="grid gap-4 sm:grid-cols-3">
        <Card className="flex items-center justify-between rounded-2xl p-4">
          <div>
            <div className="text-xs font-medium" style={{ color: 'var(--muted)' }}>
              Simulações no histórico
            </div>
            <div className="kpi-value font-mono-ticker mt-1 text-2xl font-semibold" style={{ color: 'var(--text)' }}>
              {runsCount}
            </div>
          </div>
          <button
            type="button"
            onClick={onOpenResults}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3 text-xs font-medium"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border)',
              color: 'var(--text)',
            }}
          >
            <History className="h-3.5 w-3.5" />
            Abrir
          </button>
        </Card>

        <Card className="flex items-center justify-between rounded-2xl p-4">
          <div>
            <div className="text-xs font-medium" style={{ color: 'var(--muted)' }}>
              Estudos salvos
            </div>
            <div className="kpi-value font-mono-ticker mt-1 text-2xl font-semibold" style={{ color: 'var(--text)' }}>
              {workspaceCount}
            </div>
          </div>
          <button
            type="button"
            onClick={onOpenResults}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3 text-xs font-medium"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border)',
              color: 'var(--text)',
            }}
          >
            Ver estudos
          </button>
        </Card>

        <Card className="flex items-center justify-between rounded-2xl p-4">
          <div>
            <div className="text-xs font-medium" style={{ color: 'var(--muted)' }}>
              Pesquisa avançada
            </div>
            <div className="mt-1 text-sm font-semibold" style={{ color: 'var(--text)' }}>
              Laboratório Quant
            </div>
          </div>
          <button
            type="button"
            onClick={onOpenAdvanced}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3 text-xs font-medium"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border)',
              color: 'var(--text)',
            }}
          >
            <FlaskConical className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
            Abrir Lab
          </button>
        </Card>
      </section>
    </div>
  );
}
