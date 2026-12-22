import { useEffect, useMemo, useRef, useState } from 'react';
import {
  AreaSeries,
  ColorType,
  LineSeries,
  LineStyle,
  createChart,
  createSeriesMarkers,
  type IChartApi,
  type ISeriesApi,
  type SeriesMarker,
  type Time,
} from 'lightweight-charts';
import { useTheme } from '../../app/ThemeProvider';

export interface LightweightSeriesConfig {
  id: string;
  label: string;
  color: string;
  dashed?: boolean;
  area?: boolean;
}

export interface LightweightTradeMarker {
  time: string;
  position: 'aboveBar' | 'belowBar';
  color: string;
  shape: 'arrowUp' | 'arrowDown' | 'circle';
  text?: string;
}

export interface LightweightSeriesChartProps {
  data: Array<Record<string, unknown>>;
  xKey?: string;
  series: LightweightSeriesConfig[];
  markers?: LightweightTradeMarker[];
  valueFormatter?: (value: number) => string;
  height?: number;
  ariaLabel?: string;
}

function normalizeTime(raw: unknown): Time | null {
  if (typeof raw !== 'string' && typeof raw !== 'number') return null;
  const text = String(raw).trim();
  const isoMatch = text.match(/^(\d{4}-\d{2}-\d{2})/);
  if (isoMatch) {
    return isoMatch[1] as Time;
  }
  const brMatch = text.match(/^(\d{2})\/(\d{2})\/(\d{4})$/);
  if (brMatch) {
    return `${brMatch[3]}-${brMatch[2]}-${brMatch[1]}` as Time;
  }
  const parsed = Date.parse(text);
  if (Number.isFinite(parsed)) {
    return Math.floor(parsed / 1000) as Time;
  }
  return null;
}

