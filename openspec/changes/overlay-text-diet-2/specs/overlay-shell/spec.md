## ADDED Requirements

### Requirement: Telas enxutas, dicas no lugar de frases

Cada tela do overlay SHALL mostrar o essencial num relance, com estado em chips e o secundário num ícone, bloco recolhido ou dica. Todo botão de ícone MUST ter `aria-label` e foco visível. O aviso de privacidade MUST ficar visível em uma linha.

Código: `src/App.svelte`, `src/lib/PriceHero.svelte`, `src/lib/KindActions.svelte`, `src/lib/WealthStack.svelte`, `src/lib/CapturePanel.svelte`

#### Scenario: Preço de uma moeda

- **WHEN** o usuário confere uma moeda empilhada
- **THEN** a tela mostra o preço, "por unidade · pilha de N" e a fonte num chip, com a faixa e a explicação na dica; "Seu preço" aparece só como um lápis, "O que faz" começa recolhido e a Riqueza ocupa uma linha com ações em ícone

#### Scenario: Personagem não identificado

- **WHEN** o log não diz o personagem
- **THEN** a linha de status mostra o chip "Personagem ?" que abre o seletor de classe e nível, sem frase extra
