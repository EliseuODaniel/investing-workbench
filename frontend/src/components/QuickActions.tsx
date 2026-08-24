import { Copy, Download, FileSpreadsheet, FileText, Image, Save, Share } from 'lucide-react';
import Button from './ui/Button';

interface QuickActionsProps {
  strategies: string[];
  onDownloadCSV: (strategy: string) => void;
  onDownloadPNG: () => void;
  onDownloadHTML: () => void;
  onSaveProject: () => void;
  onShareResults: () => void;
  onCopySummary: () => void;
  onCopyLink: () => void;
}

export default function QuickActions({
  strategies,
  onDownloadCSV,
  onDownloadPNG,
  onDownloadHTML,
  onSaveProject,
  onShareResults,
  onCopySummary,
  onCopyLink,
}: QuickActionsProps) {
  return (
    <section className="card" aria-labelledby="quick-actions-title">
      <h3 id="quick-actions-title" className="mb-4 flex items-center text-sm font-semibold text-gray-900 dark:text-gray-100">
        <Share className="mr-2 h-4 w-4" aria-hidden="true" />
        Ações rápidas
      </h3>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-4">
        <details className="relative rounded-lg border border-gray-300 bg-white dark:border-gray-600 dark:bg-gray-900">
          <summary className="flex cursor-pointer list-none items-center justify-center rounded-lg px-4 py-2 text-sm font-medium text-gray-800 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-blue-500 dark:text-gray-100">
            <Download className="mr-2 h-4 w-4" aria-hidden="true" />
            Exportar
          </summary>
          <div className="absolute z-20 mt-2 min-w-full rounded-lg border border-gray-200 bg-white p-2 shadow-lg dark:border-gray-700 dark:bg-gray-800">
            <div className="border-b border-gray-100 px-3 py-2 text-xs font-medium text-gray-500 dark:border-gray-700 dark:text-gray-400">
              Dados por estratégia
            </div>
            {strategies.map((strategy) => (
              <button key={strategy} type="button" onClick={() => onDownloadCSV(strategy)} className="flex w-full items-center rounded px-3 py-2 text-left text-sm hover:bg-gray-100 dark:hover:bg-gray-700">
                <FileSpreadsheet className="mr-2 h-4 w-4" aria-hidden="true" />
                CSV — {strategy}
              </button>
            ))}
            <button type="button" onClick={onDownloadPNG} className="flex w-full items-center rounded px-3 py-2 text-left text-sm hover:bg-gray-100 dark:hover:bg-gray-700">
              <Image className="mr-2 h-4 w-4" aria-hidden="true" />
              Gráfico em PNG
            </button>
            <button type="button" onClick={onDownloadHTML} className="flex w-full items-center rounded px-3 py-2 text-left text-sm hover:bg-gray-100 dark:hover:bg-gray-700">
              <FileText className="mr-2 h-4 w-4" aria-hidden="true" />
              Relatório em HTML
            </button>
          </div>
        </details>

        <Button variant="secondary" onClick={onCopySummary}><Copy className="mr-2 h-4 w-4" aria-hidden="true" />Copiar resumo</Button>
        <Button variant="secondary" onClick={onShareResults}><Share className="mr-2 h-4 w-4" aria-hidden="true" />Compartilhar link</Button>
        <Button variant="secondary" onClick={onSaveProject}><Save className="mr-2 h-4 w-4" aria-hidden="true" />Salvar projeto</Button>
        <Button variant="ghost" onClick={onCopyLink}><Copy className="mr-2 h-4 w-4" aria-hidden="true" />Copiar endereço</Button>
      </div>
    </section>
  );
}
