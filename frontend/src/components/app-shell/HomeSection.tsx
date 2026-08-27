import { ArrowRight, BarChart3, FlaskConical, History, Scale } from 'lucide-react';
import Button from '../ui/Button';
import Card from '../ui/Card';

interface HomeSectionProps {
  runsCount: number;
  workspaceCount: number;
  onOpenInvestments: () => void;
  onStartSimulation: () => void;
  onOpenResults: () => void;
  onOpenAdvanced: () => void;
}

interface TaskCardProps {
  title: string;
  description: string;
  action: string;
  icon: typeof Scale;
  onClick: () => void;
  primary?: boolean;
}

function TaskCard({ title, description, action, icon: Icon, onClick, primary }: TaskCardProps) {
  return (
    <Card className="flex min-h-60 flex-col rounded-2xl p-5 sm:p-6">
      <div
        className={`grid h-11 w-11 place-items-center rounded-xl ${
          primary
            ? 'bg-primary-100 text-primary-700 dark:bg-primary-900/50 dark:text-primary-200'
            : 'bg-gray-100 text-gray-700 dark:bg-gray-700 dark:text-gray-100'
        }`}
      >
        <Icon className="h-5 w-5" aria-hidden="true" />
      </div>
      <h2 className="mt-5 text-xl font-semibold text-gray-950 dark:text-white">{title}</h2>
      <p className="mt-2 flex-1 text-sm leading-6 text-gray-600 dark:text-gray-300">
        {description}
      </p>
      <Button
        variant={primary ? 'primary' : 'outline'}
        size="lg"
        onClick={onClick}
        className="mt-5 w-full justify-between"
      >
        {action}
        <ArrowRight className="h-4 w-4" aria-hidden="true" />
      </Button>
    </Card>
  );
}

export default function HomeSection({
  runsCount,
  workspaceCount,
  onOpenInvestments,
  onStartSimulation,
  onOpenResults,
  onOpenAdvanced,
}: HomeSectionProps) {
  return (
    <div className="space-y-8">
      <section className="max-w-3xl py-3 sm:py-6">
        <p className="text-sm font-semibold text-primary-700 dark:text-primary-300">
          Pesquisa financeira local e reproduzível
        </p>
        <h2 className="mt-3 text-3xl font-semibold tracking-tight text-gray-950 dark:text-white sm:text-4xl">
          O que você quer analisar agora?
        </h2>
        <p className="mt-4 text-base leading-7 text-gray-600 dark:text-gray-300">
          Comece por uma comparação direta, teste uma estratégia ou retome um resultado. As
          premissas e limitações continuam disponíveis quando você precisar aprofundar.
        </p>
      </section>

      <section className="grid gap-4 lg:grid-cols-3" aria-label="Ações principais">
        <TaskCard
          title="Comparar investimentos"
          description="Coloque carteiras, ativos e referências lado a lado usando o mesmo capital, período e aportes."
          action="Criar comparação"
          icon={Scale}
          onClick={onOpenInvestments}
          primary
        />
        <TaskCard
          title="Simular uma estratégia"
          description="Escolha uma configuração, revise os dados e execute um backtest com premissas explícitas."
          action="Abrir simulador"
          icon={BarChart3}
          onClick={onStartSimulation}
        />
        <TaskCard
          title="Consultar resultados"
          description="Encontre execuções anteriores, selecione estudos e compare resultados persistidos."
          action="Abrir biblioteca"
          icon={History}
          onClick={onOpenResults}
        />
      </section>

      <section className="grid gap-4 sm:grid-cols-[1fr_auto] sm:items-center">
        <div className="grid grid-cols-2 gap-3">
          <Card className="rounded-2xl p-4">
            <div className="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
              Resultados disponíveis
            </div>
            <div className="mt-2 text-2xl font-semibold text-gray-950 dark:text-white">{runsCount}</div>
          </Card>
          <Card className="rounded-2xl p-4">
            <div className="text-xs font-medium uppercase tracking-wide text-gray-500 dark:text-gray-400">
              Estudos salvos
            </div>
            <div className="mt-2 text-2xl font-semibold text-gray-950 dark:text-white">
              {workspaceCount}
            </div>
          </Card>
        </div>

        <Button variant="ghost" size="lg" onClick={onOpenAdvanced} className="justify-between sm:justify-center">
          <FlaskConical className="h-4 w-4" aria-hidden="true" />
          Abrir Laboratório
          <ArrowRight className="h-4 w-4" aria-hidden="true" />
        </Button>
      </section>
    </div>
  );
}