export default function LightweightSeriesChart({
  data,
  xKey = 'date',
  series,
  markers,
  valueFormatter = (v) => v.toLocaleString('pt-BR', { maximumFractionDigits: 2 }),
  height = 340,
  ariaLabel = 'Gráfico financeiro interativo',
}: LightweightSeriesChartProps) {
  const { theme } = useTheme();
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [hiddenIds, setHiddenIds] = useState<string[]>([]);
  const [canvasUnavailable, setCanvasUnavailable] = useState(false);

  const visibleSeries = useMemo(
    () => series.filter((item) => !hiddenIds.includes(item.id)),
    [hiddenIds, series]
  );

  const latestReadouts = useMemo(() => {
    const lastRow = data.length > 0 ? data[data.length - 1] : null;
    return visibleSeries.map((s) => {
      const raw = lastRow?.[s.id];
      const num = typeof raw === 'number' ? raw : Number(raw);
      return {
        ...s,
        value: Number.isFinite(num) ? valueFormatter(num) : '—',
      };
    });
  }, [data, valueFormatter, visibleSeries]);

  useEffect(() => {
    const container = containerRef.current;
    if (!container || data.length === 0 || visibleSeries.length === 0) {
      return;
    }

    const palette =
      theme === 'graphite-dark'
        ? {
            bg: '#121216',
            text: '#9a9aa2',
            grid: 'rgba(255,255,255,0.06)',
            border: 'rgba(255,255,255,0.12)',
          }
        : theme === 'soft-graphite-light'
          ? {
              bg: '#dfe3e8',
              text: '#454e5c',
              grid: 'rgba(18,24,34,0.08)',
              border: 'rgba(18,24,34,0.16)',
            }
          : {
              bg: '#ffffff',
              text: '#58585e',
              grid: 'rgba(0,0,0,0.06)',
              border: 'rgba(0,0,0,0.12)',
            };

    let chart: IChartApi | null = null;
    try {
      chart = createChart(container, {
        width: container.clientWidth || 640,
        height,
        layout: {
          background: { type: ColorType.Solid, color: palette.bg },
          textColor: palette.text,
          fontFamily: 'Inter, -apple-system, BlinkMacSystemFont, sans-serif',
        },
        grid: {
          vertLines: { color: palette.grid },
          horzLines: { color: palette.grid },
        },
        rightPriceScale: {
          borderColor: palette.border,
        },
        timeScale: {
          borderColor: palette.border,
          timeVisible: false,
        },
        crosshair: {
          horzLine: { color: palette.border },
          vertLine: { color: palette.border },
        },
      });
      setCanvasUnavailable(false);
    } catch {
      setCanvasUnavailable(true);
      return;
    }

    const createdSeries: ISeriesApi<'Line' | 'Area'>[] = [];

    visibleSeries.forEach((item, index) => {
      const seenTimes = new Set<string>();
      const points: Array<{ time: Time; value: number }> = [];

      for (const row of data) {
        const time = normalizeTime(row[xKey]);
        const val = typeof row[item.id] === 'number' ? (row[item.id] as number) : Number(row[item.id]);
        if (time === null || !Number.isFinite(val)) continue;
        const key = String(time);
        if (seenTimes.has(key)) continue;
        seenTimes.add(key);
        points.push({ time, value: val });
      }

      if (points.length === 0) return;

      points.sort((a, b) => String(a.time).localeCompare(String(b.time)));

      const apiSeries = item.area
        ? chart!.addSeries(AreaSeries, {
            lineColor: item.color,
            topColor: `${item.color}33`,
            bottomColor: `${item.color}04`,
            lineWidth: 2,
            title: item.label,
          })
        : chart!.addSeries(LineSeries, {
            color: item.color,
            lineWidth: 2,
            lineStyle: item.dashed ? LineStyle.Dashed : LineStyle.Solid,
            title: item.label,
          });

      apiSeries.setData(points);
      createdSeries.push(apiSeries);

      if (index === 0 && markers && markers.length > 0) {
        const normalizedMarkers: SeriesMarker<Time>[] = [];
        for (const m of markers) {
          const t = normalizeTime(m.time);
          if (t === null) continue;
          normalizedMarkers.push({
            time: t,
            position: m.position,
            color: m.color,
            shape: m.shape,
            text: m.text,
          });
        }
        normalizedMarkers.sort((a, b) => String(a.time).localeCompare(String(b.time)));

        if (normalizedMarkers.length > 0) {
          createSeriesMarkers(apiSeries, normalizedMarkers);
        }
      }
    });

    chart.timeScale().fitContent();

    const observer =
      typeof ResizeObserver !== 'undefined'
        ? new ResizeObserver((entries) => {
            const width = entries[0]?.contentRect.width;
            if (width && width > 0 && chart) {
              chart.applyOptions({ width: Math.floor(width) });
            }
          })
        : null;
    observer?.observe(container);

    return () => {
      observer?.disconnect();
      chart?.remove();
    };
  }, [data, height, markers, theme, visibleSeries, xKey]);

  const toggleSeries = (id: string) => {
    setHiddenIds((prev) =>
      prev.includes(id)
        ? prev.filter((item) => item !== id)
        : prev.length < series.length - 1
          ? [...prev, id]
          : prev
    );
  };

  if (data.length === 0) {
    return (
      <div
        className="flex h-64 items-center justify-center rounded-xl text-sm"
        style={{
          backgroundColor: 'var(--surface-2)',
          border: '1px solid var(--border)',
          color: 'var(--muted)',
        }}
      >
        Sem pontos suficientes para renderizar o gráfico.
      </div>
    );
  }

  return (
    <div className="space-y-3" role="region" aria-label={ariaLabel}>
      {/* Interactive Legend + Latest Tabular Readout */}
      <div className="flex flex-wrap items-center gap-2">
        {series.map((item) => {
          const isHidden = hiddenIds.includes(item.id);
          const readout = latestReadouts.find((r) => r.id === item.id);
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => toggleSeries(item.id)}
              aria-pressed={!isHidden}
              className="inline-flex items-center gap-2 rounded-lg px-2.5 py-1 text-xs font-medium transition"
              style={{
                backgroundColor: isHidden ? 'transparent' : 'var(--surface-2)',
                border: '1px solid var(--border)',
                color: isHidden ? 'var(--muted)' : 'var(--text)',
                opacity: isHidden ? 0.55 : 1,
              }}
            >
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: item.color }}
                aria-hidden="true"
              />
              <span>{item.label}</span>
              {!isHidden && readout ? (
                <span className="kpi-value font-mono text-[11px]" style={{ color: 'var(--muted)' }}>
                  {readout.value}
                </span>
              ) : null}
            </button>
          );
        })}
      </div>

      {/* 60fps Canvas Container */}
      <div
        ref={containerRef}
        data-testid="lightweight-chart-canvas"
        className="w-full overflow-hidden rounded-xl"
        style={{
          minHeight: `${height}px`,
          border: '1px solid var(--border)',
          backgroundColor: 'var(--surface)',
        }}
      >
        {canvasUnavailable ? (
          <div className="flex h-full min-h-[200px] flex-col items-center justify-center p-6 text-center text-xs">
            <p style={{ color: 'var(--text-soft)' }}>
              Visualização tabular ativa ({data.length} pontos, {visibleSeries.length} série(s)).
            </p>
          </div>
        ) : null}
      </div>
    </div>
  );
}
