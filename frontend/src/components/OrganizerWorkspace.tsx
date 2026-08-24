import { useEffect, useState } from 'react';
import { Wallet } from 'lucide-react';
import InvestmentOrganizerParityPanel from './investments/InvestmentOrganizerParityPanel';
import WorkspaceHeader from './ui/WorkspaceHeader';
import EmptyState from './ui/EmptyState';
import LoadingState from './ui/LoadingState';
import ErrorState from './ui/ErrorState';
import { apiClient } from '../lib/api';
import type { InvestmentCatalogPayload } from '../types/api';

interface OrganizerWorkspaceProps {
  parity?: InvestmentCatalogPayload['investor_easy_parity'];
  onError?: (message: string | null) => void;
}

export default function OrganizerWorkspace({ parity: parityProp, onError }: OrganizerWorkspaceProps) {
  const [parity, setParity] = useState<InvestmentCatalogPayload['investor_easy_parity'] | undefined>(
    parityProp
  );
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (parityProp !== undefined) {
      setParity(parityProp);
      return;
    }
    let cancelled = false;
    async function load() {
      setIsLoading(true);
      setError(null);
      try {
        const catalog = await apiClient.getInvestmentCatalog();
        if (!cancelled) {
          setParity(catalog.investor_easy_parity);
        }
      } catch (err: any) {
        const message =
          err?.response?.data?.detail || 'Não foi possível carregar o organizador pessoal.';
        if (!cancelled) {
          setError(message);
          onError?.(message);
        }
      } finally {
        if (!cancelled) {
          setIsLoading(false);
        }
      }
    }
    void load();
    return () => {
      cancelled = true;
    };
  }, [parityProp, onError]);

  if (isLoading) {
    return (
      <div className="space-y-6">
        <WorkspaceHeader
          eyebrow="Pessoal"
          title="Organizador pessoal"
          description="Metas, carteira manual e calculadoras — fora do fluxo de comparação."
          icon={<Wallet className="h-5 w-5" />}
        />
        <LoadingState message="Carregando organizador pessoal..." />
      </div>
    );
  }

  if (error && !parity) {
    return (
      <div className="space-y-6">
        <WorkspaceHeader
          eyebrow="Pessoal"
          title="Organizador pessoal"
          description="Metas, carteira manual e calculadoras — fora do fluxo de comparação."
          icon={<Wallet className="h-5 w-5" />}
        />
        <ErrorState message={error} />
      </div>
    );
  }

  if (!parity) {
    return (
      <div className="space-y-6">
        <WorkspaceHeader
          eyebrow="Pessoal"
          title="Organizador pessoal"
          description="Metas, carteira manual e calculadoras — fora do fluxo de comparação."
          icon={<Wallet className="h-5 w-5" />}
        />
        <EmptyState
          icon={<Wallet className="h-10 w-10" />}
          title="Organizador pessoal"
          description="Nenhum dado de organizador disponível no momento. O catálogo ainda não retornou as informações de metas e carteira manual."
        />
      </div>
    );
  }

  return (
    <div className="space-y-6">
      <WorkspaceHeader
        eyebrow="Pessoal"
        title="Organizador pessoal"
        description="Metas, carteira manual e calculadoras — fora do fluxo de comparação."
        icon={<Wallet className="h-5 w-5" />}
      />
      <InvestmentOrganizerParityPanel parity={parity} />
    </div>
  );
}
