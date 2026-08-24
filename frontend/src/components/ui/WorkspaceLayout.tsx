import type { ReactNode } from 'react';
import Card from './Card';

export interface WorkspaceLayoutProps {
  header: ReactNode;
  form: ReactNode;
  jobs: ReactNode;
  summary?: ReactNode;
  isLoading?: boolean;
}

function isEmptyNode(node: ReactNode): boolean {
  return node === null || node === undefined || node === false;
}

export default function WorkspaceLayout({
  header,
  form,
  jobs,
  summary,
  isLoading,
}: WorkspaceLayoutProps) {
  const hasJobs = !isEmptyNode(jobs);
  const hasSummary = !isEmptyNode(summary);

  return (
    <Card>
      <div className="mb-6">{header}</div>

      {isLoading ? (
        <div className="flex items-center justify-center py-12" role="status" aria-live="polite">
          <div className="h-8 w-8 animate-spin rounded-full border-b-2 border-primary-600" aria-hidden="true" />
          <span className="ml-3 text-sm text-gray-500 dark:text-gray-400">Carregando...</span>
        </div>
      ) : (
        <>
          <div className={`grid gap-6 ${hasJobs ? 'grid-cols-1 xl:grid-cols-2' : 'grid-cols-1'}`}>
            <div>{form}</div>
            {hasJobs ? <div className="space-y-4">{jobs}</div> : null}
          </div>

          {hasSummary ? <div className="mt-6">{summary}</div> : null}
        </>
      )}
    </Card>
  );
}
