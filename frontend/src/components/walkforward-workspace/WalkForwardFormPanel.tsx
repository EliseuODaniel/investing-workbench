import { Activity, Loader2 } from 'lucide-react';
import Button from '../ui/Button';
import FormField from '../ui/FormField';
import { WalkForwardFormPanelProps } from './types';

export default function WalkForwardFormPanel({
  draft,
  canSubmit,
  isExecuting,
  onUpdateDraft,
  onRun,
}: WalkForwardFormPanelProps) {
  return (
    <div className="space-y-4">
      <FormField
        label="Estratégias"
        hint="Separadas por vírgula ou linha."
      >
        {(id) => (
          <input
            id={id}
            value={draft.strategiesText}
            onChange={(event) => onUpdateDraft('strategiesText', event.target.value)}
            placeholder="Simple Martingale, Buy & Hold"
            className="form-input"
          />
        )}
      </FormField>

      <div className="grid grid-cols-3 gap-4">
        <FormField label="Linhas de treino">
          {(id) => (
            <input
              id={id}
              value={draft.trainDaysText}
              onChange={(event) => onUpdateDraft('trainDaysText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
        <FormField label="Linhas de teste">
          {(id) => (
            <input
              id={id}
              value={draft.testDaysText}
              onChange={(event) => onUpdateDraft('testDaysText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
        <FormField label="Passo">
          {(id) => (
            <input
              id={id}
              value={draft.stepDaysText}
              onChange={(event) => onUpdateDraft('stepDaysText', event.target.value)}
              className="form-input"
            />
          )}
        </FormField>
      </div>

      <Button
        type="button"
        variant="primary"
        onClick={onRun}
        disabled={!canSubmit || isExecuting}
      >
        {isExecuting ? (
          <Loader2 className="h-4 w-4 animate-spin" />
        ) : (
          <Activity className="h-4 w-4" />
        )}
        Executar Walk-Forward
      </Button>
    </div>
  );
}
