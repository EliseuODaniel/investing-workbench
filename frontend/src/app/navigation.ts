import type {
  AdvancedTool,
  PrimarySection,
  ResultsTab,
  SimulateTab,
} from '../hooks/useAppShellState';

export type DepthMode = 'investor' | 'research' | 'quant';

export const DEPTH_MODE_OPTIONS: Array<{
  id: DepthMode;
  label: string;
  description: string;
}> = [
  { id: 'investor', label: 'Investidor', description: 'Foco em decisão, comparação e renda fixa' },
  { id: 'research', label: 'Pesquisa', description: 'Inclui catálogo, simulador e histórico' },
  { id: 'quant', label: 'Quant', description: 'Laboratório completo: Pairs, DSR/PBO, Walk-Forward' },
];

export const PRIMARY_SECTION_PATHS: Record<PrimarySection, string> = {
  home: '/',
  investments: '/comparar',
  'fixed-income': '/renda-fixa',
  portfolios: '/carteiras',
  catalog: '/catalogo',
  simulate: '/simular',
  results: '/resultados',
  advanced: '/laboratorio',
};

export const ADVANCED_TOOL_SLUGS: Record<AdvancedTool, string> = {
  allocation: 'alocacao',
  organizer: 'organizador',
  'product-data': 'dados-de-produtos',
  optimization: 'otimizacao',
  research: 'pesquisa',
  walkforward: 'walk-forward',
  montecarlo: 'monte-carlo',
  pairs: 'pares',
  wege3: 'wege3-regra-a',
  drilldown: 'analise-detalhada',
};

const advancedToolBySlug = Object.fromEntries(
  Object.entries(ADVANCED_TOOL_SLUGS).map(([tool, slug]) => [slug, tool])
) as Record<string, AdvancedTool>;

export function sectionFromPath(pathname: string): PrimarySection {
  if (pathname.startsWith('/comparar')) return 'investments';
  if (pathname.startsWith('/renda-fixa')) return 'fixed-income';
  if (pathname.startsWith('/carteiras')) return 'portfolios';
  if (pathname.startsWith('/catalogo')) return 'catalog';
  if (pathname.startsWith('/simular')) return 'simulate';
  if (pathname.startsWith('/resultados')) return 'results';
  if (pathname.startsWith('/laboratorio')) return 'advanced';
  return 'home';
}

export function advancedToolFromPath(pathname: string): AdvancedTool {
  const slug = pathname.split('/').filter(Boolean)[1];
  return advancedToolBySlug[slug] ?? 'pairs';
}

export function pathForAdvancedTool(tool: AdvancedTool): string {
  return `/laboratorio/${ADVANCED_TOOL_SLUGS[tool]}`;
}

export function readSimulateTab(search: string): SimulateTab {
  return new URLSearchParams(search).get('visao') === 'dados' ? 'datasets' : 'configure';
}

export function readResultsTab(search: string): ResultsTab {
  const value = new URLSearchParams(search).get('visao');
  return value === 'comparar' || value === 'estudos' ? (value === 'comparar' ? 'compare' : 'workspaces') : 'history';
}

export function searchForSimulateTab(tab: SimulateTab): string {
  return tab === 'datasets' ? '?visao=dados' : '';
}

export function searchForResultsTab(tab: ResultsTab): string {
  if (tab === 'compare') return '?visao=comparar';
  if (tab === 'workspaces') return '?visao=estudos';
  return '';
}
