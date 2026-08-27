import { Check } from 'lucide-react';
import clsx from 'clsx';

interface JourneyStep<T extends string> {
  id: T;
  label: string;
}

interface JourneyStepperProps<T extends string> {
  steps: JourneyStep<T>[];
  activeStep: T;
  onChange?: (step: T) => void;
  ariaLabel?: string;
}

export default function JourneyStepper<T extends string>({
  steps,
  activeStep,
  onChange,
  ariaLabel = 'Progresso',
}: JourneyStepperProps<T>) {
  const activeIndex = steps.findIndex((step) => step.id === activeStep);

  return (
    <nav aria-label={ariaLabel}>
      <ol className="grid grid-cols-3 gap-2">
        {steps.map((step, index) => {
          const isCurrent = index === activeIndex;
          const isComplete = index < activeIndex;
          const content = (
            <>
              <span className="sr-only">
                {isCurrent ? 'Etapa atual: ' : isComplete ? 'Etapa concluída: ' : 'Próxima etapa: '}
              </span>
              <span
                className={clsx(
                  'grid h-7 w-7 shrink-0 place-items-center rounded-full text-xs font-semibold',
                  isCurrent && 'bg-gray-950 text-white dark:bg-white dark:text-gray-950',
                  isComplete && 'bg-primary-100 text-primary-700 dark:bg-primary-900/50 dark:text-primary-200',
                  !isCurrent && !isComplete && 'bg-gray-100 text-gray-500 dark:bg-gray-800 dark:text-gray-400'
                )}
                aria-hidden="true"
              >
                {isComplete ? <Check className="h-4 w-4" /> : index + 1}
              </span>
              <span className="text-xs font-medium sm:text-sm">{step.label}</span>
            </>
          );

          return (
            <li key={step.id} aria-current={isCurrent ? 'step' : undefined}>
              {onChange && index <= activeIndex ? (
                <button
                  type="button"
                  onClick={() => onChange(step.id)}
                  className={clsx(
                    'flex min-h-11 w-full items-center justify-center gap-2 rounded-xl px-2 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500',
                    isCurrent ? 'text-gray-950 dark:text-white' : 'text-gray-600 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-gray-800'
                  )}
                >
                  {content}
                </button>
              ) : (
                <div className="flex min-h-11 items-center justify-center gap-2 rounded-xl px-2 text-gray-500 dark:text-gray-400">
                  {content}
                </div>
              )}
            </li>
          );
        })}
      </ol>
    </nav>
  );
}
