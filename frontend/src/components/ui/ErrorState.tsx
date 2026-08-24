import { AlertCircle } from 'lucide-react';
import Card from './Card';
import Button from './Button';

export interface ErrorStateProps {
  title?: string;
  message: string;
  onRetry?: () => void;
  retryLabel?: string;
}

export default function ErrorState({
  title = 'Algo deu errado',
  message,
  onRetry,
  retryLabel = 'Tentar novamente',
}: ErrorStateProps) {
  return (
    <Card className="border-danger-200 bg-danger-50 dark:border-danger-800 dark:bg-danger-800/10">
      <div role="alert" className="flex items-start gap-3">
        <AlertCircle
          className="mt-0.5 h-5 w-5 shrink-0 text-danger-600 dark:text-danger-400"
          aria-hidden="true"
        />
        <div className="flex-1">
          <h3 className="font-medium text-danger-800 dark:text-danger-200">{title}</h3>
          <p className="mt-1 text-sm text-danger-600 dark:text-danger-300">{message}</p>
          {onRetry && (
            <Button variant="danger" size="sm" className="mt-3" onClick={onRetry}>
              {retryLabel}
            </Button>
          )}
        </div>
      </div>
    </Card>
  );
}
