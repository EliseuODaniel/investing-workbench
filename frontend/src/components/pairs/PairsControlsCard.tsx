import { PairsDraft } from '../../lib/pairsPayload';
import { PairsUniversePresetPayload } from '../../types/api';

interface PairsControlsCardProps {
  draft: PairsDraft;
  presets: PairsUniversePresetPayload[];
  selectedPreset?: PairsUniversePresetPayload | null;
  presetsSource: 'api' | 'fallback';
  presetsLoadError: string | null;
  isResolving: boolean;
  isScreening: boolean;
  isRunning: boolean;
  updateDraft: <K extends keyof PairsDraft>(key: K, value: PairsDraft[K]) => void;
  onResolveUniverse: () => void;
  onRunScreen: () => void;
  onRunBacktest: () => void;
  onRunBatch: () => void;
  onRunResearchBatch: () => void;
}

export function PairsControlsCard({
  draft,
  presets,
  presetsSource,
  presetsLoadError,
  selectedPreset = null,
  isResolving,
  isScreening,
  isRunning,
  updateDraft,
  onResolveUniverse,
  onRunScreen,
  onRunBacktest,
  onRunBatch,
  onRunResearchBatch,
}: PairsControlsCardProps) {
  return (
    <div className="card space-y-5">
      <div className="flex flex-col gap-4 lg:flex-row lg:items-start lg:justify-between">
        <div className="max-w-3xl">
          <h2 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
            Negociação de pares B3
          </h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            Construtor de universo, filtro de cointegração, lotes de cenários e leitura de robustez
            para posições compradas e vendidas em ações brasileiras.
          </p>
          {presetsSource === 'fallback' ? (
            <p className="mt-1 text-xs text-amber-600 dark:text-amber-300">
              Predefinições carregadas localmente (API indisponível no momento).
            </p>
          ) : null}
          {presetsLoadError ? (
            <p className="mt-1 text-xs text-amber-600 dark:text-amber-300">
              {presetsLoadError}
            </p>
          ) : null}
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            className="btn-secondary"
            onClick={onResolveUniverse}
            disabled={isResolving}
          >
            Resolver universo
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={onRunScreen}
            disabled={isScreening}
          >
            Rodar filtro
          </button>
          <button
            type="button"
            className="btn-secondary"
            onClick={onRunBacktest}
            disabled={isRunning}
          >
            Backtest único
          </button>
          <button type="button" className="btn-secondary" onClick={onRunBatch} disabled={isRunning}>
            Lote padrão
          </button>
          <button
            type="button"
            className="btn-primary"
            onClick={onRunResearchBatch}
            disabled={isRunning}
          >
            Lote de pesquisa
          </button>
        </div>
      </div>

      <details open className="rounded-lg border border-gray-200 dark:border-gray-700">
        <summary className="cursor-pointer list-none px-4 py-3 text-sm font-semibold text-gray-900 dark:text-gray-100 flex items-center justify-between">
          <span>Universo e dados</span>
          <span className="text-xs font-normal text-gray-500 dark:text-gray-400">6 campos</span>
        </summary>
        <div className="grid grid-cols-1 gap-4 border-t border-gray-200 p-4 dark:border-gray-700 md:grid-cols-2 xl:grid-cols-3">
          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">Predefinição</span>
            <select
              className="form-input"
              value={draft.presetId}
              onChange={(event) => updateDraft('presetId', event.target.value)}
            >
              {presets.map((preset) => (
                <option key={preset.preset_id} value={preset.preset_id}>
                  {preset.label}
                </option>
              ))}
            </select>
            {selectedPreset && (
              <span className="mt-1 block text-xs text-gray-500 dark:text-gray-400">
                {selectedPreset.description}
              </span>
            )}
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">Início</span>
            <input
              className="form-input"
              type="date"
              value={draft.startDate}
              onChange={(event) => updateDraft('startDate', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">Fim</span>
            <input
              className="form-input"
              type="date"
              value={draft.endDate}
              onChange={(event) => updateDraft('endDate', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Data de referência do Ibov
            </span>
            <input
              className="form-input"
              type="date"
              value={draft.asOfDate}
              onChange={(event) => updateDraft('asOfDate', event.target.value)}
            />
            <span className="mt-1 block text-xs text-gray-500 dark:text-gray-400">
              Para `ibov_historical`, vazio usa a data de início.
            </span>
          </label>

          <label className="block text-sm md:col-span-2">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Tickers customizados
            </span>
            <input
              className="form-input"
              type="text"
              placeholder="PETR4, VALE3, ITUB4"
              value={draft.tickersText}
              onChange={(event) => updateDraft('tickersText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Benchmarks
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.benchmarkIdsText}
              onChange={(event) => updateDraft('benchmarkIdsText', event.target.value)}
            />
          </label>

          <label className="block text-sm md:col-span-2 xl:col-span-3">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Arquivo de referência de aluguel
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.borrowSnapshotPathText}
              onChange={(event) => updateDraft('borrowSnapshotPathText', event.target.value)}
              placeholder="data/borrow/b3_snapshot.csv"
            />
          </label>
        </div>
      </details>

      <details open className="rounded-lg border border-gray-200 dark:border-gray-700">
        <summary className="cursor-pointer list-none px-4 py-3 text-sm font-semibold text-gray-900 dark:text-gray-100 flex items-center justify-between">
          <span>Filtros de seleção</span>
          <span className="text-xs font-normal text-gray-500 dark:text-gray-400">7 campos</span>
        </summary>
        <div className="grid grid-cols-1 gap-4 border-t border-gray-200 p-4 dark:border-gray-700 md:grid-cols-2 xl:grid-cols-3">
          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Formação
            </span>
            <input
              className="form-input"
              type="number"
              value={draft.formationWindowText}
              onChange={(event) => updateDraft('formationWindowText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">Teste</span>
            <input
              className="form-input"
              type="number"
              value={draft.testWindowText}
              onChange={(event) => updateDraft('testWindowText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">Passo</span>
            <input
              className="form-input"
              type="number"
              value={draft.stepWindowText}
              onChange={(event) => updateDraft('stepWindowText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Máx. pares
            </span>
            <input
              className="form-input"
              type="number"
              value={draft.maxPairsText}
              onChange={(event) => updateDraft('maxPairsText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Top-N
            </span>
            <input
              className="form-input"
              type="number"
              value={draft.topNText}
              onChange={(event) => updateDraft('topNText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Correlação retorno mín.
            </span>
            <input
              className="form-input"
              type="number"
              step="0.01"
              value={draft.minReturnCorrText}
              onChange={(event) => updateDraft('minReturnCorrText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Correlação preço mín.
            </span>
            <input
              className="form-input"
              type="number"
              step="0.01"
              value={draft.minLevelCorrText}
              onChange={(event) => updateDraft('minLevelCorrText', event.target.value)}
            />
          </label>
        </div>
      </details>

      <details open className="rounded-lg border border-gray-200 dark:border-gray-700">
        <summary className="cursor-pointer list-none px-4 py-3 text-sm font-semibold text-gray-900 dark:text-gray-100 flex items-center justify-between">
          <span>Parâmetros de cointegração</span>
          <span className="text-xs font-normal text-gray-500 dark:text-gray-400">6 grupos</span>
        </summary>
        <div className="grid grid-cols-1 gap-4 border-t border-gray-200 p-4 dark:border-gray-700 md:grid-cols-2 xl:grid-cols-3">
          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              p-valor máx.
            </span>
            <input
              className="form-input"
              type="number"
              step="0.01"
              value={draft.maxCointPvalueText}
              onChange={(event) => updateDraft('maxCointPvalueText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Half-life mín./máx.
            </span>
            <div className="grid grid-cols-2 gap-2">
              <input
                className="form-input"
                type="number"
                step="0.1"
                value={draft.minHalfLifeText}
                onChange={(event) => updateDraft('minHalfLifeText', event.target.value)}
              />
              <input
                className="form-input"
                type="number"
                step="0.1"
                value={draft.maxHalfLifeText}
                onChange={(event) => updateDraft('maxHalfLifeText', event.target.value)}
              />
            </div>
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Estabilidade mín.
            </span>
            <input
              className="form-input"
              type="number"
              step="0.01"
              value={draft.minStabilityScoreText}
              onChange={(event) => updateDraft('minStabilityScoreText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Risco de quebra máx.
            </span>
            <input
              className="form-input"
              type="number"
              step="0.01"
              value={draft.maxStructuralBreakRiskText}
              onChange={(event) => updateDraft('maxStructuralBreakRiskText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Beta abs mín./máx.
            </span>
            <div className="grid grid-cols-2 gap-2">
              <input
                className="form-input"
                type="number"
                step="0.01"
                value={draft.minBetaAbsText}
                onChange={(event) => updateDraft('minBetaAbsText', event.target.value)}
              />
              <input
                className="form-input"
                type="number"
                step="0.01"
                value={draft.maxBetaAbsText}
                onChange={(event) => updateDraft('maxBetaAbsText', event.target.value)}
              />
            </div>
          </label>

          <label className="flex items-center gap-2 self-end pb-2 text-sm text-gray-700 dark:text-gray-200">
            <input
              type="checkbox"
              checked={draft.requireCointegration}
              onChange={(event) => updateDraft('requireCointegration', event.target.checked)}
            />
            Exigir cointegração
          </label>
        </div>
      </details>

      <details open className="rounded-lg border border-gray-200 dark:border-gray-700">
        <summary className="cursor-pointer list-none px-4 py-3 text-sm font-semibold text-gray-900 dark:text-gray-100 flex items-center justify-between">
          <span>Backtest e execução</span>
          <span className="text-xs font-normal text-gray-500 dark:text-gray-400">8 grupos</span>
        </summary>
        <div className="space-y-4 border-t border-gray-200 p-4 dark:border-gray-700">
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Entrada / Saída / Limite (z)
              </span>
              <div className="grid grid-cols-3 gap-2">
                <input
                  className="form-input"
                  type="number"
                  step="0.1"
                  value={draft.entryZscoreText}
                  onChange={(event) => updateDraft('entryZscoreText', event.target.value)}
                />
                <input
                  className="form-input"
                  type="number"
                  step="0.1"
                  value={draft.exitZscoreText}
                  onChange={(event) => updateDraft('exitZscoreText', event.target.value)}
                />
                <input
                  className="form-input"
                  type="number"
                  step="0.1"
                  value={draft.stopZscoreText}
                  onChange={(event) => updateDraft('stopZscoreText', event.target.value)}
                />
              </div>
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Capital inicial
              </span>
              <input
                className="form-input"
                type="number"
                value={draft.initialCapitalText}
                onChange={(event) => updateDraft('initialCapitalText', event.target.value)}
              />
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Alocação por par
              </span>
              <input
                className="form-input"
                type="number"
                step="0.01"
                value={draft.pairAllocationPctText}
                onChange={(event) => updateDraft('pairAllocationPctText', event.target.value)}
              />
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Construção de portfólio
              </span>
              <select
                className="form-input"
                value={draft.portfolioConstruction}
                onChange={(event) =>
                  updateDraft(
                    'portfolioConstruction',
                    event.target.value as 'equal_notional' | 'risk_parity'
                  )
                }
              >
                <option value="equal_notional">Mesmo valor financeiro</option>
                <option value="risk_parity">Paridade de risco</option>
              </select>
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Vol alvo por par
              </span>
              <input
                className="form-input"
                type="number"
                step="0.01"
                value={draft.targetPairVolatilityText}
                onChange={(event) => updateDraft('targetPairVolatilityText', event.target.value)}
              />
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Taxa / Deslizamento / Aluguel
              </span>
              <div className="grid grid-cols-3 gap-2">
                <input
                  className="form-input"
                  type="number"
                  step="0.0001"
                  value={draft.feeRateText}
                  onChange={(event) => updateDraft('feeRateText', event.target.value)}
                />
                <input
                  className="form-input"
                  type="number"
                  step="0.0001"
                  value={draft.slippageText}
                  onChange={(event) => updateDraft('slippageText', event.target.value)}
                />
                <input
                  className="form-input"
                  type="number"
                  step="0.001"
                  value={draft.shortBorrowRateText}
                  onChange={(event) => updateDraft('shortBorrowRateText', event.target.value)}
                />
              </div>
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Limite gross / net
              </span>
              <div className="grid grid-cols-2 gap-2">
                <input
                  className="form-input"
                  type="number"
                  step="0.01"
                  value={draft.maxGrossExposurePctText}
                  onChange={(event) => updateDraft('maxGrossExposurePctText', event.target.value)}
                />
                <input
                  className="form-input"
                  type="number"
                  step="0.01"
                  value={draft.maxNetExposurePctText}
                  onChange={(event) => updateDraft('maxNetExposurePctText', event.target.value)}
                />
              </div>
            </label>

            <label className="block text-sm">
              <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
                Máx. pares por setor
              </span>
              <input
                className="form-input"
                type="number"
                step="1"
                value={draft.maxSectorPairsText}
                onChange={(event) => updateDraft('maxSectorPairsText', event.target.value)}
              />
            </label>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
            <label className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={draft.useProxyShortBorrow}
                onChange={(event) => updateDraft('useProxyShortBorrow', event.target.checked)}
              />
              Proxy de borrow
            </label>
            <label className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={draft.applyCashYield}
                onChange={(event) => updateDraft('applyCashYield', event.target.checked)}
              />
              Aplicar SELIC em caixa
            </label>
            <label className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-200">
              <input
                type="checkbox"
                checked={draft.explicitMarginModel}
                onChange={(event) => updateDraft('explicitMarginModel', event.target.checked)}
              />
              Modelo explícito de margem
            </label>
          </div>
        </div>
      </details>

      <details className="rounded-2xl border border-gray-200 px-4 py-4 dark:border-gray-800">
        <summary className="cursor-pointer text-sm font-semibold text-gray-900 dark:text-gray-100">
          Batch de pesquisa (avançado)
        </summary>
        <p className="mt-1 text-xs text-gray-500 dark:text-gray-400">
          Gera cenários variando um parâmetro por vez, mais baseline, frictionless e sem filtro.
        </p>

        <div className="mt-4 grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4">
          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Lista de entrada Z
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.researchEntryZscoresText}
              onChange={(event) => updateDraft('researchEntryZscoresText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Lista de saída Z
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.researchExitZscoresText}
              onChange={(event) => updateDraft('researchExitZscoresText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Lista janela Z
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.researchZscoreWindowsText}
              onChange={(event) => updateDraft('researchZscoreWindowsText', event.target.value)}
            />
          </label>

          <label className="block text-sm">
            <span className="mb-1 block font-medium text-gray-700 dark:text-gray-200">
              Lista máx. pares
            </span>
            <input
              className="form-input"
              type="text"
              value={draft.researchMaxPairsText}
              onChange={(event) => updateDraft('researchMaxPairsText', event.target.value)}
            />
          </label>
        </div>

        <label className="mt-4 flex items-center gap-2 text-sm text-gray-700 dark:text-gray-200">
          <input
            type="checkbox"
            checked={draft.researchIncludeDynamicBeta}
            onChange={(event) => updateDraft('researchIncludeDynamicBeta', event.target.checked)}
          />
          Incluir cenário com beta dinâmico
        </label>
      </details>
    </div>
  );
}
