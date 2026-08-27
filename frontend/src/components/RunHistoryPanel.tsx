import { useEffect, useMemo, useState } from 'react';
import {
  flexRender,
  getCoreRowModel,
  useReactTable,
  type ColumnDef,
} from '@tanstack/react-table';
import { History, RefreshCw, Search } from 'lucide-react';
import type { RunSummary } from '../types/api';
import Button from './ui/Button';

interface RunHistoryPanelProps {
  runs: RunSummary[];
  isLoading: boolean;
  onRefresh: () => void;
  onLoadRun: (runId: string) => void;
  selectedRunIds: string[];
  onToggleCompare: (runId: string) => void;
}

function getConfigFileName(configPath: string): string {
  if (!configPath) return 'Sem configuração';
  const parts = configPath.split(/[/\\]/);
  return parts[parts.length - 1] || configPath;
}

function TechnicalDetails({ run }: { run: RunSummary }) {
  return (
    <details className="mt-2 text-xs text-gray-500 dark:text-gray-400">
      <summary className="cursor-pointer rounded py-1 font-medium hover:text-gray-800 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:hover:text-gray-100">
        Identificação técnica
      </summary>
      <dl className="mt-2 space-y-1 break-all font-mono text-[11px]">
        <div><dt className="inline font-sans font-medium">Execução: </dt><dd className="inline">{run.run_id}</dd></div>
        <div><dt className="inline font-sans font-medium">Dados: </dt><dd className="inline">{run.data_fingerprint}</dd></div>
        <div><dt className="inline font-sans font-medium">Configuração: </dt><dd className="inline">{run.config_path}</dd></div>
      </dl>
    </details>
  );
}

function QualityBadge({ run }: { run: RunSummary }) {
  return run.run_quality?.status === 'legacy_invalid' ? (
    <span className="inline-flex rounded-full bg-amber-100 px-2 py-1 text-xs font-semibold text-amber-900 dark:bg-amber-900/40 dark:text-amber-100">
      Legado inválido
    </span>
  ) : (
    <span className="inline-flex rounded-full bg-emerald-100 px-2 py-1 text-xs font-semibold text-emerald-900 dark:bg-emerald-900/40 dark:text-emerald-100">
      Válido
    </span>
  );
}

