import type { ReactNode } from 'react';
import type { HelpTopicKey } from '../../content/helpTopics';
import AssistantContextActions from '../assistant/AssistantContextActions';
import { HelpTrigger } from '../ui/Help';

interface ChartFrameProps {
  title: string;
  subtitle: string;
  topic?: HelpTopicKey;
  children: ReactNode;
  dataTable?: ReactNode;
  footer?: ReactNode;
  hideAiActions?: boolean;
}

export default function ChartFrame({
  title,
  subtitle,
  topic,
  children,
  dataTable,
  footer,
  hideAiActions = false,
}: ChartFrameProps) {
  return (
    <figure className="iwb-surface rounded-2xl p-4 sm:p-5">
      <figcaption className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0">
          <h4 className="text-base font-semibold" style={{ color: 'var(--text)' }}>
            {title}
          </h4>
          <p className="prose-measure mt-1 text-sm leading-5" style={{ color: 'var(--muted)' }}>
            {subtitle}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {!hideAiActions ? <AssistantContextActions subject={title} compact /> : null}
          {topic ? <HelpTrigger topic={topic} compact /> : null}
        </div>
      </figcaption>
      <div className="mt-4">{children}</div>
      {footer ? <div className="mt-4">{footer}</div> : null}
      {dataTable ? (
        <details
          className="mt-4 pt-3"
          style={{ borderTop: '1px solid var(--border)' }}
        >
          <summary
            className="cursor-pointer text-sm font-medium focus-visible:outline-none"
            style={{ color: 'var(--accent)' }}
          >
            Ver dados do gráfico
          </summary>
          <div className="mt-3 overflow-x-auto">{dataTable}</div>
        </details>
      ) : null}
    </figure>
  );
}
