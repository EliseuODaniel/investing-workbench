import { useEffect, useMemo, useState } from 'react';
import {
  BarChart3,
  Briefcase,
  Compass,
  FlaskConical,
  Home,
  Landmark,
  Library,
  Scale,
  Search,
  Sparkles,
  X,
} from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { useAssistant } from '../assistant/AssistantProvider';
import { pathForAdvancedTool } from '../../app/navigation';

interface CommandItem {
  id: string;
  label: string;
  group: 'Navegação' | 'Laboratório Quant' | 'Assistente IA';
  keywords: string;
  icon: typeof Home;
  run: () => void;
}

interface CommandPaletteProps {
  open: boolean;
  onClose: () => void;
}

export default function CommandPalette({ open, onClose }: CommandPaletteProps) {
  const navigate = useNavigate();
  const { openAssistant } = useAssistant();
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (!open) {
      setQuery('');
      return;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [onClose, open]);

  const commands = useMemo<CommandItem[]>(
    () => [
      {
        id: 'nav-home',
        label: 'Início — Painel de investigação',
        group: 'Navegação',
        keywords: 'inicio home painel',
        icon: Home,
        run: () => navigate('/'),
      },
      {
        id: 'nav-compare',
        label: 'Comparar Investimentos',
        group: 'Navegação',
        keywords: 'comparar investimentos ativos cdi ipca etf',
        icon: Scale,
        run: () => navigate('/comparar'),
      },
      {
        id: 'nav-rf',
        label: 'Renda Fixa BR — Gross-Up & Marcação a Mercado',
        group: 'Navegação',
        keywords: 'renda fixa cdb lci lca debenture tesouro ipca selic ir iof stress',
        icon: Landmark,
        run: () => navigate('/renda-fixa'),
      },
      {
        id: 'nav-rf-stress',
        label: 'Simulador de Estresse Tesouro IPCA+ (Δbps)',
        group: 'Navegação',
        keywords: 'marcacao mercado stress bps duration tesouro ipca',
        icon: Landmark,
        run: () => navigate('/renda-fixa?aba=stress'),
      },
      {
        id: 'nav-portfolios',
        label: 'Carteiras & Metas — Rebalanceamento',
        group: 'Navegação',
        keywords: 'carteiras metas alocacao rebalanceamento aportes lamina',
        icon: Briefcase,
        run: () => navigate('/carteiras'),
      },
      {
        id: 'nav-catalog',
        label: 'Catálogo & Rankings de Ativos',
        group: 'Navegação',
        keywords: 'catalogo rankings instrumentos b3 etf',
        icon: Compass,
        run: () => navigate('/catalogo'),
      },
      {
        id: 'nav-sim',
        label: 'Simulador de Estratégias (Backtest)',
        group: 'Navegação',
        keywords: 'simular backtest estrategias historico',
        icon: BarChart3,
        run: () => navigate('/simular'),
      },
      {
        id: 'nav-results',
        label: 'Histórico & Estudos Salvos',
        group: 'Navegação',
        keywords: 'resultados historico estudos salvos',
        icon: Library,
        run: () => navigate('/resultados'),
      },
      {
        id: 'lab-pairs',
        label: 'Laboratório · Pairs B3 (Cointegração)',
        group: 'Laboratório Quant',
        keywords: 'pairs pares b3 cointegracao long short',
        icon: FlaskConical,
        run: () => navigate(pathForAdvancedTool('pairs')),
      },
      {
        id: 'lab-opt',
        label: 'Laboratório · Otimização DSR/PBO',
        group: 'Laboratório Quant',
        keywords: 'otimizacao dsr pbo parametros',
        icon: FlaskConical,
        run: () => navigate(pathForAdvancedTool('optimization')),
      },
      {
        id: 'lab-wf',
        label: 'Laboratório · Walk-Forward',
        group: 'Laboratório Quant',
        keywords: 'walk forward validacao fora amostra',
        icon: FlaskConical,
        run: () => navigate(pathForAdvancedTool('walkforward')),
      },
      {
        id: 'lab-mc',
        label: 'Laboratório · Monte Carlo',
        group: 'Laboratório Quant',
        keywords: 'monte carlo risco simulacao',
        icon: FlaskConical,
        run: () => navigate(pathForAdvancedTool('montecarlo')),
      },
      {
        id: 'lab-data',
        label: 'Laboratório · Dados & Auditoria COTAHIST',
        group: 'Laboratório Quant',
        keywords: 'cotahist dados produtos auditoria cache',
        icon: FlaskConical,
        run: () => navigate(pathForAdvancedTool('product-data')),
      },
      {
        id: 'ai-open',
        label: 'Abrir Assistente IA (Ctrl+J)',
        group: 'Assistente IA',
        keywords: 'ia assistente pergunta explicar tese',
        icon: Sparkles,
        run: () => openAssistant(),
      },
    ],
    [navigate, openAssistant]
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return commands;
    return commands.filter(
      (cmd) =>
        cmd.label.toLowerCase().includes(q) ||
        cmd.keywords.includes(q) ||
        cmd.group.toLowerCase().includes(q)
    );
  }, [commands, query]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-[80] flex items-start justify-center bg-black/60 px-4 pt-20 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="Paleta de comandos rápida"
      onClick={onClose}
    >
      <div
        className="w-full max-w-xl overflow-hidden rounded-2xl shadow-2xl"
        style={{
          backgroundColor: 'var(--surface)',
          border: '1px solid var(--border-strong)',
          color: 'var(--text)',
        }}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          className="flex items-center gap-3 px-4 py-3"
          style={{ borderBottom: '1px solid var(--border)' }}
        >
          <Search className="h-4 w-4 shrink-0" style={{ color: 'var(--muted)' }} />
          <input
            autoFocus
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Ir para tela, ferramenta quant ou perguntar à IA..."
            className="flex-1 bg-transparent text-sm focus:outline-none"
            style={{ color: 'var(--text)' }}
          />
          <button
            type="button"
            onClick={onClose}
            aria-label="Fechar paleta"
            className="grid h-7 w-7 place-items-center rounded-md"
            style={{ color: 'var(--muted)' }}
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="max-h-80 overflow-y-auto p-2">
          {filtered.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  item.run();
                  onClose();
                }}
                className="flex w-full items-center justify-between gap-3 rounded-xl px-3 py-2.5 text-left text-sm transition hover:bg-black/5 dark:hover:bg-white/5"
              >
                <span className="flex items-center gap-2.5">
                  <Icon className="h-4 w-4 shrink-0" style={{ color: 'var(--accent)' }} />
                  <span>{item.label}</span>
                </span>
                <span className="text-[11px]" style={{ color: 'var(--muted)' }}>
                  {item.group}
                </span>
              </button>
            );
          })}

          {query.trim() ? (
            <button
              type="button"
              onClick={() => {
                openAssistant(query.trim(), true);
                onClose();
              }}
              className="mt-1 flex w-full items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-sm font-medium"
              style={{
                backgroundColor: 'var(--accent-soft)',
                color: 'var(--accent)',
              }}
            >
              <Sparkles className="h-4 w-4 shrink-0" />
              <span>Perguntar à IA: “{query.trim()}”</span>
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}
