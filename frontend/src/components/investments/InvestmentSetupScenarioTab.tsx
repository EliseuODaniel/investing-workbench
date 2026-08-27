import { Wallet } from 'lucide-react';
import type { InvestmentCompareRequestPayload } from '../../types/api';
import { formatCurrency } from '../../lib/utils';
import InvestmentDecisionProfileForm from './InvestmentDecisionProfileForm';
import FormField from '../ui/FormField';
import { HelpTrigger } from '../ui/Help';

type InvestmentCompareRequestValue = InvestmentCompareRequestPayload[keyof InvestmentCompareRequestPayload];

interface InvestmentSetupScenarioTabProps {
  request: InvestmentCompareRequestPayload;
  investedTotal: number;
  hasFixedIncomeSelection: boolean;
  onDecisionProfileChange: (profile: InvestmentCompareRequestPayload['decision_profile']) => void;
  onRequestChange: (key: keyof InvestmentCompareRequestPayload, value: InvestmentCompareRequestValue) => void;
}

export default function InvestmentSetupScenarioTab({
  request,
  investedTotal,
  hasFixedIncomeSelection,
  onDecisionProfileChange,
  onRequestChange,
}: InvestmentSetupScenarioTabProps) {
  return (
    <section className="rounded-2xl border border-gray-200 bg-white p-5 sm:p-6 dark:border-gray-800 dark:bg-gray-900/60">
      <div className="flex items-center justify-between gap-3">
        <h3 className="flex items-center gap-2 text-lg font-semibold text-gray-950 dark:text-white">
          <Wallet className="h-4 w-4 text-blue-600 dark:text-blue-300" aria-hidden="true" />
          Qual cenário quer comparar?
        </h3>
        <HelpTrigger topic="scenario" compact />
      </div>
      <div className="mt-4 grid gap-4 md:grid-cols-2">
        <FormField label="Capital inicial">
          {(id) => (
            <input id={id} className="input-field" type="number" min="1000" step="100" value={request.initial_capital ?? 10000} onChange={(event) => onRequestChange('initial_capital', Number(event.target.value) || 0)} />
          )}
        </FormField>
        <FormField label="Aporte mensal">
          {(id) => (
            <input id={id} className="input-field" type="number" min="0" step="100" value={request.monthly_contribution ?? 0} onChange={(event) => onRequestChange('monthly_contribution', Number(event.target.value) || 0)} />
          )}
        </FormField>
        <FormField label="Data inicial">
          {(id) => (
            <input id={id} className="input-field" type="date" value={request.start_date ?? '2021-01-01'} onChange={(event) => onRequestChange('start_date', event.target.value)} />
          )}
        </FormField>
        <FormField label="Data final">
          {(id) => (
            <input id={id} className="input-field" type="date" value={request.end_date ?? ''} onChange={(event) => onRequestChange('end_date', event.target.value)} />
          )}
        </FormField>
      </div>
      <div className="mt-4 flex items-center justify-between gap-4 rounded-xl bg-gray-50 px-4 py-3 text-sm dark:bg-gray-800/70">
        <span className="text-gray-600 dark:text-gray-300">Total estimado de aportes</span>
        <strong className="text-gray-950 dark:text-white">{formatCurrency(investedTotal)}</strong>
      </div>

      <details className="group mt-4 rounded-xl border border-gray-200 dark:border-gray-700">
        <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between px-4 text-sm font-medium text-gray-700 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-gray-200">
          Personalizar a leitura <span className="text-xs font-normal text-gray-500">opcional</span>
        </summary>
        <div className="border-t border-gray-200 p-4 dark:border-gray-700">
          <InvestmentDecisionProfileForm profile={request.decision_profile} onChange={(profile) => onDecisionProfileChange(profile)} />
        </div>
      </details>

      {hasFixedIncomeSelection ? (
        <details className="group mt-4 rounded-xl border border-amber-200 bg-amber-50/50 dark:border-amber-900/50 dark:bg-amber-950/20">
          <summary className="flex min-h-12 cursor-pointer list-none items-center justify-between px-4 text-sm font-medium text-amber-900 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary-500 dark:text-amber-100">
            Opções de renda fixa <span className="text-xs font-normal">automático</span>
          </summary>
          <div className="grid gap-4 border-t border-amber-200 p-4 md:grid-cols-3 dark:border-amber-900/50">
            <label className="space-y-2 text-sm">
              <span className="font-medium text-gray-700 dark:text-gray-200">Modo de estudo</span>
              <select
                className="input-field"
                value={request.fixed_income_study_mode ?? 'auto'}
                onChange={(event) => onRequestChange('fixed_income_study_mode', event.target.value)}
              >
                <option value="auto">Automático</option>
                <option value="index_duration">Índice por duration</option>
                <option value="retail_treasury">Tesouro Direto real</option>
                <option value="both">Mostrar os dois</option>
              </select>
            </label>
            <label className="space-y-2 text-sm">
              <span className="font-medium text-gray-700 dark:text-gray-200">Visão tributária</span>
              <select
                className="input-field"
                value={request.fixed_income_tax_treatment ?? 'gross'}
                onChange={(event) =>
                  onRequestChange('fixed_income_tax_treatment', event.target.value)
                }
              >
                <option value="gross">Bruta</option>
                <option value="net">Líquida estimada</option>
                <option value="both">Líquida com bruto visível</option>
              </select>
            </label>
            <label className="space-y-2 text-sm">
              <span className="font-medium text-gray-700 dark:text-gray-200">Janelas móveis</span>
              <select
                className="input-field"
                value={request.fixed_income_window_frequency ?? 'monthly'}
                onChange={(event) =>
                  onRequestChange('fixed_income_window_frequency', event.target.value)
                }
              >
                <option value="monthly">Início mensal</option>
                <option value="daily">Início diário</option>
              </select>
            </label>
          </div>
        </details>
      ) : null}
    </section>
  );
}
