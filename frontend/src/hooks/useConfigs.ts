import { useQuery } from '@tanstack/react-query';
import { useEffect, useRef, useState } from 'react';
import { apiClient } from '../lib/api';
import { BacktestRequest, ConfigInfo } from '../types/api';

const DEFAULT_START_DATE = '2020-01-01';
const DEFAULT_INITIAL_CAPITAL = 30000;

function getToday(): string {
  return new Date().toISOString().split('T')[0];
}

export function useConfigs(onError?: (message: string) => void) {
  const [selectedConfig, setSelectedConfig] = useState<ConfigInfo | null>(null);
  const [backtestRequest, setBacktestRequest] = useState<BacktestRequest>({});
  const initializedRef = useRef(false);
  const configsQuery = useQuery({
    queryKey: ['configs'],
    queryFn: ({ signal }) => apiClient.getConfigs(signal),
    staleTime: 5 * 60_000,
  });

  useEffect(() => {
    if (configsQuery.isError) {
      console.error('Failed to load configs:', configsQuery.error);
      onError?.('Não foi possível carregar os arquivos de configuração.');
    }
  }, [configsQuery.error, configsQuery.isError, onError]);

  useEffect(() => {
    const configsData = configsQuery.data;
    if (!configsData) return;
    if (configsData.length === 0) {
      if (selectedConfig !== null) {
        setSelectedConfig(null);
        setBacktestRequest((current) => ({
          ...current,
          config_path: undefined,
          strategies: [],
        }));
      }
      return;
    }

    const defaultConfig = configsData[0];
    if (!initializedRef.current) {
      initializedRef.current = true;
      setSelectedConfig(defaultConfig);
      setBacktestRequest({
        config_path: defaultConfig.path,
        start_date: DEFAULT_START_DATE,
        end_date: getToday(),
        initial_capital: DEFAULT_INITIAL_CAPITAL,
      });
      return;
    }

    const nextConfig =
      configsData.find((config) => config.name === selectedConfig?.name) ?? defaultConfig;
    setSelectedConfig(nextConfig);
    if (nextConfig.name !== selectedConfig?.name) {
      setBacktestRequest((current) => ({
        ...current,
        config_path: nextConfig.path,
        strategies: [],
      }));
    }
  }, [configsQuery.data, selectedConfig]);

  const handleConfigChange = (config: ConfigInfo) => {
    setSelectedConfig(config);
    setBacktestRequest((currentRequest) => ({
      ...currentRequest,
      config_path: config.path,
      strategies: [],
      start_date: currentRequest.start_date || DEFAULT_START_DATE,
      end_date: currentRequest.end_date || getToday(),
      initial_capital: currentRequest.initial_capital || DEFAULT_INITIAL_CAPITAL,
    }));
  };

  const handleRequestChange = (updates: Partial<BacktestRequest>) => {
    setBacktestRequest((currentRequest) => ({ ...currentRequest, ...updates }));
  };

  return {
    configs: configsQuery.data ?? [],
    selectedConfig,
    backtestRequest,
    handleConfigChange,
    handleRequestChange,
  };
}
