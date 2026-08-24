import { useCallback, useEffect, useMemo, useState } from 'react';
import { apiClient } from '../lib/api';
import { DatasetDetail, DatasetSummary } from '../types/api';

export function useDatasets(onError: (message: string | null) => void) {
  const [datasets, setDatasets] = useState<DatasetSummary[]>([]);
  const [dueDatasets, setDueDatasets] = useState<DatasetSummary[]>([]);
  const [selectedDatasetId, setSelectedDatasetId] = useState<string | null>(null);
  const [selectedDataset, setSelectedDataset] = useState<DatasetDetail | null>(null);
  const [isLoadingDatasets, setIsLoadingDatasets] = useState(false);
  const [isLoadingSelectedDataset, setIsLoadingSelectedDataset] = useState(false);
  const [isImportingDataset, setIsImportingDataset] = useState(false);
  const [isRefreshingDataset, setIsRefreshingDataset] = useState(false);
  const [isUpdatingRefreshPolicy, setIsUpdatingRefreshPolicy] = useState(false);
  const [isRefreshingDueDatasets, setIsRefreshingDueDatasets] = useState(false);

  const selectedSummary = useMemo(
    () =>
      selectedDatasetId
        ? datasets.find((dataset) => dataset.dataset_id === selectedDatasetId) ?? null
        : null,
    [datasets, selectedDatasetId]
  );

  const refreshDatasets = useCallback(async () => {
    setIsLoadingDatasets(true);
    try {
      const [response, dueResponse] = await Promise.all([
        apiClient.listDatasets(),
        apiClient.listDueDatasets(),
      ]);
      setDatasets(response);
      setDueDatasets(dueResponse);
      if (!selectedDatasetId && response.length > 0) {
        setSelectedDatasetId(response[0].dataset_id);
      }
    } catch {
      onError('Não foi possível carregar o catálogo de bases.');
    } finally {
      setIsLoadingDatasets(false);
    }
  }, [onError, selectedDatasetId]);

  const loadDataset = useCallback(
    async (datasetId: string) => {
      setSelectedDatasetId(datasetId);
      setIsLoadingSelectedDataset(true);
      try {
        const response = await apiClient.getDataset(datasetId);
        setSelectedDataset(response);
      } catch {
        onError('Não foi possível carregar os detalhes da base.');
      } finally {
        setIsLoadingSelectedDataset(false);
      }
    },
    [onError]
  );

  useEffect(() => {
    refreshDatasets();
  }, [refreshDatasets]);

  useEffect(() => {
    if (selectedDatasetId) {
      loadDataset(selectedDatasetId);
    }
  }, [loadDataset, selectedDatasetId]);

  const importDataset = useCallback(
    async (sourcePath: string, datasetName?: string, overwrite?: boolean) => {
      setIsImportingDataset(true);
      try {
        const response = await apiClient.importDataset({
          source_path: sourcePath,
          dataset_name: datasetName || undefined,
          overwrite: overwrite || false,
        });
        await refreshDatasets();
        setSelectedDatasetId(response.dataset_id);
        setSelectedDataset(response);
        return response;
      } catch {
        onError('Não foi possível importar a base.');
        return null;
      } finally {
        setIsImportingDataset(false);
      }
    },
    [onError, refreshDatasets]
  );

  const refreshDataset = useCallback(
    async (datasetId: string, startDate: string, endDate?: string) => {
      setIsRefreshingDataset(true);
      try {
        const response = await apiClient.refreshDataset(datasetId, {
          start_date: startDate,
          end_date: endDate || undefined,
        });
        await refreshDatasets();
        setSelectedDataset(response);
        return response;
      } catch {
        onError('Não foi possível atualizar a base.');
        return null;
      } finally {
        setIsRefreshingDataset(false);
      }
    },
    [onError, refreshDatasets]
  );

  const updateRefreshPolicy = useCallback(
    async (
      datasetId: string,
      enabled: boolean,
      intervalDays: number,
      startDate: string,
      endDate?: string
    ) => {
      setIsUpdatingRefreshPolicy(true);
      try {
        const response = await apiClient.setDatasetRefreshPolicy(datasetId, {
          enabled,
          interval_days: intervalDays,
          start_date: startDate,
          end_date: endDate || undefined,
        });
        await refreshDatasets();
        setSelectedDataset(response);
        return response;
      } catch {
        onError('Não foi possível atualizar a política da base.');
        return null;
      } finally {
        setIsUpdatingRefreshPolicy(false);
      }
    },
    [onError, refreshDatasets]
  );

  const refreshDueDatasets = useCallback(
    async (limit?: number) => {
      setIsRefreshingDueDatasets(true);
      try {
        const response = await apiClient.refreshDueDatasets({
          limit,
        });
        await refreshDatasets();
        if (response.length > 0) {
          setSelectedDataset(response[0]);
        }
        return response;
      } catch {
        onError('Não foi possível atualizar as bases pendentes.');
        return null;
      } finally {
        setIsRefreshingDueDatasets(false);
      }
    },
    [onError, refreshDatasets]
  );

  return {
    datasets,
    dueDatasets,
    selectedDatasetId,
    selectedDataset,
    selectedSummary,
    isLoadingDatasets,
    isLoadingSelectedDataset,
    isImportingDataset,
    isRefreshingDataset,
    isUpdatingRefreshPolicy,
    isRefreshingDueDatasets,
    refreshDatasets,
    loadDataset,
    importDataset,
    refreshDataset,
    updateRefreshPolicy,
    refreshDueDatasets,
  };
}
