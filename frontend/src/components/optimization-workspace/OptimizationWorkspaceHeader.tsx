import { BrainCircuit, RefreshCw } from 'lucide-react';
import Button from '../ui/Button';
import WorkspaceHeader from '../ui/WorkspaceHeader';
import { OptimizationWorkspaceHeaderProps } from './types';

export default function OptimizationWorkspaceHeader({
  isLoadingOptimizations,
  onRefresh,
}: OptimizationWorkspaceHeaderProps) {
  return (
    <WorkspaceHeader
      eyebrow="Pesquisa"
      title="Otimização"
      description="Visualize e execute buscas de parâmetros sobre backtests persistidos."
      icon={<BrainCircuit className="h-4 w-4" />}
      actions={
        <Button
          type="button"
          variant="secondary"
          size="sm"
          onClick={onRefresh}
          disabled={isLoadingOptimizations}
        >
          <RefreshCw className="h-3 w-3" />
          Atualizar
        </Button>
      }
    />
  );
}
