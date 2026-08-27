import * as Dialog from '@radix-ui/react-dialog';
import * as Tooltip from '@radix-ui/react-tooltip';
import { HelpCircle, X } from 'lucide-react';
import type { ReactNode } from 'react';
import { HELP_TOPICS, type HelpTopicKey } from '../../content/helpTopics';

interface DefinitionTooltipProps {
  label: string;
  children: ReactNode;
}

export function DefinitionTooltip({ label, children }: DefinitionTooltipProps) {
  return (
    <Tooltip.Provider delayDuration={450} skipDelayDuration={150}>
      <Tooltip.Root>
        <Tooltip.Trigger asChild>{children}</Tooltip.Trigger>
        <Tooltip.Portal>
          <Tooltip.Content
            sideOffset={6}
            className="z-[80] max-w-64 rounded-lg bg-gray-950 px-3 py-2 text-xs leading-5 text-white shadow-xl dark:bg-gray-100 dark:text-gray-950"
          >
            {label}
            <Tooltip.Arrow className="fill-gray-950 dark:fill-gray-100" />
          </Tooltip.Content>
        </Tooltip.Portal>
      </Tooltip.Root>
    </Tooltip.Provider>
  );
}

interface HelpTriggerProps {
  topic: HelpTopicKey;
  label?: string;
  compact?: boolean;
}

export function HelpTrigger({ topic, label = 'Ajuda', compact = false }: HelpTriggerProps) {
  const content = HELP_TOPICS[topic];

  return (
    <Dialog.Root>
      <DefinitionTooltip label={`Ajuda: ${content.title}`}>
        <Dialog.Trigger asChild>
          <button
            type="button"
            className={
              compact
                ? 'inline-flex h-8 w-8 items-center justify-center rounded-full text-gray-500 hover:bg-gray-100 hover:text-gray-900 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-gray-400 dark:hover:bg-gray-800 dark:hover:text-white'
                : 'inline-flex min-h-11 items-center gap-2 rounded-xl px-3 text-sm font-medium text-gray-600 hover:bg-gray-100 hover:text-gray-950 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-gray-300 dark:hover:bg-gray-800 dark:hover:text-white'
            }
            aria-label={`${label}: ${content.title}`}
          >
            <HelpCircle className="h-4 w-4" aria-hidden="true" />
            {compact ? null : label}
          </button>
        </Dialog.Trigger>
      </DefinitionTooltip>

      <Dialog.Portal>
        <Dialog.Overlay className="fixed inset-0 z-[70] bg-gray-950/35 backdrop-blur-[1px] data-[state=open]:animate-in" />
        <Dialog.Content className="fixed inset-x-0 bottom-0 z-[80] max-h-[85vh] overflow-y-auto rounded-t-3xl border border-gray-200 bg-white p-6 shadow-2xl focus:outline-none sm:inset-y-0 sm:left-auto sm:right-0 sm:max-h-none sm:w-[min(28rem,100vw)] sm:rounded-none sm:rounded-l-3xl dark:border-gray-700 dark:bg-gray-900">
          <div className="flex items-start justify-between gap-4">
            <div>
              <div className="text-xs font-semibold uppercase tracking-[0.16em] text-primary-700 dark:text-primary-300">
                Ajuda
              </div>
              <Dialog.Title className="mt-2 text-2xl font-semibold tracking-tight text-gray-950 dark:text-white">
                {content.title}
              </Dialog.Title>
            </div>
            <Dialog.Close asChild>
              <button
                type="button"
                className="grid h-11 w-11 shrink-0 place-items-center rounded-xl text-gray-500 hover:bg-gray-100 hover:text-gray-950 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:hover:bg-gray-800 dark:hover:text-white"
                aria-label="Fechar ajuda"
              >
                <X className="h-5 w-5" aria-hidden="true" />
              </button>
            </Dialog.Close>
          </div>
          <Dialog.Description className="mt-5 text-base leading-7 text-gray-700 dark:text-gray-200">
            {content.summary}
          </Dialog.Description>
          {content.details?.length ? (
            <ul className="mt-6 space-y-3 border-t border-gray-200 pt-5 text-sm leading-6 text-gray-600 dark:border-gray-700 dark:text-gray-300">
              {content.details.map((detail) => (
                <li key={detail} className="flex gap-3">
                  <span className="mt-2 h-1.5 w-1.5 shrink-0 rounded-full bg-primary-600" aria-hidden="true" />
                  <span>{detail}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
