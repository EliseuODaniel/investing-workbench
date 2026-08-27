import { useId, useRef, type KeyboardEvent, type ReactNode } from 'react';
import clsx from 'clsx';

export interface TabOption<T extends string = string> {
  id: T;
  label: string;
  badge?: string | number;
  icon?: ReactNode;
}

export interface TabsProps<T extends string = string> {
  tabs: TabOption<T>[];
  activeTab: T;
  onChange: (tab: T) => void;
  variant?: 'pill' | 'underline';
  ariaLabel?: string;
  id?: string;
}

interface TabPanelProps<T extends string = string> {
  tabsId: string;
  tabId: T;
  activeTab: T;
  children: ReactNode;
  className?: string;
}

export function TabPanel<T extends string = string>({
  tabsId,
  tabId,
  activeTab,
  children,
  className,
}: TabPanelProps<T>) {
  return (
    <section
      id={`${tabsId}-panel-${tabId}`}
      role="tabpanel"
      aria-labelledby={`${tabsId}-tab-${tabId}`}
      hidden={activeTab !== tabId}
      tabIndex={0}
      className={className}
    >
      {activeTab === tabId ? children : null}
    </section>
  );
}

export default function Tabs<T extends string = string>({
  tabs,
  activeTab,
  onChange,
  variant = 'pill',
  ariaLabel = 'Navegação por abas',
  id,
}: TabsProps<T>) {
  const generatedId = useId().replace(/:/g, '');
  const instanceId = id ?? generatedId;
  const tabRefs = useRef<Array<HTMLButtonElement | null>>([]);
  const tabDomId = (id: string) => `${instanceId}-tab-${id}`;

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    let nextIndex: number | null = null;
    if (event.key === 'ArrowRight') {
      nextIndex = (index + 1) % tabs.length;
    } else if (event.key === 'ArrowLeft') {
      nextIndex = (index - 1 + tabs.length) % tabs.length;
    } else if (event.key === 'Home') {
      nextIndex = 0;
    } else if (event.key === 'End') {
      nextIndex = tabs.length - 1;
    }
    if (nextIndex !== null) {
      event.preventDefault();
      onChange(tabs[nextIndex].id);
      tabRefs.current[nextIndex]?.focus();
    }
  }

  if (variant === 'underline') {
    return (
      <div className="border-b border-gray-200 dark:border-gray-700">
        <div role="tablist" aria-label={ariaLabel} className="-mb-px flex flex-wrap gap-x-8">
          {tabs.map((tab, index) => {
            const isActive = tab.id === activeTab;
            return (
              <button
                key={tab.id}
                id={tabDomId(tab.id)}
                ref={(element) => {
                  tabRefs.current[index] = element;
                }}
                type="button"
                role="tab"
                aria-selected={isActive}
                aria-controls={id ? `${instanceId}-panel-${tab.id}` : undefined}
                tabIndex={isActive ? 0 : -1}
                onClick={() => onChange(tab.id)}
                onKeyDown={(event) => handleKeyDown(event, index)}
                className={clsx(
                  'flex items-center gap-2 border-b-2 py-3 text-sm font-medium transition-colors',
                  isActive
                    ? 'border-primary-500 text-primary-600 dark:text-primary-400'
                    : 'border-transparent text-gray-500 hover:border-gray-300 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-200 dark:hover:border-gray-600'
                )}
              >
                {tab.icon}
                {tab.label}
                {tab.badge !== undefined && (
                  <span className="rounded-full bg-gray-100 px-2 py-0.5 text-xs text-gray-600 dark:bg-gray-700 dark:text-gray-200">
                    {tab.badge}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>
    );
  }

  return (
    <div role="tablist" aria-label={ariaLabel} className="flex flex-wrap gap-2">
      {tabs.map((tab, index) => {
        const isActive = tab.id === activeTab;
        return (
          <button
            key={tab.id}
            id={tabDomId(tab.id)}
            ref={(element) => {
              tabRefs.current[index] = element;
            }}
            type="button"
            role="tab"
            aria-selected={isActive}
            aria-controls={id ? `${instanceId}-panel-${tab.id}` : undefined}
            tabIndex={isActive ? 0 : -1}
            onClick={() => onChange(tab.id)}
            onKeyDown={(event) => handleKeyDown(event, index)}
            className={clsx(
              'flex items-center rounded-full border px-4 py-2 text-sm font-medium transition-colors',
              isActive
                ? 'border-gray-900 bg-gray-900 text-white dark:border-gray-100 dark:bg-gray-100 dark:text-gray-900'
                : 'border-gray-200 bg-white text-gray-600 hover:border-gray-300 hover:text-gray-900 dark:border-gray-700 dark:bg-gray-800 dark:text-gray-300 dark:hover:border-gray-600 dark:hover:text-gray-100'
            )}
          >
            {tab.icon}
            {tab.label}
            {tab.badge !== undefined && (
              <span
                className={clsx(
                  'ml-2 rounded-full px-2 py-0.5 text-xs',
                  isActive
                    ? 'bg-white/20 text-white dark:bg-gray-900/15 dark:text-gray-900'
                    : 'bg-gray-100 text-gray-600 dark:bg-gray-700 dark:text-gray-200'
                )}
              >
                {tab.badge}
              </span>
            )}
          </button>
        );
      })}
    </div>
  );
}
