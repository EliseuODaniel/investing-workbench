import {
  Clock3,
  Database,
  FileStack,
  Fingerprint,
  Loader2,
  RotateCcw,
  ShieldCheck,
  Wand2,
} from 'lucide-react';
import { formatDateTime } from '../../lib/utils';
import { DatasetDetailPanelProps } from './types';
import Button from '../ui/Button';

function formatRange(startTimestamp?: string | null, endTimestamp?: string | null) {
  if (!startTimestamp) {
    return 'Sem índice de datas';
  }

  const start = new Date(startTimestamp).toLocaleDateString('pt-BR');
  const end = new Date(endTimestamp || startTimestamp).toLocaleDateString('pt-BR');
  return `${start} - ${end}`;
}

export default function DatasetDetailPanel({
  selectedDataset,
  isLoadingSelectedDataset,
  isRefreshingDataset,
  isUpdatingRefreshPolicy,
  policyEnabled,
  policyIntervalDays,
  policyStartDate,
  policyEndDate,
  onApplyDataset,
  onPolicyEnabledChange,
  onPolicyIntervalDaysChange,
  onPolicyStartDateChange,
  onPolicyEndDateChange,
  onSavePolicy,
  onRefreshNow,
}: DatasetDetailPanelProps) {
  if (isLoadingSelectedDataset) {
    return (
      <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-4 text-sm text-gray-500 dark:text-gray-400">
        Carregando detalhes da base...
      </div>
    );
  }

  if (!selectedDataset) {
    return null;
  }

  return (
    <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-4 space-y-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <div className="text-sm font-semibold text-gray-900 dark:text-gray-100">
            {selectedDataset.name}
          </div>
        </div>
        <Button
          onClick={() =>
            onApplyDataset({
              path: selectedDataset.path,
              name: selectedDataset.name,
            })
          }
          size="sm"
        >
          <Wand2 className="mr-1 h-3 w-3" aria-hidden="true" />
          Usar no backtest
        </Button>
      </div>

      <div className="grid grid-cols-2 gap-3 text-sm">
        <div>
          <div className="text-gray-500 dark:text-gray-400">Categoria</div>
          <div className="font-medium text-gray-900 dark:text-gray-100">
            {selectedDataset.category}
          </div>
        </div>
        <div>
          <div className="text-gray-500 dark:text-gray-400">Última modificação</div>
          <div className="font-medium text-gray-900 dark:text-gray-100">
            {formatDateTime(selectedDataset.last_modified)}
          </div>
        </div>
        <div>
          <div className="text-gray-500 dark:text-gray-400">Período</div>
          <div className="font-medium text-gray-900 dark:text-gray-100">
            {formatRange(selectedDataset.start_timestamp, selectedDataset.end_timestamp)}
          </div>
        </div>
        <div>
          <div className="text-gray-500 dark:text-gray-400">Colunas</div>
          <div className="font-medium text-gray-900 dark:text-gray-100">
            {selectedDataset.columns.length}
          </div>
        </div>
      </div>

      {selectedDataset.validation && (
        <div className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
            <ShieldCheck className="h-3 w-3 mr-1" />
            Validação
          </div>
          <div className="grid grid-cols-2 gap-3 text-xs text-gray-700 dark:text-gray-300">
            <div>Valores ausentes: {selectedDataset.validation.missing_value_count}</div>
            <div>Linhas duplicadas: {selectedDataset.validation.duplicate_index_count}</div>
            <div>Lacunas de datas: {selectedDataset.validation.date_gap_count}</div>
            <div>Anomalias de preço: {selectedDataset.validation.price_anomaly_count}</div>
            <div>
              Colunas OHLC ausentes:{' '}
              {selectedDataset.validation.missing_required_columns.length > 0
                ? selectedDataset.validation.missing_required_columns.join(', ')
                : 'nenhuma'}
            </div>
            <div>
              Atualização:{' '}
              {selectedDataset.validation.supported_refresh ? 'disponível' : 'somente estática'}
            </div>
          </div>
        </div>
      )}

      <details className="rounded-md bg-gray-50 px-3 py-3 dark:bg-gray-800">
        <summary className="cursor-pointer text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400">
          Detalhes técnicos
        </summary>
        <div className="mt-3 space-y-3">
          <div className="font-mono text-xs break-all text-gray-700 dark:text-gray-300">
            Caminho: {selectedDataset.path}
          </div>

      {selectedDataset.provenance && (
        <div className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3">
          <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
            <Database className="h-3 w-3 mr-1" />
            Proveniência
          </div>
          <div className="grid grid-cols-2 gap-3 text-xs text-gray-700 dark:text-gray-300">
            <div>Tipo da fonte: {selectedDataset.provenance.source_kind}</div>
            <div>Gerenciada: {selectedDataset.provenance.managed ? 'sim' : 'não'}</div>
            <div>Estratégia de atualização: {selectedDataset.provenance.refresh_strategy ?? 'nenhuma'}</div>
            <div>
              Política: {selectedDataset.provenance.refresh_policy?.enabled ? 'ativada' : 'desativada'}
            </div>
            <div>
              Importada em:{' '}
              {selectedDataset.provenance.imported_at
                ? formatDateTime(selectedDataset.provenance.imported_at)
                : 'não disponível'}
            </div>
          </div>
          {selectedDataset.provenance.source_path && (
            <div className="mt-2 text-xs font-mono break-all text-gray-600 dark:text-gray-300">
              {selectedDataset.provenance.source_path}
            </div>
          )}
          {selectedDataset.provenance.refresh_policy?.next_refresh_due_at && (
            <div className="mt-2 text-xs text-gray-600 dark:text-gray-300">
              Próxima atualização:{' '}
              {formatDateTime(selectedDataset.provenance.refresh_policy.next_refresh_due_at)}
              {selectedDataset.provenance.refresh_policy.due_now && ' · pendente agora'}
            </div>
          )}
          {selectedDataset.provenance.history.length > 0 && (
            <div className="mt-3 space-y-2">
              {selectedDataset.provenance.history
                .slice()
                .reverse()
                .slice(0, 4)
                .map((entry) => (
                  <div
                    key={`${entry.event_type}-${entry.occurred_at}`}
                    className="rounded border border-gray-200 dark:border-gray-700 px-2 py-2"
                  >
                    <div className="text-xs font-semibold text-gray-700 dark:text-gray-200">
                      {entry.event_type}
                    </div>
                    <div className="text-xs text-gray-500 dark:text-gray-400">
                      {formatDateTime(entry.occurred_at)}
                    </div>
                    {Object.keys(entry.details).length > 0 && (
                      <pre className="mt-1 text-xs whitespace-pre-wrap break-words text-gray-600 dark:text-gray-300">
                        {JSON.stringify(entry.details, null, 2)}
                      </pre>
                    )}
                  </div>
                ))}
            </div>
          )}
        </div>
      )}

      <div className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3">
        <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
          <Fingerprint className="h-3 w-3 mr-1" />
          Assinatura dos dados
        </div>
        <div className="font-mono text-xs break-all text-gray-700 dark:text-gray-300">
          {selectedDataset.data_fingerprint}
        </div>
      </div>

      <div className="rounded-md bg-gray-50 dark:bg-gray-800 px-3 py-3">
        <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
          <FileStack className="h-3 w-3 mr-1" />
          Prévia em JSON
        </div>
        <pre className="text-xs whitespace-pre-wrap break-words text-gray-700 dark:text-gray-300">
          {JSON.stringify(selectedDataset.preview_rows, null, 2)}
        </pre>
      </div>
        </div>
      </details>

      {selectedDataset.validation?.supported_refresh && (
        <div className="rounded-md border border-gray-200 dark:border-gray-700 px-3 py-3 space-y-4">
          <div className="text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400">
            Automação de atualizações
          </div>
          <label className="flex items-center gap-2 text-sm text-gray-700 dark:text-gray-300">
            <input
              type="checkbox"
              checked={policyEnabled}
              onChange={(event) => onPolicyEnabledChange(event.target.checked)}
            />
            Ativar verificações programadas
          </label>
          <div className="grid grid-cols-2 gap-3">
            <input
              value={policyIntervalDays}
              onChange={(event) => onPolicyIntervalDaysChange(event.target.value)}
              placeholder="Intervalo em dias"
              className="w-full rounded-lg border border-gray-200 dark:border-gray-700 bg-white dark:bg-gray-800 px-3 py-2 text-sm"
            />
            <input
              value={policyStartDate}
              onChange={(event) => onPolicyStartDateChange(event.target.value)}
              placeholder="Data inicial"
              className="w-full rounded-lg border border-gray-200 dark:border-gray-700 bg-white dark:bg-gray-800 px-3 py-2 text-sm"
            />
            <input
              value={policyEndDate}
              onChange={(event) => onPolicyEndDateChange(event.target.value)}
              placeholder="Data final opcional"
              className="w-full rounded-lg border border-gray-200 dark:border-gray-700 bg-white dark:bg-gray-800 px-3 py-2 text-sm col-span-2"
            />
          </div>
          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              onClick={onSavePolicy}
              disabled={isUpdatingRefreshPolicy}
              className="inline-flex items-center rounded-lg bg-slate-700 px-3 py-2 text-xs font-medium text-white hover:bg-slate-800 disabled:opacity-50"
            >
              {isUpdatingRefreshPolicy ? (
                <Loader2 className="h-3 w-3 mr-1 animate-spin" />
              ) : (
                <Clock3 className="h-3 w-3 mr-1" />
              )}
              Salvar política
            </button>
            <button
              type="button"
              onClick={onRefreshNow}
              disabled={isRefreshingDataset}
              className="inline-flex items-center rounded-lg bg-cyan-600 px-3 py-2 text-xs font-medium text-white hover:bg-cyan-700 disabled:opacity-50"
            >
              {isRefreshingDataset ? (
                <Loader2 className="h-3 w-3 mr-1 animate-spin" />
              ) : (
                <RotateCcw className="h-3 w-3 mr-1" />
              )}
              Atualizar agora
            </button>
          </div>
        </div>
      )}

      {selectedDataset.validation_warnings.length > 0 && (
        <div className="rounded-md bg-amber-50 dark:bg-amber-950/30 px-3 py-3 text-xs text-amber-800 dark:text-amber-200">
          {selectedDataset.validation_warnings.join(' | ')}
        </div>
      )}
    </div>
  );
}
