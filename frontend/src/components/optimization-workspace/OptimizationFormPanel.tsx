import { Beaker, Loader2, PlayCircle } from 'lucide-react';
import Button from '../ui/Button';
import FormField from '../ui/FormField';
import { OptimizationFormPanelProps } from './types';

export default function OptimizationFormPanel({
  draft,
  canSubmit,
  isPlanning,
  isExecuting,
  onUpdateDraft,
  onPreviewPlan,
  onRunOptimization,
}: OptimizationFormPanelProps) {
  return (
    <div className="space-y-4">
      <FormField
        label="Estratégias"
        hint="Separadas por vírgula ou linha. Padrão: estratégias do formulário atual."
      >
        {(id) => (
          <input
            id={id}
            value={draft.strategiesText}
            onChange={(event) => onUpdateDraft('strategiesText', event.target.value)}
            placeholder="Simple Martingale, Buy & Hold"
            className="form-input"
          />
        )}
      </FormField>

      <div className="grid grid-cols-2 gap-4">
        <FormField label="Objetivo">
          {(id) => (
            <select
              id={id}
              value={draft.objective}
              onChange={(event) => onUpdateDraft('objective', event.target.value)}
              className="form-input"
            >
              <option value="sharpe_ratio">Índice de Sharpe</option>
              <option value="total_return">Retorno total</option>
              <option value="cagr">CAGR</option>
              <option value="max_drawdown">Drawdown máximo</option>
              <option value="volatility">Volatilidade</option>
            </select>
          )}
        </FormField>
        <FormField label="Direção">
          {(id) => (
            <select
              id={id}
              value={draft.direction}
              onChange={(event) =>
                onUpdateDraft('direction', event.target.value as 'maximize' | 'minimize')
              }
              className="form-input"
            >
              <option value="maximize">Maximizar</option>
              <option value="minimize">Minimizar</option>
            </select>
          )}
        </FormField>
        <FormField label="Modo">
          {(id) => (
            <select
              id={id}
              value={draft.mode}
              onChange={(event) => onUpdateDraft('mode', event.target.value as 'grid' | 'random')}
              className="form-input"
            >
              <option value="grid">Grade</option>
              <option value="random">Aleatório</option>
            </select>
          )}
        </FormField>
        <FormField label="Máx. tentativas">
          {(id) => (
            <input
              id={id}
              value={draft.maxTrialsText}
              onChange={(event) => onUpdateDraft('maxTrialsText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
      </div>

      <FormField label="Semente aleatória">
        {(id) => (
          <input
            id={id}
            value={draft.seedText}
            onChange={(event) => onUpdateDraft('seedText', event.target.value)}
            className="form-input"
          />
        )}
      </FormField>

      <details className="rounded-lg border border-gray-200 dark:border-gray-700">
        <summary className="cursor-pointer px-4 py-3 text-sm font-medium text-gray-700 dark:text-gray-200">
          Espaço de busca (JSON avançado)
        </summary>
        <div className="space-y-4 border-t border-gray-200 dark:border-gray-700 p-4">
          <FormField label="Espaço global (JSON)">
            {(id) => (
              <textarea
                id={id}
                value={draft.globalSpaceText}
                onChange={(event) => onUpdateDraft('globalSpaceText', event.target.value)}
                rows={10}
                className="form-input min-h-[160px] font-mono text-xs"
              />
            )}
          </FormField>

          <FormField label="Sobrescritas por estratégia (JSON)">
            {(id) => (
              <textarea
                id={id}
                value={draft.strategySpaceText}
                onChange={(event) => onUpdateDraft('strategySpaceText', event.target.value)}
                rows={10}
                className="form-input min-h-[160px] font-mono text-xs"
              />
            )}
          </FormField>
        </div>
      </details>

      <div className="flex flex-wrap gap-3">
        <Button
          type="button"
          variant="secondary"
          onClick={onPreviewPlan}
          disabled={!canSubmit || isPlanning}
        >
          {isPlanning ? (
            <Loader2 className="h-4 w-4 animate-spin" />
          ) : (
            <Beaker className="h-4 w-4" />
          )}
          Previsualizar plano
        </Button>
        <Button
          type="button"
          variant="primary"
          onClick={onRunOptimization}
          disabled={!canSubmit || isExecuting}
        >
          {isExecuting ? (
            <Loader2 className="h-4 w-4 animate-spin" />
          ) : (
            <PlayCircle className="h-4 w-4" />
          )}
          Executar otimização
        </Button>
      </div>
    </div>
  );
}
