# Refatoração de UX para usuários iniciantes

Última atualização: `2026-08-27`

Status: implementada e validada em desktop e mobile.

## Resultado

A interface principal agora segue uma regra simples: mostrar somente o que o
usuário precisa decidir naquele momento. Explicações, metodologia e controles
técnicos continuam disponíveis, mas ficam atrás de ajuda, detalhes opcionais ou
no Laboratório.

O trabalho preservou os contratos quantitativos e a arquitetura React/Vite já
existente. Não houve reescrita do motor nem alteração das fórmulas de
comparação.

## Contrato de experiência

- Uma pergunta principal por tela.
- Uma ação primária visível por etapa.
- Três etapas nomeadas em `Comparar`: escolher, cenário e revisar.
- No máximo três estudos recomendados inicialmente; catálogo completo e busca
  aparecem sob demanda.
- Ajuda curta em tooltip e explicação completa em gaveta lateral ou folha
  inferior no celular.
- Controles avançados em disclosures marcados como opcionais.
- Resultado organizado em resumo, gráficos, interpretação e metodologia.
- Laboratório explicitamente separado do caminho de um usuário iniciante.

## Mudanças entregues

### Fundação compartilhada

- `PageHeader` padroniza título, descrição curta e ações.
- `JourneyStepper` comunica etapa atual, concluída e futura também para leitor
  de tela.
- `HelpTrigger` usa Radix Tooltip e Dialog com foco, teclado, portal e fechamento
  acessíveis.
- `ChartFrame` adiciona título, explicação curta, ajuda e tabela de dados aos
  gráficos.
- URLs como `?etapa=cenario`, `?etapa=revisao` e `?visao=resultado` preservam
  estado, recarga e histórico do navegador.

### Telas principais

- Início foi reduzido a três tarefas claras e indicadores compactos.
- Comparar removeu banners e blocos introdutórios duplicados; o caminho guiado
  virou uma sequência linear e o modo manual é uma escolha explícita.
- Simular abre diretamente na configuração em três passos; o catálogo técnico
  de estratégias fica opcional.
- Resultados abre diretamente no histórico e na comparação.
- Laboratório usa um seletor de ferramenta em vez de vários lançadores
  concorrentes.

### Visualização de dados

- Patrimônio: série temporal nominal ou ajustada pelo IPCA.
- Risco × retorno: dispersão de volatilidade anual contra CAGR real.
- Quedas: drawdown calculado a partir do pico acumulado de cada série.
- Monte Carlo: intervalo P5–P95, mediana e resultado observado; estratégias não
  são ligadas por uma linha categórica enganosa.
- Todo gráfico novo oferece valores exatos em tabela e descrição acessível.
- Moedas e percentuais usam formatação `pt-BR`.

## Referências de desenho

As decisões seguem os contratos publicados pelo
[WAI-ARIA para tooltips](https://www.w3.org/WAI/ARIA/apg/patterns/tooltip/),
[GOV.UK para detalhes progressivos](https://design-system.service.gov.uk/components/details/),
[Radix Tooltip](https://www.radix-ui.com/primitives/docs/components/tooltip),
[Radix Dialog](https://www.radix-ui.com/primitives/docs/components/dialog),
[Recharts Accessibility](https://recharts.github.io/en-US/guide/accessibility/)
e [Playwright com axe](https://playwright.dev/docs/accessibility-testing).

## Validação

O gate desta entrega cobre:

```bash
cd frontend
npm run validate
PLAYWRIGHT_PORT=4187 npm run e2e
```

O E2E executa os fluxos de comparação, simulação e resultados em Chromium
desktop e mobile, testa rotas diretas e audita todas as rotas primárias com axe
WCAG A/AA. A porta é configurável para não reutilizar acidentalmente outro
servidor local.

O backend também permanece coberto pela suíte completa, incluindo comparação
de investimentos e Monte Carlo.
