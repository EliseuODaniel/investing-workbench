export interface HelpTopic {
  id: string;
  title: string;
  summary: string;
  details?: string[];
}

export const HELP_TOPICS = {
  comparison: {
    id: 'comparison',
    title: 'Como funciona a comparação',
    summary:
      'Todas as alternativas recebem o mesmo capital, período e aportes. Assim, a diferença observada vem do comportamento de cada investimento.',
    details: [
      'O resultado é histórico e não é uma recomendação de compra.',
      'Impostos, liquidez e qualidade dos dados aparecem na área de metodologia do resultado.',
    ],
  },
  scenario: {
    id: 'scenario',
    title: 'Cenário da comparação',
    summary:
      'O cenário define quanto dinheiro entra no estudo e durante quanto tempo. A mesma regra será aplicada a todas as alternativas.',
    details: [
      'Capital inicial é o valor aplicado no primeiro dia.',
      'Aporte mensal é o valor adicional aplicado a cada mês.',
    ],
  },
  decisionProfile: {
    id: 'decision-profile',
    title: 'Perfil da decisão',
    summary:
      'O perfil muda a forma de organizar e explicar os resultados, mas não altera a simulação histórica.',
    details: [
      'Objetivo, prazo e necessidade de liquidez ajudam a destacar riscos relevantes para o seu contexto.',
      'O sistema não transforma esse perfil em recomendação de investimento.',
    ],
  },
  simulation: {
    id: 'simulation',
    title: 'O que é um backtest',
    summary:
      'Um backtest aplica regras de uma estratégia a dados históricos para observar como ela teria se comportado.',
    details: [
      'Um bom resultado passado não garante resultado futuro.',
      'Custos, impostos, liquidez e qualidade dos dados precisam ser considerados na leitura.',
    ],
  },
  results: {
    id: 'results',
    title: 'Como ler os resultados',
    summary:
      'Comece pelo retorno real e pelo drawdown. Depois confira o período, as premissas e a qualidade dos dados.',
    details: [
      'Retorno real desconta a inflação e ajuda a medir ganho de poder de compra.',
      'Drawdown é a maior queda desde um pico anterior durante o período.',
    ],
  },
  laboratory: {
    id: 'laboratory',
    title: 'Para que serve o Laboratório',
    summary:
      'O Laboratório reúne ferramentas técnicas de validação, otimização e planejamento que não são necessárias no fluxo básico.',
    details: [
      'Use Comparar para investimentos e Simular para testar uma estratégia pela primeira vez.',
      'Abra o Laboratório quando precisar investigar robustez, dados ou cenários especializados.',
    ],
  },
  wealthChart: {
    id: 'wealth-chart',
    title: 'Evolução do patrimônio',
    summary:
      'Cada curva mostra quanto o mesmo fluxo de dinheiro teria acumulado em cada alternativa ao longo do período.',
    details: [
      'A visão real desconta o IPCA; a nominal mostra os valores observados sem esse ajuste.',
      'Uma linha tracejada representa uma referência, não uma alternativa investível equivalente.',
    ],
  },
  riskReturn: {
    id: 'risk-return',
    title: 'Risco e retorno',
    summary:
      'O eixo horizontal mostra volatilidade e o vertical mostra retorno anualizado. Pontos mais à esquerda oscilaram menos.',
    details: [
      'Volatilidade mede variação, não todas as formas de risco.',
      'Compare também drawdown, liquidez, impostos e qualidade do produto.',
    ],
  },
  drawdown: {
    id: 'drawdown',
    title: 'Quedas do patrimônio',
    summary:
      'Drawdown mede quanto o patrimônio ficou abaixo do pico anterior. Quanto mais profunda a queda, maior a perda temporária observada.',
    details: [
      'O gráfico não mostra apenas o pior ponto: ele também ajuda a enxergar duração e recuperação.',
      'Quedas históricas não limitam o que pode acontecer no futuro.',
    ],
  },
  monteCarlo: {
    id: 'monte-carlo',
    title: 'Faixa de Monte Carlo',
    summary:
      'A faixa mostra resultados simulados entre cenários pessimistas e otimistas; a marca central representa a mediana.',
    details: [
      'A faixa expressa incerteza do modelo, não uma previsão garantida.',
      'O método e a quantidade de simulações devem ser conferidos antes de interpretar o resultado.',
    ],
  },
} satisfies Record<string, HelpTopic>;

export type HelpTopicKey = keyof typeof HELP_TOPICS;
