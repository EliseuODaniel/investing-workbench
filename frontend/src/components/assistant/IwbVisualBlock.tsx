import { useState } from 'react';
import {
  ArrowRight,
  BarChart3,
  Check,
  Circle,
  CircleDot,
  Columns,
  Gauge,
  ListChecks,
  ShieldCheck,
  Sparkles,
  X,
} from 'lucide-react';

export type VisualTone = 'accent' | 'success' | 'warning' | 'danger';

export interface MetricsVisualSpec {
  kind: 'metrics';
  title: string;
  subtitle?: string;
  items: { label: string; value: string; delta?: string; tone?: VisualTone }[];
}

export interface StepsVisualSpec {
  kind: 'steps';
  title: string;
  subtitle?: string;
  items: { title: string; detail?: string; status?: 'done' | 'active' | 'pending' }[];
}

export interface ComparisonVisualSpec {
  kind: 'comparison';
  title: string;
  subtitle?: string;
  columns: { title: string; badge?: string; tone?: VisualTone; items: string[] }[];
}

export interface BarsVisualSpec {
  kind: 'bars';
  title: string;
  subtitle?: string;
  unit?: string;
  items: { label: string; value: number; note?: string; tone?: VisualTone }[];
}

export interface ActionChipVisualSpec {
  kind: 'action_chip';
  title: string;
  label: string;
  action_id: string;
  description?: string;
  payload?: Record<string, unknown>;
}

export type IwbVisualSpec =
  | MetricsVisualSpec
  | StepsVisualSpec
  | ComparisonVisualSpec
  | BarsVisualSpec
  | ActionChipVisualSpec;

export type ContentSegment =
  | { type: 'text'; text: string }
  | { type: 'visual'; spec: IwbVisualSpec };

const VALID_TONES = new Set<VisualTone>(['accent', 'success', 'warning', 'danger']);
const VALID_STEP_STATUS = new Set(['done', 'active', 'pending']);

function cleanStr(value: unknown, maxLen: number): string {
  if (typeof value !== 'string') return '';
  let out = '';
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    out += code < 32 || code === 127 ? ' ' : value[i];
  }
  return out.replace(/\s+/g, ' ').trim().slice(0, maxLen);
}

function parseTone(value: unknown): VisualTone | undefined {
  if (typeof value !== 'string') return undefined;
  const lowered = value.trim().toLowerCase();
  if (lowered === 'positive') return 'success';
  if (lowered === 'negative') return 'danger';
  return VALID_TONES.has(lowered as VisualTone) ? (lowered as VisualTone) : undefined;
}

