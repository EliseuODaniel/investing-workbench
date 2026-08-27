import type { ReactNode } from 'react';
import type { HelpTopicKey } from '../../content/helpTopics';
import { HelpTrigger } from '../ui/Help';

interface ChartFrameProps {
  title: string;
  subtitle: string;
  topic?: HelpTopicKey;
  children: ReactNode;
  dataTable?: ReactNode;
  footer?: ReactNode;
}

export default function ChartFrame({
  title,
  subtitle,
  topic,
  children,
  dataTable,
  footer,
}: ChartFrameProps) {
  return (
    <figure className="rounded-2xl border border-gray-200 bg-white p-4 sm:p-5 dark:border-gray-800 dark:bg-gray-900/60">
      <figcaption className="flex items-start justify-between gap-4">
        <div>
          <h4 className="text-base font-semibold text-gray-950 dark:text-white">{title}</h4>
          <p className="mt-1 text-sm leading-5 text-gray-500 dark:text-gray-400">{subtitle}</p>
        </div>
        {topic ? <HelpTrigger topic={topic} compact /> : null}
      </figcaption>
      <div className="mt-4">{children}</div>
      {footer ? <div className="mt-4">{footer}</div> : null}
      {dataTable ? (
        <details className="mt-4 border-t border-gray-200 pt-3 dark:border-gray-800">
          <summary className="cursor-pointer text-sm font-medium text-primary-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-primary-300">
            Ver dados do gráfico
          </summary>
          <div className="mt-3 overflow-x-auto">{dataTable}</div>
        </details>
      ) : null}
    </figure>
  );
}
