import { useState } from 'react';
import { z } from 'zod';
import { Settings } from 'lucide-react';
import BacktestFormStepIndicator from './backtest-form/BacktestFormStepIndicator';
import ConfigurationStep from './backtest-form/ConfigurationStep';
import PeriodStep from './backtest-form/PeriodStep';
import ReviewStep from './backtest-form/ReviewStep';
import { BacktestFormProps, Step } from './backtest-form/types';

const configurationSchema = z.object({
  configName: z.string().min(1, 'Selecione um perfil de configuração.'),
  strategies: z.array(z.string()).min(1, 'Selecione ao menos uma estratégia.'),
});

const scenarioSchema = configurationSchema.extend({
  startDate: z.string().min(1, 'Informe a data inicial.'),
  endDate: z.string().optional(),
  initialCapital: z.number().min(1_000, 'Informe um capital inicial de pelo menos R$ 1.000.'),
}).superRefine((value, context) => {
  if (value.endDate && value.startDate > value.endDate) {
    context.addIssue({ code: 'custom', path: ['endDate'], message: 'A data final deve ser posterior à inicial.' });
  }
});

function firstIssue(result: z.SafeParseReturnType<unknown, unknown>): string | undefined {
  return result.success ? undefined : result.error.issues[0]?.message;
}

export default function BacktestForm({
  configs,
  selectedConfig,
  backtestRequest,
  onConfigChange,
  onRequestChange,
  onRunBacktest,
  isLoading,
}: BacktestFormProps) {
  const [currentStep, setCurrentStep] = useState<Step>(1);

  const nextStep = () => {
    setCurrentStep((current) => (current >= 3 ? current : ((current + 1) as Step)));
  };

  const previousStep = () => {
    setCurrentStep((current) => (current <= 1 ? current : ((current - 1) as Step)));
  };

  const configurationValidation = configurationSchema.safeParse({
    configName: selectedConfig?.name ?? '',
    strategies: backtestRequest.strategies ?? [],
  });
  const scenarioValidation = scenarioSchema.safeParse({
    configName: selectedConfig?.name ?? '',
    strategies: backtestRequest.strategies ?? [],
    startDate: backtestRequest.start_date ?? '',
    endDate: backtestRequest.end_date,
    initialCapital: backtestRequest.initial_capital,
  });
  const canProceedToStep2 = configurationValidation.success;
  const canProceedToStep3 = scenarioValidation.success;

  return (
    <div className="card">
      <div className="mb-6">
        <h2 className="text-xl font-semibold flex items-center">
          <Settings className="h-5 w-5 mr-2" />
          Configurar Backtest
        </h2>
        <p className="text-sm text-gray-600 dark:text-gray-400 mt-1">
          Configure em 3 passos simples a sua simulação de estratégias
        </p>
      </div>

      <BacktestFormStepIndicator currentStep={currentStep} />

      <div className="mt-6">
        {currentStep === 1 && (
          <ConfigurationStep
            configs={configs}
            selectedConfig={selectedConfig}
            backtestRequest={backtestRequest}
            onConfigChange={onConfigChange}
            onRequestChange={onRequestChange}
            onNext={nextStep}
            canProceed={canProceedToStep2}
            blockingReason={firstIssue(configurationValidation)}
            isLoading={isLoading}
          />
        )}

        {currentStep === 2 && (
          <PeriodStep
            backtestRequest={backtestRequest}
            onRequestChange={onRequestChange}
            onNext={nextStep}
            onPrevious={previousStep}
            canProceed={canProceedToStep3}
            blockingReason={firstIssue(scenarioValidation)}
            isLoading={isLoading}
          />
        )}

        {currentStep === 3 && (
          <ReviewStep
            selectedConfig={selectedConfig}
            backtestRequest={backtestRequest}
            onRequestChange={onRequestChange}
            onPrevious={previousStep}
            onRunBacktest={() => {
              if (scenarioValidation.success) onRunBacktest();
            }}
            canRun={canProceedToStep3}
            blockingReason={firstIssue(scenarioValidation)}
            isLoading={isLoading}
          />
        )}
      </div>
    </div>
  );
}
