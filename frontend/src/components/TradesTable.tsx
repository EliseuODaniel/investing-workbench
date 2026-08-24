import React, { useState, useMemo, useEffect } from 'react';
import { Download, Filter, ArrowUpDown } from 'lucide-react';
import { StrategyResult, Trade } from '../types/api';
import { formatCurrency, formatDateTime, downloadCSV } from '../lib/utils';
import Button from './ui/Button';

interface TradesTableProps {
  results: Record<string, StrategyResult>;
}

const TradesTable: React.FC<TradesTableProps> = ({ results }) => {
  const [selectedStrategy, setSelectedStrategy] = useState<string>('all');
  const [actionFilter, setActionFilter] = useState<string>('all');
  const [layerFilter, setLayerFilter] = useState<string>('all');
  const [sortConfig, setSortConfig] = useState<{
    key: keyof Trade;
    direction: 'asc' | 'desc';
  } | null>(null);
  const [page, setPage] = useState(0);
  const pageSize = 25;

  // Combine all trades from all strategies
  const allTrades = useMemo(() => {
    const trades: (Trade & { strategyName: string })[] = [];

    Object.entries(results).forEach(([strategyName, result]) => {
      result.trades.forEach(trade => {
        trades.push({ ...trade, strategyName });
      });
    });

    return trades;
  }, [results]);

  // Get available layers for filtering
  const availableLayers = useMemo(() => {
    const layers = new Set(
      allTrades
        .map((trade) => trade.layer)
        .filter((layer): layer is number => typeof layer === 'number')
    );
    return Array.from(layers).sort((a, b) => a - b);
  }, [allTrades]);

  // Filter trades
  const filteredTrades = useMemo(() => {
    let filtered = allTrades;

    if (selectedStrategy !== 'all') {
      filtered = filtered.filter(trade => trade.strategyName === selectedStrategy);
    }

    if (actionFilter !== 'all') {
      filtered = filtered.filter(trade => trade.action === actionFilter);
    }

    if (layerFilter !== 'all') {
      filtered = filtered.filter(trade => trade.layer === parseInt(layerFilter));
    }

    // Sort trades
    if (sortConfig) {
      filtered = [...filtered].sort((a, b) => {
        const aValue = a[sortConfig.key];
        const bValue = b[sortConfig.key];

        if (aValue === null || aValue === undefined) return 1;
        if (bValue === null || bValue === undefined) return -1;

        if (typeof aValue === 'string' && typeof bValue === 'string') {
          return sortConfig.direction === 'asc'
            ? aValue.localeCompare(bValue)
            : bValue.localeCompare(aValue);
        }

        if (typeof aValue === 'number' && typeof bValue === 'number') {
          return sortConfig.direction === 'asc' ? aValue - bValue : bValue - aValue;
        }

        return 0;
      });
    }

    return filtered;
  }, [allTrades, selectedStrategy, actionFilter, layerFilter, sortConfig]);

  // Reset pagination when filters or sort change
  useEffect(() => {
    setPage(0);
  }, [selectedStrategy, actionFilter, layerFilter, sortConfig, results]);

  const totalPages = Math.ceil(filteredTrades.length / pageSize);
  const paginatedTrades = useMemo(() => {
    const start = page * pageSize;
    return filteredTrades.slice(start, start + pageSize);
  }, [filteredTrades, page, pageSize]);

  // Clamp page if filtered length shrinks
  useEffect(() => {
    if (totalPages > 0 && page >= totalPages) {
      setPage(totalPages - 1);
    }
  }, [page, totalPages]);

  const handleSort = (key: keyof Trade) => {
    setSortConfig(current => {
      if (!current || current.key !== key) {
        return { key, direction: 'asc' };
      }
      if (current.direction === 'asc') {
        return { key, direction: 'desc' };
      }
      return null;
    });
  };

  const downloadTradesCSV = () => {
    const headers = [
      'Data e hora', 'Estratégia', 'Operação', 'Preço', 'Quantidade', 'P&L', 'Camada'
    ];

    const csvContent = [
      headers.join(','),
      ...filteredTrades.map(trade => [
        `"${formatDateTime(trade.timestamp)}"`,
        `"${trade.strategyName}"`,
        `"${trade.action}"`,
        trade.price.toFixed(2),
        trade.quantity.toFixed(8),
        trade.pnl ? trade.pnl.toFixed(2) : '',
        trade.layer
      ].join(','))
    ].join('\n');

    downloadCSV(csvContent, `operacoes_${new Date().toISOString().split('T')[0]}.csv`);
  };

  const totalPnL = filteredTrades.reduce((sum, trade) =>
    sum + (trade.pnl || 0), 0
  );

  return (
    <div className="card">
      <div className="flex items-center justify-between mb-6">
        <h3 className="text-lg font-semibold flex items-center">
          <Filter className="h-5 w-5 mr-2" />
          Histórico de operações ({filteredTrades.length} operações)
        </h3>
        <Button
          variant="secondary"
          size="sm"
          onClick={downloadTradesCSV}
          disabled={filteredTrades.length === 0}
        >
          <Download className="h-4 w-4 mr-1" />
          Exportar CSV
        </Button>
      </div>

      {/* Filters */}
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4 mb-6">
        <div>
          <label className="form-label mb-2 block">Estratégia</label>
          <select
            value={selectedStrategy}
            onChange={(e) => setSelectedStrategy(e.target.value)}
            className="form-input"
            aria-label="Filtrar por estratégia"
          >
            <option value="all">Todas as estratégias</option>
            {Object.keys(results).map(strategy => (
              <option key={strategy} value={strategy}>{strategy}</option>
            ))}
          </select>
        </div>

        <div>
          <label className="form-label mb-2 block">Operação</label>
          <select
            value={actionFilter}
            onChange={(e) => setActionFilter(e.target.value)}
            className="form-input"
            aria-label="Filtrar por operação"
          >
            <option value="all">Todas as operações</option>
            <option value="BUY">Apenas compras</option>
            <option value="SELL">Apenas vendas</option>
          </select>
        </div>

        <div>
          <label className="form-label mb-2 block">Camada</label>
          <select
            value={layerFilter}
            onChange={(e) => setLayerFilter(e.target.value)}
            className="form-input"
            aria-label="Filtrar por camada"
          >
            <option value="all">Todas as camadas</option>
            {availableLayers.map(layer => (
              <option key={layer} value={layer}>Camada {layer}</option>
            ))}
          </select>
        </div>

        <div>
          <label className="form-label mb-2 block">Resumo</label>
          <div className="text-sm">
            <div>Total P&L: <span className={totalPnL >= 0 ? 'text-success-600' : 'text-danger-600'}>
              {formatCurrency(totalPnL)}
            </span></div>
            <div>Operações: {filteredTrades.length}</div>
          </div>
        </div>
      </div>

      {/* Trades Table */}
      <div className="overflow-x-auto">
        <table className="min-w-full divide-y divide-gray-200">
          <thead className="bg-gray-50">
            <tr>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('timestamp')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por data e hora">
                  Data e hora
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                Estratégia
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('action')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por operação">
                  Operação
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('price')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por preço">
                  Preço
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('quantity')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por quantidade">
                  Quantidade
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('pnl')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por resultado">
                  P&L
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
              <th className="px-6 py-3 text-left text-xs font-medium text-gray-500 uppercase tracking-wider">
                <button type="button" onClick={() => handleSort('layer')} className="flex items-center hover:text-gray-800" aria-label="Ordenar por camada">
                  Camada
                  <ArrowUpDown className="h-4 w-4 ml-1" />
                </button>
              </th>
            </tr>
          </thead>
          <tbody className="bg-white divide-y divide-gray-200">
            {paginatedTrades.map((trade, index) => (
              <tr key={index} className="hover:bg-gray-50">
                <td className="px-6 py-4 whitespace-nowrap text-sm text-gray-900">
                  {formatDateTime(trade.timestamp)}
                </td>
                <td className="px-6 py-4 whitespace-nowrap text-sm text-gray-900">
                  {trade.strategyName}
                </td>
                <td className="px-6 py-4 whitespace-nowrap">
                  <span className={`inline-flex px-2 py-1 text-xs font-semibold rounded-full ${
                    trade.action === 'BUY'
                      ? 'bg-success-100 text-success-800'
                      : 'bg-danger-100 text-danger-800'
                  }`}>
                    {trade.action === 'BUY' ? 'Compra' : trade.action === 'SELL' ? 'Venda' : trade.action}
                  </span>
                </td>
                <td className="px-6 py-4 whitespace-nowrap text-sm text-gray-900">
                  {formatCurrency(trade.price)}
                </td>
                <td className="px-6 py-4 whitespace-nowrap text-sm text-gray-900">
                  {trade.quantity.toFixed(8)}
                </td>
                <td className="px-6 py-4 whitespace-nowrap text-sm">
                  {trade.pnl !== null && trade.pnl !== undefined ? (
                    <span className={trade.pnl >= 0 ? 'text-success-600' : 'text-danger-600'}>
                      {formatCurrency(trade.pnl)}
                    </span>
                  ) : (
                    <span className="text-gray-400">—</span>
                  )}
                </td>
                <td className="px-6 py-4 whitespace-nowrap text-sm text-gray-900">
                  {trade.layer ?? '—'}
                </td>
              </tr>
            ))}
          </tbody>
        </table>

        {filteredTrades.length === 0 && (
          <div className="text-center py-8 text-gray-500">
            Nenhuma operação encontrada com os filtros atuais.
          </div>
        )}
      </div>

      {filteredTrades.length > 0 && (
        <div className="mt-4 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-3">
          <div className="text-sm text-gray-600 dark:text-gray-400">
            Página {totalPages === 0 ? 0 : page + 1} de {totalPages} · {filteredTrades.length} operações
          </div>
          <div className="flex gap-2">
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setPage((p) => Math.max(0, p - 1))}
              disabled={page === 0}
              aria-label="Página anterior"
            >
              Anterior
            </Button>
            <Button
              variant="secondary"
              size="sm"
              onClick={() => setPage((p) => Math.min(totalPages - 1, p + 1))}
              disabled={page >= totalPages - 1}
              aria-label="Próxima página"
            >
              Próxima
            </Button>
          </div>
        </div>
      )}
    </div>
  );
};

export default TradesTable;
