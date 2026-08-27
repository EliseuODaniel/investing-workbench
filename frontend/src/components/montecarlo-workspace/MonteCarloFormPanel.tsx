import { Activity, Loader2 } from 'lucide-react';
import Button from '../ui/Button';
import FormField from '../ui/FormField';
import { MonteCarloFormPanelProps } from './types';

export default function MonteCarloFormPanel({
  draft,
  currentRunId,
  selectedConfigPath,
  canSubmit,
  isExecuting,
  onUpdateDraft,
  onRun,
}: MonteCarloFormPanelProps) {
  return (
    <div className="space-y-4">
      <div className="grid grid-cols-2 gap-3">
        <button
          type="button"
          onClick={() => onUpdateDraft('sourceMode', 'current-run')}
          className={`rounded-lg border px-3 py-2 text-sm ${
            draft.sourceMode === 'current-run'
              ? 'border-rose-500 bg-rose-50 text-rose-700 dark:border-rose-400 dark:bg-rose-950/30 dark:text-rose-200'
              : 'border-gray-200 text-gray-600 dark:border-gray-700 dark:text-gray-300'
          }`}
        >
          Execução atual
        </button>
        <button
          type="button"
          onClick={() => onUpdateDraft('sourceMode', 'config')}
          className={`rounded-lg border px-3 py-2 text-sm ${
            draft.sourceMode === 'config'
              ? 'border-rose-500 bg-rose-50 text-rose-700 dark:border-rose-400 dark:bg-rose-950/30 dark:text-rose-200'
              : 'border-gray-200 text-gray-600 dark:border-gray-700 dark:text-gray-300'
          }`}
        >
          Nova execução
        </button>
      </div>

      <details className="rounded-lg bg-gray-50 px-3 py-3 text-xs text-gray-600 dark:bg-gray-800 dark:text-gray-300">
        <summary className="cursor-pointer font-medium">Detalhes técnicos da origem</summary>
        <div className="mt-2 break-all font-mono">{draft.sourceMode === 'current-run' ? currentRunId ?? 'nenhuma execução carregada' : selectedConfigPath ?? 'nenhuma configuração selecionada'}</div>
      </details>

      <FormField label="Estratégias">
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
        <FormField label="Simulações">
          {(id) => (
            <input
              id={id}
              value={draft.simulationsText}
              onChange={(event) => onUpdateDraft('simulationsText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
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
        <FormField label="Método">
          {(id) => (
            <select
              id={id}
              value={draft.method}
              onChange={(event) =>
                onUpdateDraft(
                  'method',
                  event.target.value as 'moving_block_bootstrap' | 'bootstrap' | 'shuffle'
                )
              }
              className="form-input"
            >
              <option value="moving_block_bootstrap">Blocos móveis (recomendado)</option>
              <option value="bootstrap">Bootstrap</option>
              <option value="shuffle">Embaralhamento</option>
            </select>
          )}
        </FormField>
        <FormField label="Tamanho do bloco">
          {(id) => (
            <input
              id={id}
              value={draft.blockSizeText ?? ''}
              onChange={(event) => onUpdateDraft('blockSizeText', event.target.value)}
              placeholder="Automático"
              className="form-input"
            />
          )}
        </FormField>
        <FormField label="Limite de ruína">
          {(id) => (
            <input
              id={id}
              value={draft.ruinThresholdText}
              onChange={(event) => onUpdateDraft('ruinThresholdText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
      </div>

      <Button
        type="button"
        variant="primary"
        onClick={onRun}
        disabled={!canSubmit || isExecuting}
      >
        {isExecuting ? (
          <Loader2 className="h-4 w-4 animate-spin" />
        ) : (
          <Activity className="h-4 w-4" />
        )}
        Executar Monte Carlo
      </Button>
    </div>
  );
}
