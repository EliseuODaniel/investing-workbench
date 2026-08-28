import {
  CalendarDays,
  CheckCircle2,
  Database,
  Fingerprint,
  Settings2,
  ShieldAlert,
} from 'lucide-react';
import { DefinitionTooltip } from './ui/Help';
import { RunConfigSnapshot, RunDataProfile } from '../types/api';

interface RunArtifactsPanelProps {
  runId?: string;
  configSnapshot: RunConfigSnapshot | null;
  dataProfile: RunDataProfile | null;
  isLoading: boolean;
}

export default function RunArtifactsPanel({
  runId,
  configSnapshot,
  dataProfile,
  isLoading,
}: RunArtifactsPanelProps) {
  if (!isLoading && !configSnapshot && !dataProfile) {
    return null;
  }

  const integrity = dataProfile?.artifact_integrity;
  const integrityOk = integrity?.status === 'verified';

  return (
    <div className="card">
      <div className="flex items-center justify-between mb-4">
        <div className="flex items-center">
          <Database className="h-4 w-4 mr-2" />
          <h3 className="text-sm font-semibold text-gray-900 dark:text-gray-100">
            Artefatos da execução
          </h3>
        </div>
        {integrity ? (
          <DefinitionTooltip
            label={
              integrityOk
                ? 'Os arquivos conferem com os hashes gravados ao final da execução.'
                : integrity.status === 'failed'
                  ? 'Ao menos um arquivo foi alterado ou removido depois da execução.'
                  : 'Esta execução antiga não possui recibo de integridade.'
            }
          >
            <span
              className={`inline-flex items-center gap-1 rounded-full px-2 py-1 text-xs font-medium ${
                integrityOk
                  ? 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950 dark:text-emerald-200'
                  : 'bg-amber-100 text-amber-900 dark:bg-amber-950 dark:text-amber-100'
              }`}
              tabIndex={0}
            >
              {integrityOk ? (
                <CheckCircle2 className="h-3.5 w-3.5" />
              ) : (
                <ShieldAlert className="h-3.5 w-3.5" />
              )}
              {integrityOk ? 'Íntegra' : integrity.status === 'failed' ? 'Alterada' : 'Sem recibo'}
            </span>
          </DefinitionTooltip>
        ) : null}
      </div>

      {isLoading ? (
        <div className="text-sm text-gray-500 dark:text-gray-400">
          Carregando artefatos persistidos...
        </div>
      ) : (
        <div className="space-y-4">
          {dataProfile && (
            <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-3">
              <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
                <Fingerprint className="h-3 w-3 mr-1" />
                Perfil da base
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-sm">
                <div>
                  <div className="text-gray-500 dark:text-gray-400">Ativo</div>
                  <div className="font-medium text-gray-900 dark:text-gray-100">
                    {dataProfile.asset}
                  </div>
                </div>
                {dataProfile.calendar ? (
                  <DefinitionTooltip label="Cobertura observada contra o calendário oficial do mercado.">
                    <div className="rounded-lg bg-gray-50 p-2 dark:bg-gray-800" tabIndex={0}>
                      <div className="flex items-center gap-1 text-gray-500 dark:text-gray-400">
                        <CalendarDays className="h-3.5 w-3.5" /> Calendário
                      </div>
                      <div className="font-medium text-gray-900 dark:text-gray-100">
                        {dataProfile.calendar.name} ·{' '}
                        {(dataProfile.calendar.coverage_ratio * 100).toLocaleString('pt-BR', {
                          maximumFractionDigits: 1,
                        })}
                        %
                      </div>
                    </div>
                  </DefinitionTooltip>
                ) : null}
                <div>
                  <div className="text-gray-500 dark:text-gray-400">Linhas</div>
                  <div className="font-medium text-gray-900 dark:text-gray-100">
                    {dataProfile.row_count.toLocaleString('pt-BR')}
                  </div>
                </div>
                <div>
                  <div className="text-gray-500 dark:text-gray-400">Período</div>
                  <div className="font-medium text-gray-900 dark:text-gray-100">
                    {new Date(dataProfile.start_timestamp).toLocaleDateString('pt-BR')} -{' '}
                    {new Date(dataProfile.end_timestamp).toLocaleDateString('pt-BR')}
                  </div>
                </div>
              </div>
              <details className="mt-3 rounded border border-gray-200 px-2 py-1.5 dark:border-gray-700">
                <summary className="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300">Detalhes técnicos</summary>
                <div className="mt-2 space-y-1 break-all font-mono text-xs text-gray-700 dark:text-gray-300">
                  {runId ? <div>ID da execução: {runId}</div> : null}
                  <div>Caminho do cache: {dataProfile.cache_path}</div>
                  <div>Assinatura dos dados: {dataProfile.data_fingerprint}</div>
                </div>
              </details>
            </div>
          )}

          {configSnapshot && (
            <div className="rounded-lg border border-gray-200 dark:border-gray-700 p-3">
              <div className="flex items-center text-xs font-semibold uppercase tracking-wide text-gray-500 dark:text-gray-400 mb-2">
                <Settings2 className="h-3 w-3 mr-1" />
                Configuração resolvida
              </div>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-3 text-sm">
                <div>
                  <div className="text-gray-500 dark:text-gray-400">Capital inicial</div>
                  <div className="font-medium text-gray-900 dark:text-gray-100">
                    R${' '}
                    {configSnapshot.backtest.initial_capital.toLocaleString('pt-BR', {
                      minimumFractionDigits: 2,
                    })}
                  </div>
                </div>
                <div>
                  <div className="text-gray-500 dark:text-gray-400">Estratégias</div>
                  <div className="font-medium text-gray-900 dark:text-gray-100">
                    {configSnapshot.strategies.length}
                  </div>
                </div>
              </div>
              <div className="mt-3 flex flex-wrap gap-1">
                {configSnapshot.strategies.map((strategy) => (
                  <span
                    key={strategy.name}
                    className="px-2 py-1 rounded-full text-xs bg-emerald-100 dark:bg-emerald-900 text-emerald-800 dark:text-emerald-200"
                  >
                    {strategy.name}
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
