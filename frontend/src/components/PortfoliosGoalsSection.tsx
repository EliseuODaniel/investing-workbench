import { lazy, Suspense, useEffect, useState } from 'react';
import { Briefcase, FileText, PiggyBank, Target } from 'lucide-react';
import { useAssistant } from './assistant/AssistantProvider';
import AssistantContextActions from './assistant/AssistantContextActions';
import LoadingSpinner from './LoadingSpinner';
import Card from './ui/Card';

const AllocationSection = lazy(() => import('./app-shell/AllocationSection'));
const OrganizerWorkspace = lazy(() => import('./OrganizerWorkspace'));

interface PortfoliosGoalsSectionProps {
  onError: (message: string | null) => void;
  onOpenCompare: () => void;
}

export default function PortfoliosGoalsSection({
  onError,
  onOpenCompare,
}: PortfoliosGoalsSectionProps) {
  const [activeTab, setActiveTab] = useState<'allocation' | 'organizer'>('allocation');
  const { syncStudyContext } = useAssistant();

  useEffect(() => {
    syncStudyContext({
      study_kind: 'portfolio',
      surface_path: '/carteiras',
      title: activeTab === 'allocation' ? 'Plano de Rebalanceamento & Carteiras' : 'Metas & Organizador Pessoal',
      asset_ids: [],
      metrics: {},
      warnings: [],
    });
  }, [activeTab, syncStudyContext]);

  return (
    <div className="space-y-6">
      <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl" style={{ color: 'var(--text)' }}>
            Carteiras &amp; Metas
          </h2>
          <p className="prose-measure mt-1 text-sm" style={{ color: 'var(--muted)' }}>
            Consolide carteiras salvas, planeje aportes inteligentes, rebalanceie pesos-alvo e
            exporte lâminas executivas.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={onOpenCompare}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3.5 text-xs font-medium transition"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border-strong)',
              color: 'var(--text)',
            }}
          >
            <FileText className="h-3.5 w-3.5" style={{ color: 'var(--accent)' }} />
            Comparar &amp; Lâmina PDF
          </button>
          <AssistantContextActions subject="Planejamento de Carteiras e Rebalanceamento" compact />
        </div>
      </header>

      <div
        role="tablist"
        aria-label="Seções de Carteiras e Metas"
        className="inline-flex rounded-xl p-1"
        style={{ backgroundColor: 'var(--surface-2)', border: '1px solid var(--border)' }}
      >
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'allocation'}
          onClick={() => setActiveTab('allocation')}
          className="inline-flex min-h-10 items-center gap-2 rounded-lg px-4 text-sm font-medium transition"
          style={
            activeTab === 'allocation'
              ? { backgroundColor: 'var(--surface)', color: 'var(--text)', boxShadow: 'var(--shadow-sm)' }
              : { color: 'var(--muted)' }
          }
        >
          <Briefcase className="h-4 w-4" aria-hidden="true" />
          Rebalanceamento &amp; Aportes
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === 'organizer'}
          onClick={() => setActiveTab('organizer')}
          className="inline-flex min-h-10 items-center gap-2 rounded-lg px-4 text-sm font-medium transition"
          style={
            activeTab === 'organizer'
              ? { backgroundColor: 'var(--surface)', color: 'var(--text)', boxShadow: 'var(--shadow-sm)' }
              : { color: 'var(--muted)' }
          }
        >
          <Target className="h-4 w-4" aria-hidden="true" />
          Metas &amp; Organizador Pessoal
        </button>
      </div>

      <Card className="rounded-2xl p-4 sm:p-6">
        <Suspense
          fallback={
            <LoadingSpinner
              message={
                activeTab === 'allocation'
                  ? 'Carregando plano de alocação...'
                  : 'Carregando metas e organizador...'
              }
            />
          }
        >
          {activeTab === 'allocation' ? (
            <AllocationSection onError={onError} />
          ) : (
            <OrganizerWorkspace onError={onError} />
          )}
        </Suspense>
      </Card>

      <div
        className="flex items-center gap-2 rounded-xl px-4 py-3 text-xs"
        style={{ backgroundColor: 'var(--surface-2)', color: 'var(--muted)' }}
      >
        <PiggyBank className="h-4 w-4 shrink-0" style={{ color: 'var(--accent)' }} />
        <span>
          Dica: os aportes inteligentes (water-filling) priorizam classes abaixo do peso-alvo sem
          gerar vendas tributáveis desnecessárias.
        </span>
      </div>
    </div>
  );
}
