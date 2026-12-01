## Why

O Denilson aprovou a direção "mais visual, menos texto" para o overlay (2026-11-30: "direção de arte aprovada, pode seguir com ela"). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). O audit de texto-para-visual (`design/preview/visual/`, branch `agent/visual-mockups`) mostrou onde um número grande, uma barra, um ícone ou um chip diz em um olhar o que hoje são parágrafos.

## What Changes

- Primitivos visuais reutilizáveis em `src/lib/`: `BigNumber`, `Chip`, `InfoTip` (o botão "i" que abre a nota), `RangeBar` (faixa p10–p90 em escala logarítmica compartilhada), `StackedBar`, `SlotGrid` (o "boneco" de equipamento), `StatBullet`, `Setting` e `InfoPanel`.
- **Craft:** comprar vs craftar vira dois números grandes com destaque no mais barato; cada plano ganha custo grande, ponto de risco com palavra, barra de faixa na escala compartilhada e ícones dos passos com "Ver passos"; notas de metodologia e avisos ficam atrás de um (i), com um chip de aviso quando os dados são de teste, antigos ou parciais; mods viram chips.
- **Build:** o equipamento vira o boneco (ícone por espaço, preço, cor e setas de necessidade de melhoria), com total grande, alternância Econômico/Recomendado/Ideal, barra empilhada de custo e detalhe ao clicar no espaço. A necessidade de melhoria vem das sugestões de melhoria já calculadas (só memória, nenhuma busca nova).
- **Guide, Upgrades, Wealth, Assistant, Settings:** as vitórias do audit (ícone por tipo de passo e nível em selo, medidor de ganho e barras de estatística, números-chave com variação, chips de status e perguntas sugeridas, ajuda de cada opção atrás de um (i), marcas de privacidade, barra de atalhos entre seções).
- Todas as cores vêm dos tokens de `src/theme.css`; cor nunca sozinha (sempre com palavra ou glifo); textos novos nos 7 idiomas.
- Fora de escopo: Price/Item (reconstruída por outra change) e a visão Filter do filtro de loot.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `overlay-shell`: requisitos de apresentação por painel.

## Impact

- `src/lib/*.svelte` (primitivos novos e painéis de Craft, Build, Guide, Upgrades, Wealth, Assistant, Settings), `src/lib/i18n/locales/*.ts`.
- Sem dependência nova, sem mudança de rede, de entrada no jogo ou de dados: só apresentação. O ícone do jogo por item equipado fica para quando o backend enviar a URL do ícone na build (hoje só há glifos).
