import type { ReactNode } from 'react';

export interface WorkspaceHeaderProps {
  /** Small uppercase label above the title (e.g. the product area). */
  eyebrow?: string;
  title: string;
  description?: string;
  icon?: ReactNode;
  /** Right-aligned actions (buttons, refresh, etc). */
  actions?: ReactNode;
}

export default function WorkspaceHeader({
  eyebrow,
  title,
  description,
  icon,
  actions,
}: WorkspaceHeaderProps) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div className="flex items-start gap-3">
        {icon && (
          <div className="rounded-xl bg-gray-100 p-2.5 text-gray-700 dark:bg-gray-700/70 dark:text-gray-100">
            {icon}
          </div>
        )}
        <div>
          {eyebrow && (
            <div className="text-xs font-semibold uppercase tracking-[0.18em] text-gray-500 dark:text-gray-400">
              {eyebrow}
            </div>
          )}
          <h2 className="mt-1 text-xl font-semibold text-gray-900 dark:text-gray-100">{title}</h2>
          {description && (
            <p className="mt-1 max-w-2xl text-sm text-gray-600 dark:text-gray-300">{description}</p>
          )}
        </div>
      </div>
      {actions && <div className="flex items-center gap-2">{actions}</div>}
    </div>
  );
}
