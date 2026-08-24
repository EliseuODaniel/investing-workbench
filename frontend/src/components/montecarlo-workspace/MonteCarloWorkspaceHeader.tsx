import { Dices, RefreshCw } from 'lucide-react';
import Button from '../ui/Button';
import WorkspaceHeader from '../ui/WorkspaceHeader';
import { MonteCarloWorkspaceHeaderProps } from './types';

export default function MonteCarloWorkspaceHeader({
  isLoadingExecutions,
  onRefresh,
}: MonteCarloWorkspaceHeaderProps) {
  return (
    <WorkspaceHeader
      eyebrow="Risco"
      title="Monte Carlo"
      description="Reamostre trades para analisar risco de cauda, probabilidade de perda e estresse de drawdown."
      icon={<Dices className="h-4 w-4" />}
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
