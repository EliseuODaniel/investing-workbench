import type { ReactNode } from 'react';
import Card from './Card';

export interface EmptyStateProps {
  icon?: ReactNode;
  title: string;
  description?: string;
  action?: ReactNode;
}

export default function EmptyState({ icon, title, description, action }: EmptyStateProps) {
  return (
    <Card className="border-dashed">
      <div className="flex flex-col items-center gap-3 py-8 text-center">
        {icon && <div className="text-gray-400 dark:text-gray-500">{icon}</div>}
        <h3 className="text-base font-semibold text-gray-900 dark:text-gray-100">{title}</h3>
        {description && (
          <p className="max-w-md text-sm text-gray-600 dark:text-gray-300">{description}</p>
        )}
        {action && <div className="mt-2">{action}</div>}
      </div>
    </Card>
  );
}
