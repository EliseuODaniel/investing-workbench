import { useCallback, useState } from 'react';
import { useLocation, useNavigate } from 'react-router-dom';
import {
  PRIMARY_SECTION_PATHS,
  advancedToolFromPath,
  pathForAdvancedTool,
  readResultsTab,
  readSimulateTab,
  searchForResultsTab,
  searchForSimulateTab,
  sectionFromPath,
} from '../app/navigation';
import { ResearchWorkspacePayload } from '../types/api';

export type PrimarySection = 'home' | 'investments' | 'simulate' | 'results' | 'advanced';
export type SimulateTab = 'configure' | 'datasets';
export type ResultsTab = 'history' | 'compare' | 'workspaces';
export type AdvancedTool =
  | 'allocation'
  | 'organizer'
  | 'product-data'
  | 'optimization'
  | 'research'
  | 'walkforward'
  | 'montecarlo'
  | 'pairs'
  | 'wege3'
  | 'drilldown';

interface UseAppShellStateOptions {
  runsCount: number;
  selectedRunCount: number;
  workspaceCount: number;
}

export function useAppShellState({
  runsCount,
  selectedRunCount,
  workspaceCount,
}: UseAppShellStateOptions) {
  const location = useLocation();
  const navigate = useNavigate();
  const [workspaceToOpen, setWorkspaceToOpen] = useState<ResearchWorkspacePayload | null>(null);
  const primarySection = sectionFromPath(location.pathname);
  const simulateTab = readSimulateTab(location.search);
  const resultsTab = readResultsTab(location.search);
  const advancedTool = advancedToolFromPath(location.pathname);

  const primaryTabs = [
    { id: 'home' as const, label: 'Início' },
    { id: 'investments' as const, label: 'Comparar' },
    { id: 'simulate' as const, label: 'Simular' },
    { id: 'results' as const, label: 'Resultados', badge: runsCount },
    { id: 'advanced' as const, label: 'Laboratório' },
  ];

  const setPrimarySection = useCallback(
    (section: PrimarySection) => {
      navigate(PRIMARY_SECTION_PATHS[section]);
    },
    [navigate]
  );

  const setSimulateTab = useCallback(
    (tab: SimulateTab) => {
      navigate({ pathname: PRIMARY_SECTION_PATHS.simulate, search: searchForSimulateTab(tab) });
    },
    [navigate]
  );

  const setResultsTab = useCallback(
    (tab: ResultsTab) => {
      navigate({ pathname: PRIMARY_SECTION_PATHS.results, search: searchForResultsTab(tab) });
    },
    [navigate]
  );

  const setAdvancedTool = useCallback(
    (tool: AdvancedTool) => {
      navigate(pathForAdvancedTool(tool));
    },
    [navigate]
  );

  const simulateTabs = [
    { id: 'configure' as const, label: 'Backtest guiado' },
    { id: 'datasets' as const, label: 'Bases de dados' },
  ];

  const resultsTabs = [
    { id: 'history' as const, label: 'Recentes', badge: runsCount },
    { id: 'compare' as const, label: 'Comparar', badge: selectedRunCount },
    { id: 'workspaces' as const, label: 'Estudos salvos', badge: workspaceCount },
  ];

  const advancedTools = [
    { id: 'allocation' as const, label: 'Planejamento de carteira' },
    { id: 'organizer' as const, label: 'Organizador pessoal' },
    { id: 'product-data' as const, label: 'Dados de produtos' },
    { id: 'optimization' as const, label: 'Otimização' },
    { id: 'research' as const, label: 'Pesquisa guiada' },
    { id: 'walkforward' as const, label: 'Walk-Forward' },
    { id: 'montecarlo' as const, label: 'Monte Carlo' },
    { id: 'pairs' as const, label: 'Pares B3' },
    { id: 'wege3' as const, label: 'WEGE3 Regra A' },
    { id: 'drilldown' as const, label: 'Análise detalhada' },
  ];

  function openWorkspaceInResearch(workspacePayload: ResearchWorkspacePayload) {
    setWorkspaceToOpen(workspacePayload);
    setAdvancedTool('research');
  }

  function clearWorkspaceToOpen() {
    setWorkspaceToOpen(null);
  }

  return {
    workspaceToOpen,
    primarySection,
    simulateTab,
    resultsTab,
    advancedTool,
    primaryTabs,
    simulateTabs,
    resultsTabs,
    advancedTools,
    setPrimarySection,
    setSimulateTab,
    setResultsTab,
    setAdvancedTool,
    openWorkspaceInResearch,
    clearWorkspaceToOpen,
  };
}