export default function RunHistoryPanel({
  runs,
  isLoading,
  onRefresh,
  onLoadRun,
  selectedRunIds,
  onToggleCompare,
}: RunHistoryPanelProps) {
  const [search, setSearch] = useState('');
  const [visibleCount, setVisibleCount] = useState(12);

  const filteredRuns = useMemo(() => {
    const term = search.trim().toLocaleLowerCase('pt-BR');
    if (!term) return runs;
    return runs.filter((run) =>
      `${run.run_id} ${run.config_path} ${run.strategy_names.join(' ')}`
        .toLocaleLowerCase('pt-BR')
        .includes(term)
    );
  }, [runs, search]);

  useEffect(() => setVisibleCount(12), [search]);

  const visibleRuns = filteredRuns.slice(0, visibleCount);
  const columns = useMemo<ColumnDef<RunSummary>[]>(
    () => [
      {
        id: 'compare',
        header: 'Comparar',
        cell: ({ row }) => {
          const run = row.original;
          const invalid = run.run_quality?.status === 'legacy_invalid';
          return (
            <input
              type="checkbox"
              className="h-5 w-5 rounded border-gray-300 text-primary-600 focus:ring-primary-500"
              aria-label={`Comparar ${getConfigFileName(run.config_path)}`}
              checked={selectedRunIds.includes(run.run_id)}
              disabled={invalid}
              title={invalid ? 'Comparação indisponível para execução legada inválida' : undefined}
              onChange={() => onToggleCompare(run.run_id)}
            />
          );
        },
      },
      {
        id: 'study',
        header: 'Estudo',
        cell: ({ row }) => (
          <div className="min-w-56">
            <button
              type="button"
              onClick={() => onLoadRun(row.original.run_id)}
              className="text-left text-sm font-semibold text-gray-950 underline-offset-4 hover:underline focus-visible:rounded focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-white"
            >
              {getConfigFileName(row.original.config_path)}
            </button>
            <div className="mt-1 text-xs text-gray-500 dark:text-gray-400">
              {new Date(row.original.created_at).toLocaleString('pt-BR')}
            </div>
            <TechnicalDetails run={row.original} />
          </div>
        ),
      },
      {
        id: 'strategies',
        header: 'Estratégias',
        cell: ({ row }) => (
          <div className="flex max-w-sm flex-wrap gap-1">
            {row.original.strategy_names.slice(0, 3).map((strategy) => (
              <span key={strategy} className="rounded-full bg-blue-100 px-2 py-1 text-xs text-blue-900 dark:bg-blue-900/50 dark:text-blue-100">
                {strategy}
              </span>
            ))}
            {row.original.strategy_names.length > 3 ? (
              <span className="rounded-full bg-gray-100 px-2 py-1 text-xs text-gray-700 dark:bg-gray-700 dark:text-gray-200">
                +{row.original.strategy_names.length - 3}
              </span>
            ) : null}
          </div>
        ),
      },
      {
        id: 'quality',
        header: 'Qualidade',
        cell: ({ row }) => <QualityBadge run={row.original} />,
      },
      {
        id: 'action',
        header: '',
        cell: ({ row }) => (
          <Button variant="outline" size="sm" onClick={() => onLoadRun(row.original.run_id)}>
            Abrir
          </Button>
        ),
      },
    ],
    [onLoadRun, onToggleCompare, selectedRunIds]
  );
  const table = useReactTable({ data: visibleRuns, columns, getCoreRowModel: getCoreRowModel() });

  return (
    <section className="card mt-6" aria-labelledby="run-history-title">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex items-center gap-2">
            <History className="h-4 w-4" aria-hidden="true" />
            <h3 id="run-history-title" className="text-base font-semibold text-gray-950 dark:text-white">
              Resultados recentes
            </h3>
          </div>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            Abra uma execução ou marque até duas para comparar.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={onRefresh} disabled={isLoading}>
          <RefreshCw className={`h-4 w-4 ${isLoading ? 'animate-spin' : ''}`} aria-hidden="true" />
          Atualizar
        </Button>
      </div>

      {runs.length > 0 ? (
        <label className="relative mt-5 block max-w-xl">
          <span className="sr-only">Buscar no histórico</span>
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-gray-400" aria-hidden="true" />
          <input
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Buscar configuração, execução ou estratégia"
            className="form-input pl-9"
          />
        </label>
      ) : null}

      {runs.length === 0 ? (
        <p className="mt-5 rounded-xl border border-dashed border-gray-300 p-5 text-sm text-gray-600 dark:border-gray-700 dark:text-gray-300">
          Nenhum resultado salvo ainda. Inicie uma simulação para criar o primeiro.
        </p>
      ) : filteredRuns.length === 0 ? (
        <p className="mt-5 text-sm text-gray-600 dark:text-gray-300" role="status">
          Nenhum resultado encontrado para “{search}”.
        </p>
      ) : (
        <>
          <div className="mt-5 hidden overflow-x-auto rounded-xl border border-gray-200 md:block dark:border-gray-700">
            <table className="min-w-full divide-y divide-gray-200 dark:divide-gray-700">
              <thead className="bg-gray-50 dark:bg-gray-900/60">
                {table.getHeaderGroups().map((headerGroup) => (
                  <tr key={headerGroup.id}>
                    {headerGroup.headers.map((header) => (
                      <th key={header.id} scope="col" className="px-4 py-3 text-left text-xs font-semibold uppercase tracking-wide text-gray-600 dark:text-gray-300">
                        {header.isPlaceholder ? null : flexRender(header.column.columnDef.header, header.getContext())}
                      </th>
                    ))}
                  </tr>
                ))}
              </thead>
              <tbody className="divide-y divide-gray-200 bg-white dark:divide-gray-700 dark:bg-gray-800">
                {table.getRowModel().rows.map((row) => (
                  <tr key={row.id} className="align-top hover:bg-gray-50 dark:hover:bg-gray-900/40">
                    {row.getVisibleCells().map((cell) => (
                      <td key={cell.id} className="px-4 py-4 text-sm text-gray-700 dark:text-gray-200">
                        {flexRender(cell.column.columnDef.cell, cell.getContext())}
                      </td>
                    ))}
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          <div className="mt-5 space-y-3 md:hidden">
            {visibleRuns.map((run) => {
              const invalid = run.run_quality?.status === 'legacy_invalid';
              return (
                <article key={run.run_id} className="rounded-xl border border-gray-200 p-4 dark:border-gray-700">
                  <div className="flex items-start justify-between gap-3">
                    <div>
                      <h4 className="font-semibold text-gray-950 dark:text-white">{getConfigFileName(run.config_path)}</h4>
                      <p className="mt-1 text-xs text-gray-500 dark:text-gray-400">{new Date(run.created_at).toLocaleString('pt-BR')}</p>
                    </div>
                    <QualityBadge run={run} />
                  </div>
                  <p className="mt-3 text-sm text-gray-600 dark:text-gray-300">{run.strategy_names.join(' · ')}</p>
                  {invalid && run.run_quality?.message ? (
                    <p className="mt-3 rounded-lg bg-amber-50 p-3 text-xs text-amber-900 dark:bg-amber-950/30 dark:text-amber-100">{run.run_quality.message}</p>
                  ) : null}
                  <TechnicalDetails run={run} />
                  <div className="mt-4 flex gap-2">
                    <Button className="flex-1" variant="outline" size="sm" onClick={() => onLoadRun(run.run_id)}>Abrir</Button>
                    {!invalid ? (
                      <Button className="flex-1" variant={selectedRunIds.includes(run.run_id) ? 'success' : 'secondary'} size="sm" onClick={() => onToggleCompare(run.run_id)}>
                        {selectedRunIds.includes(run.run_id) ? 'Selecionado' : 'Comparar'}
                      </Button>
                    ) : null}
                  </div>
                  {invalid ? <p className="mt-3 text-xs text-amber-800 dark:text-amber-200">Comparação desativada para execuções legadas invalidadas.</p> : null}
                </article>
              );
            })}
          </div>

          {filteredRuns.length > visibleCount ? (
            <Button variant="secondary" size="sm" onClick={() => setVisibleCount((count) => count + 12)} className="mt-4 w-full">
              Ver mais ({filteredRuns.length - visibleCount} restantes)
            </Button>
          ) : null}
          <p className="mt-4 text-center text-xs text-gray-500 dark:text-gray-400" aria-live="polite">
            Mostrando {visibleRuns.length} de {filteredRuns.length} {filteredRuns.length === 1 ? 'resultado' : 'resultados'}
          </p>
        </>
      )}
    </section>
  );
}
