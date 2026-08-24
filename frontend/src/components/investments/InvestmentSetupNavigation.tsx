import Button from '../ui/Button';

export type InvestmentSetupStep = 'start' | 'scenario' | 'review';

interface InvestmentSetupNavigationProps {
  activeStep: InvestmentSetupStep;
  assetCount: number;
  isBusy: boolean;
  onStepChange: (step: InvestmentSetupStep) => void;
  onRun: () => void;
}

const previousStep: Partial<Record<InvestmentSetupStep, InvestmentSetupStep>> = {
  scenario: 'start',
  review: 'scenario',
};

const nextStep: Partial<Record<InvestmentSetupStep, InvestmentSetupStep>> = {
  start: 'scenario',
  scenario: 'review',
};

export default function InvestmentSetupNavigation({
  activeStep,
  assetCount,
  isBusy,
  onStepChange,
  onRun,
}: InvestmentSetupNavigationProps) {
  const canContinue = assetCount > 0 && !isBusy;
  const previous = previousStep[activeStep];
  const next = nextStep[activeStep];

  return (
    <nav
      aria-label="Navegação da montagem do estudo"
      className="sticky bottom-0 z-10 rounded-2xl border border-gray-200 bg-white/95 p-4 shadow-lg backdrop-blur dark:border-gray-700 dark:bg-gray-900/95"
    >
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="text-sm" role={assetCount === 0 ? 'alert' : 'status'} aria-live="polite">
          {assetCount === 0 ? (
            <span className="font-medium text-red-600 dark:text-red-300">
              Selecione pelo menos um comparativo para continuar.
            </span>
          ) : activeStep === 'review' ? (
            <span className="text-gray-600 dark:text-gray-300">
              {assetCount} comparativos prontos para gerar a análise.
            </span>
          ) : activeStep === 'scenario' ? (
            <span className="text-gray-600 dark:text-gray-300">
              Confira o cenário e avance para a revisão.
            </span>
          ) : (
            <span className="text-gray-600 dark:text-gray-300">
              Estudo montado; continue para definir o cenário.
            </span>
          )}
        </div>

        <div className="flex w-full gap-2 sm:w-auto">
          {previous ? (
            <Button
              variant="secondary"
              size="lg"
              className="flex-1 sm:flex-none"
              onClick={() => onStepChange(previous)}
            >
              Anterior
            </Button>
          ) : null}
          <Button
            size="lg"
            className="flex-1 sm:flex-none"
            disabled={!canContinue}
            onClick={() => {
              if (next) {
                onStepChange(next);
                return;
              }
              onRun();
            }}
          >
            {activeStep === 'review' ? (isBusy ? 'Comparando...' : 'Rodar estudo') : 'Continuar'}
          </Button>
        </div>
      </div>
    </nav>
  );
}
