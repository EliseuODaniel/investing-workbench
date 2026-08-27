import { useMemo, useState } from 'react';
import {
  ChevronDown,
  Coins,
  Globe2,
  Landmark,
  ListChecks,
  Search,
  SlidersHorizontal,
  Wallet,
} from 'lucide-react';
import type { InvestmentPresetPayload, InvestmentCatalogPayload } from '../../types/api';
import { formatDate } from '../../lib/utils';
import InvestmentMarketExplorerPanel from './InvestmentMarketExplorerPanel';

type InvestmentsEntryMode = 'guided' | 'manual';

interface InvestmentSetupPresetGroup {
  label: string;
  description: string;
  presets: InvestmentPresetPayload[];
}

interface InvestmentSetupStartTabProps {
  entryMode: InvestmentsEntryMode;
  presetGroups: InvestmentSetupPresetGroup[];
  selectedPresetId: string;
  marketExplorer?: InvestmentCatalogPayload['market_explorer'];
  onChooseGuided: () => void;
  onChooseManual: () => void;
  onApplyPreset: (presetId: string) => void;
  onClearManualSelection: () => void;
  onReturnToGuided: () => void;
}

function objectiveIcon(presetId: string) {
  if (presetId.startsWith('fixed_income_')) {
    return <Landmark className="h-4 w-4" />;
  }
  if (presetId === 'income_focus' || presetId === 'pre_retirement') {
    return <Coins className="h-4 w-4" />;
  }
  if (presetId === 'global_b3') {
    return <Globe2 className="h-4 w-4" />;
  }
  if (presetId === 'balanced_b3' || presetId === 'real_return') {
    return <Wallet className="h-4 w-4" />;
  }
  return <Wallet className="h-4 w-4" />;
}

