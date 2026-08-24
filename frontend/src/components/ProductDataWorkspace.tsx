import { useCallback, useEffect, useState } from 'react';
import { DatabaseZap } from 'lucide-react';
import InvestmentProductDataPlanPanel from './investments/InvestmentProductDataPlanPanel';
import EmptyState from './ui/EmptyState';
import ErrorState from './ui/ErrorState';
import LoadingState from './ui/LoadingState';
import WorkspaceHeader from './ui/WorkspaceHeader';
import { apiClient } from '../lib/api';
import type { InvestmentCatalogPayload } from '../types/api';

interface ProductDataWorkspaceProps {
  onError?: (message: string | null) => void;
}

export default function ProductDataWorkspace({ onError }: ProductDataWorkspaceProps) {
  const [plan, setPlan] = useState<InvestmentCatalogPayload['product_data_plan']>();
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadPlan = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      const catalog = await apiClient.getInvestmentCatalog();
      setPlan(catalog.product_data_plan);
    } catch {
      const message = 'Não foi possível carregar a administração de dados.';
      setError(message);
      onError?.(message);
    } finally {
      setIsLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    void loadPlan();
  }, [loadPlan]);

  const header = (
    <WorkspaceHeader
      eyebrow="Administração"
      title="Dados de produtos"
      description="Acompanhe fontes, cobertura e atualizações sem expor controles operacionais no fluxo principal de Investimentos."
      icon={<DatabaseZap className="h-5 w-5" />}
    />
  );

  if (isLoading) {
    return <div className="space-y-6">{header}<LoadingState message="Carregando fontes de dados..." /></div>;
  }

  if (error) {
    return <div className="space-y-6">{header}<ErrorState message={error} onRetry={() => void loadPlan()} /></div>;
  }

  if (!plan) {
    return (
      <div className="space-y-6">
        {header}
        <EmptyState
          icon={<DatabaseZap className="h-10 w-10" />}
          title="Plano de dados indisponível"
          description="O catálogo não retornou informações sobre fontes e cobertura."
        />
      </div>
    );
  }

  return <div className="space-y-6">{header}<InvestmentProductDataPlanPanel plan={plan} onRefreshComplete={loadPlan} /></div>;
}
