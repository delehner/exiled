## Why

Mesmo depois da change `overlay-text-diet`, o Denilson ainda achou o overlay poluído: "o overlay em si tá com muito texto... podemos incluir tooltips em vez de texto em tudo. Fica muito poluído" (a primeira passada ele achou "infinitamente melhor sem todo aquele texto"). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). A meta é cada tela parecer a árvore de passivos que ele elogiou: um olhar mostra o número ou a ação essencial, e tudo explicativo ou secundário fica numa dica ou num bloco recolhido.

## What Changes

- Linha de status única (chips de nível, zona e personagem); "Definir classe e nível" vira um botão de lápis com `aria-label`; o aviso "Personagem mudou" vira uma pílula com a ação "Abrir Build".
- Tela de preço: preço, "por unidade · pilha de N" e uma linha de fonte em chip; a faixa e a explicação ficam na dica da fonte; "Seu preço" recolhe atrás de um lápis que abre o campo na própria linha; "O que faz" começa recolhido; "Só no clique" vira dica ao lado das ações; Riqueza vira uma linha com ações em ícone (`=`, `+`, confirmar).
- Ações de item (`KindActions`) numa linha: slot e ações em ícone com `aria-label` e `title`.
- Captura de equipamento, comparação de equipamento e custo da build: nome, idade da captura e "tiers iguais" em chips; "esquecer" vira ícone; as dicas dos títulos ficam na linha do título.
- Dicas soltas em linha própria (Guia, Riqueza, Configurações) sobem para a linha do título.
- Chaves de i18n que perderam o uso removidas; chave nova `app.charSwitch.short` nos 7 idiomas.
- Ferramenta de preview: `?item=omen` (item de moeda precificado com alvo de Riqueza) para conferir a tela de preço.

## Impact

Só a UI (`src/`, textos i18n, mock do preview em `design/preview/`). Nenhum comando, evento nem dado novo; o comportamento não muda, só a apresentação. Avisos de privacidade continuam visíveis em uma linha e os termos da telemetria ficam inteiros.