export function parseIwbVisual(rawJson: string): IwbVisualSpec | null {
  if (!rawJson || rawJson.length > 16_000) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    return null;
  }
  if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
  const obj = parsed as Record<string, unknown>;
  const rawKind = typeof obj.kind === 'string' ? obj.kind : typeof obj.type === 'string' ? obj.type : '';
  const kind = rawKind.trim().toLowerCase();
  const title = cleanStr(obj.title ?? obj.label, 100);
  const subtitle = cleanStr(obj.subtitle, 160) || undefined;

  if (kind === 'action_chip') {
    const label = cleanStr(obj.label ?? obj.title, 80);
    const actionId = cleanStr(obj.action_id, 64);
    if (!label || !actionId) return null;
    const payload =
      obj.payload && typeof obj.payload === 'object' && !Array.isArray(obj.payload)
        ? (obj.payload as Record<string, unknown>)
        : undefined;
    return {
      kind: 'action_chip',
      title: title || label,
      label,
      action_id: actionId,
      description: cleanStr(obj.description ?? obj.subtitle, 180) || undefined,
      payload,
    };
  }

  if (!title) return null;

  if (kind === 'metrics' && Array.isArray(obj.items)) {
    const items = obj.items
      .slice(0, 6)
      .map((entry) => {
        if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return null;
        const e = entry as Record<string, unknown>;
        const label = cleanStr(e.label, 64);
        const value = cleanStr(String(e.value ?? ''), 40);
        if (!label || !value) return null;
        return {
          label,
          value,
          delta: cleanStr(e.delta, 40) || undefined,
          tone: parseTone(e.tone),
        };
      })
      .filter((x): x is NonNullable<typeof x> => x !== null);
    return items.length > 0 ? { kind: 'metrics', title, subtitle, items } : null;
  }

  if (kind === 'steps') {
    const rawItems = Array.isArray(obj.items) ? obj.items : Array.isArray(obj.steps) ? obj.steps : [];
    const items = rawItems
      .slice(0, 8)
      .map((entry) => {
        if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return null;
        const e = entry as Record<string, unknown>;
        const stepTitle = cleanStr(e.title, 96);
        if (!stepTitle) return null;
        const rawStatus = typeof e.status === 'string' ? e.status.trim().toLowerCase() : 'pending';
        const status = (
          rawStatus === 'ready' ? 'active' : VALID_STEP_STATUS.has(rawStatus) ? rawStatus : 'pending'
        ) as 'done' | 'active' | 'pending';
        return {
          title: stepTitle,
          detail: cleanStr(e.detail, 200) || undefined,
          status,
        };
      })
      .filter((x): x is NonNullable<typeof x> => x !== null);
    return items.length > 0 ? { kind: 'steps', title, subtitle, items } : null;
  }

  if (kind === 'comparison' && Array.isArray(obj.columns)) {
    // Support Rust backend table format ({ columns: string[], rows: { label, values }[] })
    if (obj.columns.every((c) => typeof c === 'string') && Array.isArray(obj.rows)) {
      const colNames = (obj.columns as string[]).slice(0, 4).map((c) => cleanStr(c, 48));
      const columns = colNames.map((colTitle, colIdx) => ({
        title: colTitle,
        items: (obj.rows as Array<Record<string, unknown>>)
          .slice(0, 8)
          .map((row) => {
            const vals = Array.isArray(row.values) ? row.values : [];
            const val = cleanStr(String(vals[colIdx] ?? ''), 80);
            const rowLabel = cleanStr(row.label, 40);
            return colIdx === 0 ? val || rowLabel : val;
          })
          .filter(Boolean),
      }));
      return columns.some((c) => c.items.length > 0)
        ? { kind: 'comparison', title, subtitle, columns }
        : null;
    }

    const columns = obj.columns
      .slice(0, 4)
      .map((entry) => {
        if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return null;
        const e = entry as Record<string, unknown>;
        const colTitle = cleanStr(e.title, 64);
        if (!colTitle || !Array.isArray(e.items)) return null;
        const colItems = e.items
          .slice(0, 8)
          .map((item) => cleanStr(String(item), 140))
          .filter(Boolean);
        if (colItems.length === 0) return null;
        return {
          title: colTitle,
          badge: cleanStr(e.badge, 32) || undefined,
          tone: parseTone(e.tone),
          items: colItems,
        };
      })
      .filter((x): x is NonNullable<typeof x> => x !== null);
    return columns.length > 0 ? { kind: 'comparison', title, subtitle, columns } : null;
  }

  if (kind === 'bars') {
    const rawBars = Array.isArray(obj.items) ? obj.items : Array.isArray(obj.bars) ? obj.bars : [];
    const unit = cleanStr(obj.unit, 16) || undefined;
    const items = rawBars
      .slice(0, 8)
      .map((entry) => {
        if (!entry || typeof entry !== 'object' || Array.isArray(entry)) return null;
        const e = entry as Record<string, unknown>;
        const label = cleanStr(e.label, 64);
        const num = typeof e.value === 'number' ? e.value : Number(e.value);
        if (!label || !Number.isFinite(num) || num < 0) return null;
        return {
          label,
          value: num,
          note: cleanStr(e.note ?? e.formatted, 80) || undefined,
          tone: parseTone(e.tone),
        };
      })
      .filter((x): x is NonNullable<typeof x> => x !== null);
    return items.length > 0 ? { kind: 'bars', title, subtitle, unit, items } : null;
  }

  return null;
}

export function splitAssistantContent(content: string): ContentSegment[] {
  const regex = /```iwb-visual\s*([\s\S]*?)```/gi;
  const segments: ContentSegment[] = [];
  let lastIndex = 0;
  let match: RegExpExecArray | null = regex.exec(content);

  while (match !== null) {
    if (match.index > lastIndex) {
      const textChunk = content.slice(lastIndex, match.index).trim();
      if (textChunk) {
        segments.push({ type: 'text', text: textChunk });
      }
    }
    const parsed = parseIwbVisual(match[1].trim());
    if (parsed) {
      segments.push({ type: 'visual', spec: parsed });
    } else {
      segments.push({ type: 'text', text: match[0] });
    }
    lastIndex = match.index + match[0].length;
    match = regex.exec(content);
  }

  if (lastIndex < content.length) {
    const tail = content.slice(lastIndex).trim();
    if (tail) {
      segments.push({ type: 'text', text: tail });
    }
  }

  return segments.length > 0 ? segments : [{ type: 'text', text: content }];
}

