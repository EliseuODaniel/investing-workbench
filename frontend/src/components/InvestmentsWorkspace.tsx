import { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import Button from './ui/Button';
import { HelpTrigger } from './ui/Help';
import JourneyStepper from './ui/JourneyStepper';
import PageHeader from './ui/PageHeader';
import InvestmentResultsPanel from './investments/InvestmentResultsPanel';
import InvestmentSetupStartTab from './investments/InvestmentSetupStartTab';
import InvestmentSetupScenarioTab from './investments/InvestmentSetupScenarioTab';
import InvestmentSetupReviewTab from './investments/InvestmentSetupReviewTab';
import InvestmentSetupNavigation, {
  type InvestmentSetupStep,
} from './investments/InvestmentSetupNavigation';
import { useInvestmentsComparison } from '../hooks/useInvestmentsComparison';
import type { InvestmentInstrumentPayload, InvestmentPresetPayload } from '../types/api';

interface InvestmentsWorkspaceProps {
  onError: (message: string | null) => void;
}

type InvestmentsEntryMode = 'guided' | 'manual';
type InvestmentsWorkspaceTab = 'setup' | 'results';

function compareStringArrays(left: string[] | null | undefined, right: string[] | null | undefined) {
  const normalizedLeft = [...(left ?? [])].sort();
  const normalizedRight = [...(right ?? [])].sort();
  if (normalizedLeft.length !== normalizedRight.length) {
    return false;
  }
  return normalizedLeft.every((value, index) => value === normalizedRight[index]);
}

function presetFamily(
  preset: InvestmentPresetPayload,
  instrumentLookup: Map<string, InvestmentInstrumentPayload>
): { label: string; description: string } {
  if (preset.preset_id.startsWith('fixed_income_')) {
    return {
      label: 'Renda fixa guiada',
      description: 'Estudos com CDI, duration, Tesouro Direto e juros reais.',
    };
  }

  const hasGuidedPortfolio = preset.asset_ids.some(
    (assetId) => instrumentLookup.get(assetId)?.source_kind === 'model_portfolio'
  );
  if (hasGuidedPortfolio) {
    return {
      label: 'Carteiras guiadas',
      description: 'Simulações prontas inspiradas em vídeos e alocações-modelo.',
    };
  }

  if (preset.preset_id === 'global_b3') {
    return {
      label: 'Exterior e diversificação',
      description: 'Comparações para quem quer sair do Brasil sem abrir conta fora.',
    };
  }

  if (
    preset.preset_id === 'income_focus' ||
    preset.preset_id === 'pre_retirement' ||
    preset.preset_id === 'real_return'
  ) {
    return {
      label: 'Renda, proteção e aposentadoria',
      description: 'Estudos voltados para renda, inflação e preservação do patrimônio.',
    };
  }

  return {
    label: 'Começo e comparações amplas',
    description: 'Presets para aprender as grandes famílias de investimento sem complicação.',
  };
}

export default function InvestmentsWorkspace({ onError }: InvestmentsWorkspaceProps) {
  const [searchParams, setSearchParams] = useSearchParams();
  const {
    catalog,
    comparison,
    request,
    selectedPreset,
    selectedPresetId,
    isLoadingCatalog,
    isComparing,
    isCustomPortfolioEnabled,
    customPortfolioName,
    customPortfolioDescription,
    customPortfolioWeights,
    customPortfolioAssets,
    savedPortfolios,
    applyPreset,
    updateRequest,
    toggleAsset,
    toggleBenchmark,
    setIsCustomPortfolioEnabled,
    setCustomPortfolioName,
    setCustomPortfolioDescription,
    updateCustomPortfolioWeight,
    saveCurrentCustomPortfolio,
    applySavedPortfolio,
    deleteSavedPortfolio,
    compare,
  } = useInvestmentsComparison(onError);
  const [chartMode, setChartMode] = useState<'nominal' | 'real'>('nominal');
  const [entryMode, setEntryMode] = useState<InvestmentsEntryMode>('guided');
  const [isAssetEditorExpanded, setIsAssetEditorExpanded] = useState(false);
  const [workspaceTab, setWorkspaceTab] = useState<InvestmentsWorkspaceTab>(
    searchParams.get('visao') === 'resultado' || comparison ? 'results' : 'setup'
  );
  const requestedStep = searchParams.get('etapa');
  const [setupTab, setSetupTab] = useState<InvestmentSetupStep>(
    requestedStep === 'cenario' ? 'scenario' : requestedStep === 'revisao' ? 'review' : 'start'
  );

  const changeSetupStep = (step: InvestmentSetupStep) => {
    setSetupTab(step);
    setWorkspaceTab('setup');
    setSearchParams({ etapa: step === 'scenario' ? 'cenario' : step === 'review' ? 'revisao' : 'escolha' });
  };

  const changeWorkspaceTab = (tab: InvestmentsWorkspaceTab) => {
    setWorkspaceTab(tab);
    if (tab === 'results') {
      setSearchParams({ visao: 'resultado' });
    } else {
      setSearchParams({ etapa: setupTab === 'scenario' ? 'cenario' : setupTab === 'review' ? 'revisao' : 'escolha' });
    }
  };

  const instrumentsByCategory = useMemo(() => {
    if (!catalog) {
      return [];
    }
    return catalog.categories.map((category) => ({
      ...category,
      instruments: catalog.instruments.filter((item) => item.category_id === category.category_id),
    }));
  }, [catalog]);


  const selectedGuidedPortfolios = useMemo(() => {
    if (!catalog) {
      return [];
    }
    const selectedIds = new Set(request.asset_ids ?? []);
    return catalog.instruments.filter(
      (instrument) =>
        selectedIds.has(instrument.instrument_id) && instrument.source_kind === 'model_portfolio'
    );
  }, [catalog, request.asset_ids]);

  const instrumentLookup = useMemo(() => {
    return new Map(
      (catalog?.instruments ?? []).map((instrument) => [instrument.instrument_id, instrument])
    );
  }, [catalog]);
  const selectedAssets = useMemo(() => {
    if (!catalog) {
      return [];
    }
    const selectedIds = new Set(request.asset_ids ?? []);
    return catalog.instruments.filter((instrument) => selectedIds.has(instrument.instrument_id));
  }, [catalog, request.asset_ids]);
  const selectedBenchmarkOptions = useMemo(() => {
    if (!catalog) {
      return [];
    }
    const selectedIds = new Set(request.benchmark_ids ?? []);
    return catalog.benchmark_options.filter((benchmark) => selectedIds.has(benchmark.benchmark_id));
  }, [catalog, request.benchmark_ids]);
  const presetGroups = useMemo(() => {
    if (!catalog) {
      return [];
    }

    const groups = new Map<
      string,
      { label: string; description: string; presets: InvestmentPresetPayload[] }
    >();

    for (const preset of catalog.presets) {
      const family = presetFamily(preset, instrumentLookup);
      const current = groups.get(family.label);
      if (current) {
        current.presets.push(preset);
        continue;
      }
      groups.set(family.label, {
        label: family.label,
        description: family.description,
        presets: [preset],
      });
    }

    return Array.from(groups.values());
  }, [catalog, instrumentLookup]);

  const investedTotal = useMemo(() => {
    const endDate = request.end_date || comparison?.request.end_date;
    const startDate = request.start_date || comparison?.request.start_date;
    if (!startDate) {
      return request.initial_capital ?? 0;
    }
    const start = new Date(startDate);
    const end = new Date(endDate || new Date().toISOString().slice(0, 10));
    const months =
      Math.max(
        0,
        (end.getFullYear() - start.getFullYear()) * 12 + (end.getMonth() - start.getMonth())
      ) || 0;
    return (request.initial_capital ?? 0) + months * (request.monthly_contribution ?? 0);
  }, [
    comparison?.request.end_date,
    comparison?.request.start_date,
    request.end_date,
    request.initial_capital,
    request.monthly_contribution,
    request.start_date,
  ]);

  const customPortfolioPreview = useMemo(() => {
    const activeComponents = customPortfolioAssets.filter(
      (asset) => (customPortfolioWeights[asset.instrument_id] ?? 0) > 0
    );
    const totalWeight = activeComponents.reduce(
      (sum, asset) => sum + (customPortfolioWeights[asset.instrument_id] ?? 0),
      0
    );
    return {
      activeCount: activeComponents.length,
      totalWeight,
    };
  }, [customPortfolioAssets, customPortfolioWeights]);

  const isAssetEditorVisible = entryMode === 'manual' || isAssetEditorExpanded;
  const presetCustomized = useMemo(() => {
    if (!selectedPreset) {
      return false;
    }

    const benchmarkMatchesPreset =
      selectedPreset.default_benchmark_ids === undefined ||
      selectedPreset.default_benchmark_ids === null ||
      compareStringArrays(request.benchmark_ids ?? [], selectedPreset.default_benchmark_ids);

    return !(
      compareStringArrays(request.asset_ids ?? [], selectedPreset.asset_ids) &&
      benchmarkMatchesPreset &&
      (selectedPreset.default_start_date === undefined ||
        request.start_date === selectedPreset.default_start_date) &&
      (selectedPreset.default_end_date === undefined ||
        (request.end_date ?? '') === (selectedPreset.default_end_date ?? ''))
    );
  }, [
    request.asset_ids,
    request.benchmark_ids,
    request.end_date,
    request.start_date,
    selectedPreset,
  ]);
  const hasFixedIncomeSelection = useMemo(() => {
    if (!catalog) {
      return false;
    }
    const selectedIds = new Set(request.asset_ids ?? []);
    return catalog.instruments.some(
      (instrument) =>
        selectedIds.has(instrument.instrument_id) &&
        (instrument.source_kind === 'fixed_income_index' ||
          instrument.source_kind === 'tesouro_direct_strategy')
    );
  }, [catalog, request.asset_ids]);
  const selectedSimpleAssetCount = selectedAssets.filter(
    (instrument) => instrument.source_kind !== 'model_portfolio'
  ).length;

  const handleApplyPreset = (presetId: string) => {
    setEntryMode('guided');
    setIsAssetEditorExpanded(false);
    applyPreset(presetId);
  };

  const handleToggleAsset = (instrumentId: string) => {
    if (entryMode === 'guided') {
      setIsAssetEditorExpanded(true);
    }
    toggleAsset(instrumentId);
  };

  useEffect(() => {
    if (comparison) {
      setWorkspaceTab('results');
      setSearchParams({ visao: 'resultado' }, { replace: true });
    }
  }, [comparison, setSearchParams]);

  useEffect(() => {
    if (searchParams.get('visao') === 'resultado') {
      setWorkspaceTab('results');
      return;
    }
    const step = searchParams.get('etapa');
    setWorkspaceTab('setup');
    setSetupTab(step === 'cenario' ? 'scenario' : step === 'revisao' ? 'review' : 'start');
  }, [searchParams]);

  const setupSteps = [
    { id: 'start' as const, label: 'Escolher' },
    { id: 'scenario' as const, label: 'Cenário' },
    { id: 'review' as const, label: 'Revisar' },
  ];

  return (
    <div className="space-y-6">
      <PageHeader
        eyebrow={workspaceTab === 'results' ? 'Comparação concluída' : 'Comparar'}
        title={workspaceTab === 'results' ? 'Resultado da comparação' : 'Compare investimentos'}
        description={
          workspaceTab === 'results'
            ? undefined
            : 'Escolha as alternativas, ajuste o cenário e confirme.'
        }
        actions={
          <>
            <HelpTrigger topic={workspaceTab === 'results' ? 'results' : 'comparison'} />
            {workspaceTab === 'results' ? (
              <Button variant="outline" onClick={() => changeWorkspaceTab('setup')}>
                Alterar estudo
              </Button>
            ) : comparison ? (
              <Button variant="outline" onClick={() => changeWorkspaceTab('results')}>
                Ver resultado
              </Button>
            ) : null}
          </>
        }
      />

      {workspaceTab === 'setup' ? (
        <>
          <JourneyStepper
            steps={setupSteps}
            activeStep={setupTab}
            onChange={changeSetupStep}
            ariaLabel="Etapas da comparação"
          />

          <div className="grid gap-6">
            {setupTab === 'start' ? (
              <InvestmentSetupStartTab
                entryMode={entryMode}
                presetGroups={presetGroups}
                selectedPresetId={selectedPresetId}
                marketExplorer={catalog?.market_explorer}
                onChooseGuided={() => {
                  setEntryMode('guided');
                  setIsAssetEditorExpanded(false);
                }}
                onChooseManual={() => {
                  setEntryMode('manual');
                  setIsAssetEditorExpanded(true);
                }}
                onApplyPreset={handleApplyPreset}
                onClearManualSelection={() => {
                  updateRequest('asset_ids', []);
                  setIsCustomPortfolioEnabled(false);
                }}
                onReturnToGuided={() => {
                  setEntryMode('guided');
                }}
              />
            ) : null}
            {setupTab === 'scenario' ? (
              <InvestmentSetupScenarioTab
                request={request}
                investedTotal={investedTotal}
                hasFixedIncomeSelection={hasFixedIncomeSelection}
                onDecisionProfileChange={(profile) =>
                  updateRequest('decision_profile', profile)}
                onRequestChange={(key, value) => {
                  updateRequest(key, value as never);
                }}
              />
            ) : null}
            {setupTab === 'review' ? (
              <InvestmentSetupReviewTab
                entryMode={entryMode}
                catalog={catalog}
                request={request}
                selectedPreset={selectedPreset}
                selectedAssets={selectedAssets}
                selectedBenchmarkOptions={selectedBenchmarkOptions}
                selectedSimpleAssetCount={selectedSimpleAssetCount}
                selectedGuidedPortfolioCount={selectedGuidedPortfolios.length}
                presetCustomized={presetCustomized}
                isAssetEditorExpanded={isAssetEditorExpanded}
                isAssetEditorVisible={isAssetEditorVisible}
                instrumentLookup={instrumentLookup}
                isCustomPortfolioEnabled={isCustomPortfolioEnabled}
                customPortfolioName={customPortfolioName}
                customPortfolioDescription={customPortfolioDescription}
                customPortfolioAssets={customPortfolioAssets}
                customPortfolioWeights={customPortfolioWeights}
                customPortfolioPreview={customPortfolioPreview}
                savedPortfolios={savedPortfolios}
                instrumentsByCategory={instrumentsByCategory}
                onToggleAsset={handleToggleAsset}
                onToggleAssetEditor={() => setIsAssetEditorExpanded((current) => !current)}
                onToggleBenchmark={toggleBenchmark}
                onToggleCustomPortfolio={(enabled) => setIsCustomPortfolioEnabled(enabled)}
                onChangeCustomPortfolioName={setCustomPortfolioName}
                onChangeCustomPortfolioDescription={setCustomPortfolioDescription}
                onUpdateCustomPortfolioWeight={updateCustomPortfolioWeight}
                onSaveCustomPortfolio={() => {
                  void saveCurrentCustomPortfolio();
                }}
                onApplySavedPortfolio={applySavedPortfolio}
                onDeleteSavedPortfolio={deleteSavedPortfolio}
              />
            ) : null}
          </div>
        </>
      ) : (
        <div>
          <InvestmentResultsPanel
            comparison={comparison}
            catalog={catalog}
            isLoadingCatalog={isLoadingCatalog}
            chartMode={chartMode}
            onChartModeChange={setChartMode}
          />
        </div>
      )}

      {workspaceTab === 'setup' ? (
        <InvestmentSetupNavigation
          activeStep={setupTab}
          assetCount={request.asset_ids?.length ?? 0}
          isBusy={isComparing || isLoadingCatalog}
          onStepChange={changeSetupStep}
          onRun={() => void compare()}
        />
      ) : null}
    </div>
  );
}