export default function InvestmentSetupStartTab({
  entryMode,
  presetGroups,
  selectedPresetId,
  marketExplorer,
  onChooseGuided,
  onChooseManual,
  onApplyPreset,
  onClearManualSelection,
  onReturnToGuided,
}: InvestmentSetupStartTabProps) {
  const [showAllPresets, setShowAllPresets] = useState(false);
  const [presetQuery, setPresetQuery] = useState('');
  const allPresets = useMemo(
    () => presetGroups.flatMap((group) => group.presets),
    [presetGroups]
  );
  const visiblePresets = useMemo(() => {
    const normalizedQuery = presetQuery.trim().toLocaleLowerCase('pt-BR');
    const filtered = normalizedQuery
      ? allPresets.filter((preset) =>
          `${preset.label} ${preset.description} ${preset.goal_label}`
            .toLocaleLowerCase('pt-BR')
            .includes(normalizedQuery)
        )
      : allPresets;
    if (showAllPresets || normalizedQuery) return filtered;
    const recommended = filtered.slice(0, 3);
    const selected = filtered.find((preset) => preset.preset_id === selectedPresetId);
    return selected && !recommended.includes(selected) ? [...recommended, selected] : recommended;
  }, [allPresets, presetQuery, selectedPresetId, showAllPresets]);

  return (
    <div className="space-y-5">
      <section className="rounded-2xl border border-gray-200 bg-white p-5 sm:p-6 dark:border-gray-800 dark:bg-gray-900/60">
        <div>
          <h3 className="flex items-center gap-2 text-lg font-semibold text-gray-950 dark:text-white">
            <Landmark className="h-4 w-4 text-blue-600 dark:text-blue-300" aria-hidden="true" />
            Como quer começar?
          </h3>
        </div>

        <div className="mt-4 grid gap-3 md:grid-cols-2">
          <button
            type="button"
            onClick={onChooseGuided}
            className={`min-h-16 rounded-xl border p-4 text-left transition ${
              entryMode === 'guided'
                ? 'border-blue-300 bg-blue-50 dark:border-blue-700 dark:bg-blue-950/30'
                : 'border-gray-200 bg-gray-50 hover:border-gray-300 dark:border-gray-800 dark:bg-gray-950/40 dark:hover:border-gray-700'
            }`}
          >
            <div className="flex items-center gap-2 text-sm font-semibold text-gray-900 dark:text-gray-100">
              <ListChecks className="h-4 w-4 text-blue-600 dark:text-blue-300" />
              Usar estudo pronto
            </div>
            <div className="mt-1 text-xs text-gray-600 dark:text-gray-400">Mais simples</div>
          </button>

          <button
            type="button"
            onClick={onChooseManual}
            className={`min-h-16 rounded-xl border p-4 text-left transition ${
              entryMode === 'manual'
                ? 'border-blue-300 bg-blue-50 dark:border-blue-700 dark:bg-blue-950/30'
                : 'border-gray-200 bg-gray-50 hover:border-gray-300 dark:border-gray-800 dark:bg-gray-950/40 dark:hover:border-gray-700'
            }`}
          >
            <div className="flex items-center gap-2 text-sm font-semibold text-gray-900 dark:text-gray-100">
              <SlidersHorizontal className="h-4 w-4 text-blue-600 dark:text-blue-300" />
              Montar manualmente
            </div>
            <div className="mt-1 text-xs text-gray-500 dark:text-gray-400">Escolha livre</div>
          </button>
        </div>

        {entryMode === 'guided' ? (
          <div className="mt-5 space-y-4">
            <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
              <div>
                <div className="text-sm font-semibold text-gray-900 dark:text-gray-100">
                  Escolha um estudo
                </div>
              </div>
              {(showAllPresets || presetQuery) && (
                <label className="relative block sm:w-72">
                  <span className="sr-only">Buscar estudo pronto</span>
                  <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" />
                  <input
                    type="search"
                    value={presetQuery}
                    onChange={(event) => setPresetQuery(event.target.value)}
                    placeholder="Buscar por objetivo"
                    className="form-input pl-9"
                  />
                </label>
              )}
            </div>

            <div className="grid gap-3 md:grid-cols-2">
                  {visiblePresets.map((preset) => {
                    const active = preset.preset_id === selectedPresetId;
                    return (
                      <button
                        key={preset.preset_id}
                        type="button"
                        onClick={() => onApplyPreset(preset.preset_id)}
                        className={`rounded-xl border p-4 text-left transition ${
                          active
                            ? 'border-blue-300 bg-blue-50 dark:border-blue-700 dark:bg-blue-950/30'
                            : 'border-gray-200 bg-gray-50 hover:border-gray-300 dark:border-gray-800 dark:bg-gray-950/40 dark:hover:border-gray-700'
                        }`}
                      >
                        <div className="flex items-center gap-2 text-sm font-semibold text-gray-900 dark:text-gray-100">
                          {objectiveIcon(preset.preset_id)}
                          {preset.label}
                        </div>
                        <div className="mt-2 text-sm leading-5 text-gray-600 dark:text-gray-300">
                          {preset.goal_label}
                        </div>
                        <div className="mt-3 flex flex-wrap gap-2 text-xs text-gray-500 dark:text-gray-400" aria-label="Resumo do estudo">
                          <span className="rounded-full border border-gray-300 px-2 py-1 dark:border-gray-700">
                            {preset.asset_ids.length} comparativos
                          </span>
                          {preset.default_start_date ? (
                            <span className="rounded-full border border-gray-300 px-2 py-1 dark:border-gray-700">
                              começa em {formatDate(preset.default_start_date)}
                            </span>
                          ) : null}
                          {preset.default_benchmark_ids?.length ? (
                            <span className="rounded-full border border-gray-300 px-2 py-1 dark:border-gray-700">
                              {preset.default_benchmark_ids.length}{' '}
                              {preset.default_benchmark_ids.length === 1 ? 'referência' : 'referências'}
                            </span>
                          ) : null}
                        </div>
                      </button>
                    );
                  })}
            </div>

            {visiblePresets.length === 0 ? (
              <p className="rounded-xl border border-dashed border-gray-300 p-4 text-sm text-gray-600 dark:border-gray-700 dark:text-gray-300">
                Nenhum estudo corresponde à busca.
              </p>
            ) : null}

            {allPresets.length > 3 && !presetQuery ? (
              <button
                type="button"
                onClick={() => setShowAllPresets((current) => !current)}
                className="inline-flex min-h-11 items-center gap-2 rounded-md px-3 text-sm font-semibold text-primary-700 hover:bg-primary-50 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-primary-300 dark:hover:bg-primary-950/30"
                aria-expanded={showAllPresets}
              >
                {showAllPresets ? 'Mostrar somente recomendados' : `Ver todos os ${allPresets.length} estudos`}
                <ChevronDown
                  aria-hidden="true"
                  className={`h-4 w-4 transition-transform ${showAllPresets ? 'rotate-180' : ''}`}
                />
              </button>
            ) : null}
          </div>
        ) : (
          <div className="mt-5 rounded-2xl border border-emerald-200 bg-emerald-50/70 p-4 dark:border-emerald-900/50 dark:bg-emerald-950/20">
            <div className="text-sm font-semibold text-emerald-900 dark:text-emerald-100">
              Modo manual
            </div>
            <div className="mt-4 flex flex-wrap gap-3">
              <button
                type="button"
                onClick={onClearManualSelection}
                className="rounded-full border border-emerald-300 bg-white px-4 py-2 text-sm font-medium text-emerald-800 transition hover:border-emerald-400 dark:border-emerald-700 dark:bg-gray-950 dark:text-emerald-200"
              >
                Limpar seleção atual
              </button>
              <button
                type="button"
                onClick={onReturnToGuided}
                className="rounded-full border border-gray-300 bg-white px-4 py-2 text-sm font-medium text-gray-700 transition hover:border-gray-400 dark:border-gray-700 dark:bg-gray-950 dark:text-gray-200"
              >
                Usar estudo pronto
              </button>
            </div>
          </div>
        )}
      </section>

      {marketExplorer ? (
        <details className="group rounded-2xl border border-gray-200 bg-white dark:border-gray-800 dark:bg-gray-900/60">
          <summary className="flex cursor-pointer list-none items-center justify-between gap-3 p-5 text-sm font-semibold text-gray-900 dark:text-gray-100">
            <span>Explorar mercado (opcional)</span>
            <span className="rounded-full border border-gray-300 px-3 py-1 text-xs font-medium text-gray-600 transition group-open:rotate-0 dark:border-gray-700 dark:text-gray-300">
              {marketExplorer.category_lists.length} listas · {marketExplorer.product_type_facets.length} tipos
            </span>
          </summary>
          <div className="border-t border-gray-200 p-5 dark:border-gray-800">
            <InvestmentMarketExplorerPanel
              explorer={marketExplorer}
              selectedPresetId={selectedPresetId}
            />
          </div>
        </details>
      ) : null}
    </div>
  );
}
