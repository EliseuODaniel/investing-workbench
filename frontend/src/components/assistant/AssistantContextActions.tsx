import { HelpCircle, Sparkles } from 'lucide-react';
import { useAssistant } from './AssistantProvider';

interface AssistantContextActionsProps {
  subject: string;
  explainPrompt?: string;
  challengePrompt?: string;
  compact?: boolean;
}

export default function AssistantContextActions({
  subject,
  explainPrompt,
  challengePrompt,
  compact = false,
}: AssistantContextActionsProps) {
  const { openAssistant } = useAssistant();

  const defaultExplain =
    explainPrompt ??
    `Explique os números principais, riscos e premissas de "${subject}" em linguagem clara e objetiva.`;
  const defaultChallenge =
    challengePrompt ??
    `Questione a tese de "${subject}": quais vieses, custos, impostos ou cenários adversos podem inverter esta conclusão?`;

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      <button
        type="button"
        onClick={() => openAssistant(defaultExplain, true)}
        className={`inline-flex items-center gap-1.5 rounded-lg font-medium transition hover:opacity-90 ${
          compact ? 'px-2.5 py-1 text-xs' : 'px-3 py-1.5 text-xs'
        }`}
        style={{
          backgroundColor: 'var(--accent-soft)',
          color: 'var(--accent)',
          border: '1px solid var(--accent-ring)',
        }}
      >
        <Sparkles className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span>Explicar com IA</span>
      </button>
      <button
        type="button"
        onClick={() => openAssistant(defaultChallenge, true)}
        className={`inline-flex items-center gap-1.5 rounded-lg font-medium transition hover:opacity-90 ${
          compact ? 'px-2.5 py-1 text-xs' : 'px-3 py-1.5 text-xs'
        }`}
        style={{
          backgroundColor: 'var(--surface-2)',
          color: 'var(--text-soft)',
          border: '1px solid var(--border-strong)',
        }}
      >
        <HelpCircle className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
        <span>Questionar esta tese</span>
      </button>
    </div>
  );
}
