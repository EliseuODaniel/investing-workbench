import { CalendarRange, RefreshCw } from 'lucide-react';
import Button from '../ui/Button';
import WorkspaceHeader from '../ui/WorkspaceHeader';
import { WalkForwardWorkspaceHeaderProps } from './types';

export default function WalkForwardWorkspaceHeader({
  isLoadingExecutions,
  onRefresh,
}: WalkForwardWorkspaceHeaderProps) {
  return (
    <WorkspaceHeader
      eyebrow="Validação"
      title="Walk-Forward"
      description="Teste a robustez fora da amostra em janelas móveis de treino e teste."
      icon={<CalendarRange className="h-4 w-4" />}
      actions={
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={onRefresh}
          disabled={isLoadingExecutions}
        >
          <RefreshCw className="h-3 w-3" />
          Atualizar
        </Button>
      }
    />
  );
}
