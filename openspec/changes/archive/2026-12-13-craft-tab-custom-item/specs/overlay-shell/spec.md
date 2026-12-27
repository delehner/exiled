## MODIFIED Requirements

### Requirement: Rotas da UI

A UI SHALL ser Svelte 5 sem SvelteKit. As rotas entre features SHALL ser definidas em `src/lib/nav.svelte.ts` (`price`, `build`, `guide`, `upgrades`, `craft`, `wealth`, `agent`, `settings`), e navegar MUST NOT disparar ação de servidor. A rota `craft` SHALL ter aba própria na barra de abas e alvo opcional: sem alvo mostra a tela para escolher o que craftar, com alvo abre o plano.

Código: `src/lib/nav.svelte.ts`, `src/App.svelte`

#### Scenario: Novo price check com a visão Build aberta

- **WHEN** a visão Build está aberta e chega um evento `check`
- **THEN** a visão Build fecha e o resultado do price check aparece

#### Scenario: Aba Craft sem alvo

- **WHEN** o jogador clica na aba Craft sem estar num plano
- **THEN** a tela mostra as origens (último item checado, espaço da build, item personalizado) e nenhum plano roda até ele escolher