function toneColorVar(tone: VisualTone = 'accent'): string {
  if (tone === 'success') return 'var(--success)';
  if (tone === 'warning') return 'var(--warning)';
  if (tone === 'danger') return 'var(--danger)';
  return 'var(--accent)';
}

interface IwbVisualBlockProps {
  spec: IwbVisualSpec;
  onExecuteAction?: (spec: ActionChipVisualSpec) => void;
}

export default function IwbVisualBlock({ spec, onExecuteAction }: IwbVisualBlockProps) {
  const [pendingConfirm, setPendingConfirm] = useState(false);
  const [executed, setExecuted] = useState(false);

  if (spec.kind === 'action_chip') {
    return (
      <div
        className="iwb-visual-card"
        role="region"
        aria-label={`Ação sugerida: ${spec.label}`}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-xs font-medium" style={{ color: 'var(--text)' }}>
            <Sparkles className="h-3.5 w-3.5 shrink-0" style={{ color: 'var(--accent)' }} />
            <span>{spec.label}</span>
          </div>
          {!pendingConfirm && !executed ? (
            <button
              type="button"
              onClick={() => setPendingConfirm(true)}
              className="inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium transition"
              style={{
                backgroundColor: 'var(--accent-soft)',
                color: 'var(--accent)',
                border: '1px solid var(--accent-ring)',
              }}
            >
              Revisar ação
              <ArrowRight className="h-3 w-3" />
            </button>
          ) : null}
          {executed ? (
            <span
              className="inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium"
              style={{ backgroundColor: 'var(--success-soft)', color: 'var(--success)' }}
            >
              <Check className="h-3 w-3" /> Aplicada
            </span>
          ) : null}
        </div>

        {spec.description ? (
          <p className="mt-1.5 text-xs" style={{ color: 'var(--muted)' }}>
            {spec.description}
          </p>
        ) : null}

        {pendingConfirm && !executed ? (
          <div
            className="mt-3 flex flex-wrap items-center justify-between gap-2 rounded-lg p-2.5 text-xs"
            style={{
              backgroundColor: 'var(--surface)',
              border: '1px solid var(--border-strong)',
            }}
          >
            <div className="flex items-center gap-1.5" style={{ color: 'var(--text-soft)' }}>
              <ShieldCheck className="h-4 w-4 shrink-0" style={{ color: 'var(--accent)' }} />
              <span>Confirmar execução desta ação na interface?</span>
            </div>
            <div className="flex items-center gap-1.5">
              <button
                type="button"
                onClick={() => setPendingConfirm(false)}
                className="inline-flex items-center gap-1 rounded-md px-2 py-1 text-xs font-medium"
                style={{
                  backgroundColor: 'var(--surface-2)',
                  color: 'var(--text-soft)',
                  border: '1px solid var(--border)',
                }}
              >
                <X className="h-3 w-3" /> Cancelar
              </button>
              <button
                type="button"
                onClick={() => {
                  setPendingConfirm(false);
                  setExecuted(true);
                  onExecuteAction?.(spec);
                }}
                className="inline-flex items-center gap-1 rounded-md px-2.5 py-1 text-xs font-semibold text-white"
                style={{ backgroundColor: 'var(--accent)' }}
              >
                <Check className="h-3 w-3" /> Confirmar
              </button>
            </div>
          </div>
        ) : null}
      </div>
    );
  }

  const Icon =
    spec.kind === 'metrics'
      ? Gauge
      : spec.kind === 'steps'
        ? ListChecks
        : spec.kind === 'comparison'
          ? Columns
          : BarChart3;

  return (
    <figure className="iwb-visual-card" aria-label={spec.title}>
      <figcaption className="mb-2.5 flex items-start gap-2">
        <span
          className="mt-0.5 grid h-6 w-6 shrink-0 place-items-center rounded-md"
          style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
          aria-hidden="true"
        >
          <Icon className="h-3.5 w-3.5" />
        </span>
        <div className="min-w-0">
          <div className="text-xs font-semibold" style={{ color: 'var(--text)' }}>
            {spec.title}
          </div>
          {spec.subtitle ? (
            <p className="text-[11px]" style={{ color: 'var(--muted)' }}>
              {spec.subtitle}
            </p>
          ) : null}
        </div>
      </figcaption>

      {spec.kind === 'metrics' && (
        <div className="grid grid-cols-2 gap-2">
          {spec.items.map((item, idx) => (
            <div
              key={`${item.label}-${idx}`}
              className="rounded-lg p-2.5"
              style={{
                backgroundColor: 'var(--surface)',
                border: '1px solid var(--border)',
              }}
            >
              <div className="text-[11px]" style={{ color: 'var(--muted)' }}>
                {item.label}
              </div>
              <div
                className="kpi-value mt-0.5 text-sm font-semibold"
                style={{ color: toneColorVar(item.tone) }}
              >
                {item.value}
              </div>
              {item.delta ? (
                <div className="mt-0.5 text-[11px]" style={{ color: 'var(--text-soft)' }}>
                  {item.delta}
                </div>
              ) : null}
            </div>
          ))}
        </div>
      )}

      {spec.kind === 'steps' && (
        <ol className="space-y-2">
          {spec.items.map((item, idx) => (
            <li key={`${item.title}-${idx}`} className="flex items-start gap-2 text-xs">
              <span
                className="mt-0.5 grid h-4 w-4 shrink-0 place-items-center rounded-full"
                style={{
                  color:
                    item.status === 'done'
                      ? 'var(--success)'
                      : item.status === 'active'
                        ? 'var(--accent)'
                        : 'var(--muted)',
                }}
                aria-hidden="true"
              >
                {item.status === 'done' ? (
                  <Check className="h-3 w-3" />
                ) : item.status === 'active' ? (
                  <CircleDot className="h-3 w-3" />
                ) : (
                  <Circle className="h-2.5 w-2.5" />
                )}
              </span>
              <div className="min-w-0">
                <div className="font-medium" style={{ color: 'var(--text)' }}>
                  {item.title}
                </div>
                {item.detail ? (
                  <p className="text-[11px]" style={{ color: 'var(--muted)' }}>
                    {item.detail}
                  </p>
                ) : null}
              </div>
            </li>
          ))}
        </ol>
      )}

      {spec.kind === 'comparison' && (
        <div className="grid gap-2 sm:grid-cols-2">
          {spec.columns.map((col, idx) => (
            <div
              key={`${col.title}-${idx}`}
              className="rounded-lg p-2.5 text-xs"
              style={{
                backgroundColor: 'var(--surface)',
                border: '1px solid var(--border)',
              }}
            >
              <div className="mb-1.5 flex items-center justify-between gap-2">
                <strong style={{ color: 'var(--text)' }}>{col.title}</strong>
                {col.badge ? (
                  <span
                    className="rounded-full px-2 py-0.5 text-[10px] font-medium"
                    style={{ backgroundColor: 'var(--accent-soft)', color: 'var(--accent)' }}
                  >
                    {col.badge}
                  </span>
                ) : null}
              </div>
              <ul className="space-y-1 text-[11px]" style={{ color: 'var(--text-soft)' }}>
                {col.items.map((item, itemIdx) => (
                  <li key={`${col.title}-${itemIdx}`}>• {item}</li>
                ))}
              </ul>
            </div>
          ))}
        </div>
      )}

      {spec.kind === 'bars' && (() => {
        const maxVal = Math.max(...spec.items.map((item) => item.value), 1);
        return (
          <div className="space-y-2">
            {spec.items.map((item, idx) => {
              const pct = Math.max(4, Math.min(100, Math.round((item.value / maxVal) * 100)));
              const formattedVal = item.note
                ? item.note
                : spec.unit === 'R$'
                  ? `R$ ${item.value.toLocaleString('pt-BR')}`
                  : spec.unit
                    ? `${item.value} ${spec.unit}`
                    : String(item.value);
              return (
                <div key={`${item.label}-${idx}`} className="space-y-1 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <span style={{ color: 'var(--text-soft)' }}>{item.label}</span>
                    <strong className="kpi-value" style={{ color: 'var(--text)' }}>
                      {formattedVal}
                    </strong>
                  </div>
                  <div className="iwb-visual-bar-track" aria-hidden="true">
                    <div
                      className="iwb-visual-bar-fill"
                      style={{ width: `${pct}%`, backgroundColor: toneColorVar(item.tone) }}
                    />
                  </div>
                </div>
              );
            })}
          </div>
        );
      })()}
    </figure>
  );
}
