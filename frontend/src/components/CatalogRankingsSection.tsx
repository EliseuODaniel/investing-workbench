import { useEffect, useMemo, useState } from 'react';
import { ArrowRight, Search } from 'lucide-react';
import { apiClient } from '../lib/api';
import type { InvestmentCatalogPayload, InvestmentInstrumentPayload } from '../types/api';
import { useAssistant } from './assistant/AssistantProvider';
import Badge, { type BadgeTone } from './ui/Badge';
import Card from './ui/Card';
import LoadingSpinner from './LoadingSpinner';

export function resolveEvidenceBadge(instrument: {
  source_kind?: string;
  instrument_id?: string;
  listed_on_b3?: boolean;
}): { label: 'Produto Investível' | 'Índice' | 'Tesouro Varejo' | 'Proxy Econômico'; tone: BadgeTone } {
  const kind = (instrument.source_kind ?? '').toLowerCase();
  const id = (instrument.instrument_id ?? '').toUpperCase();
  if (kind.includes('tesouro') || id.startsWith('TESOURO_') || id.startsWith('NTNB')) {
    return { label: 'Tesouro Varejo', tone: 'info' };
  }
  if (kind.includes('proxy') || id.includes('PROXY') || id === 'CDI_INDEX' || id === 'SELIC') {
    return { label: 'Proxy Econômico', tone: 'warning' };
  }
  if (kind.includes('index') || kind.includes('benchmark') || kind === 'fixed_income_index') {
    return { label: 'Índice', tone: 'neutral' };
  }
  if (instrument.listed_on_b3 || kind === 'listed_security' || kind === 'etf' || kind === 'model_portfolio') {
    return { label: 'Produto Investível', tone: 'success' };
  }
  return { label: 'Índice', tone: 'neutral' };
}

interface CatalogRankingsSectionProps {
  onOpenCompare: () => void;
  onOpenFixedIncome: () => void;
}

export default function CatalogRankingsSection({
  onOpenCompare,
  onOpenFixedIncome,
}: CatalogRankingsSectionProps) {
  const [catalog, setCatalog] = useState<InvestmentCatalogPayload | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [query, setQuery] = useState('');
  const [categoryFilter, setCategoryFilter] = useState('all');
  const { syncStudyContext } = useAssistant();

  useEffect(() => {
    let active = true;
    setIsLoading(true);
    void Promise.resolve(apiClient.getInvestmentCatalog())
      .then((data) => {
        if (active && data) {
          setCatalog(data);
        }
      })
      .catch(() => undefined)
      .finally(() => {
        if (active) setIsLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    syncStudyContext({
      study_kind: 'catalog',
      surface_path: '/catalogo',
      title: 'Catálogo & Rankings de Instrumentos',
      asset_ids: [],
      metrics: { instruments_count: catalog?.instruments.length ?? 0 },
      warnings: [],
    });
  }, [catalog?.instruments.length, syncStudyContext]);

  const filtered = useMemo<InvestmentInstrumentPayload[]>(() => {
    const items = catalog?.instruments ?? [];
    const normalized = query.trim().toLowerCase();
    return items.filter((item) => {
      if (categoryFilter !== 'all' && item.category_id !== categoryFilter) {
        return false;
      }
      if (!normalized) return true;
      return (
        item.label.toLowerCase().includes(normalized) ||
        item.instrument_id.toLowerCase().includes(normalized) ||
        item.description.toLowerCase().includes(normalized) ||
        item.category_label.toLowerCase().includes(normalized)
      );
    });
  }, [catalog?.instruments, categoryFilter, query]);

  return (
    <div className="space-y-6">
      <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h2 className="text-2xl font-semibold tracking-tight sm:text-3xl" style={{ color: 'var(--text)' }}>
            Catálogo &amp; Rankings
          </h2>
          <p className="prose-measure mt-1 text-sm" style={{ color: 'var(--muted)' }}>
            Explore todos os ativos, ETFs B3, títulos públicos e índices com classificação explícita
            do tipo de evidência histórica.
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={onOpenFixedIncome}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3.5 text-xs font-medium"
            style={{
              backgroundColor: 'var(--surface-2)',
              border: '1px solid var(--border-strong)',
              color: 'var(--text)',
            }}
          >
            Renda Fixa BR
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onClick={onOpenCompare}
            className="inline-flex min-h-10 items-center gap-1.5 rounded-xl px-3.5 text-xs font-semibold text-white"
            style={{ backgroundColor: 'var(--accent)' }}
          >
            Abrir Comparador
            <ArrowRight className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      <div className="flex flex-col gap-3 sm:flex-row">
        <label className="relative flex-1">
          <Search
            className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2"
            style={{ color: 'var(--muted)' }}
          />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Buscar ticker, classe ou descrição (ex: IVVB11, IPCA, CDI, WEGE3)..."
            className="form-input pl-9"
          />
        </label>

        <select
          aria-label="Filtrar por categoria"
          value={categoryFilter}
          onChange={(e) => setCategoryFilter(e.target.value)}
          className="form-input sm:w-64"
        >
          <option value="all">Todas as categorias ({catalog?.instruments.length ?? 0})</option>
          {(catalog?.categories ?? []).map((cat) => (
            <option key={cat.category_id} value={cat.category_id}>
              {cat.label} ({cat.count})
            </option>
          ))}
        </select>
      </div>

      {isLoading ? (
        <Card className="rounded-2xl">
          <LoadingSpinner message="Carregando catálogo de instrumentos..." />
        </Card>
      ) : filtered.length === 0 ? (
        <Card className="rounded-2xl text-center text-sm" style={{ color: 'var(--muted)' }}>
          Nenhum instrumento encontrado para os filtros aplicados.
        </Card>
      ) : (
        <div className="grid gap-3 md:grid-cols-2 xl:grid-cols-3">
          {filtered.map((item) => {
            const evidence = resolveEvidenceBadge(item);
            return (
              <Card key={item.instrument_id} className="flex flex-col justify-between rounded-2xl p-4">
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="font-mono-ticker text-xs font-medium" style={{ color: 'var(--muted)' }}>
                        {item.instrument_id}
                      </div>
                      <h3 className="mt-0.5 text-sm font-semibold" style={{ color: 'var(--text)' }}>
                        {item.label}
                      </h3>
                    </div>
                    <Badge tone={evidence.tone}>{evidence.label}</Badge>
                  </div>
                  <p className="mt-2 text-xs leading-relaxed" style={{ color: 'var(--text-soft)' }}>
                    {item.description}
                  </p>
                </div>

                <div
                  className="mt-4 flex items-center justify-between border-t pt-3 text-xs"
                  style={{ borderColor: 'var(--border)' }}
                >
                  <span style={{ color: 'var(--muted)' }}>
                    {item.category_label} · Risco {item.risk_label}
                  </span>
                  <button
                    type="button"
                    onClick={onOpenCompare}
                    className="font-medium transition hover:underline"
                    style={{ color: 'var(--accent)' }}
                  >
                    Comparar
                  </button>
                </div>
              </Card>
            );
          })}
        </div>
      )}
    </div>
  );
}
