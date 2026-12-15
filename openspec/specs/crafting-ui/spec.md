# crafting-ui Specification

## Purpose

Aba Craft: começar um plano de craft a partir do último item checado, de um slot da build ou de um item personalizado montado pelo jogador (base, nível e mods validados contra os dados da liga).

## Requirements

### Requirement: Escolher o que craftar

A aba Craft sem alvo SHALL mostrar três origens: o último item checado (padrão quando há um craftável), um espaço da build e um item personalizado. Escolher uma origem MUST só navegar, e o plano MUST rodar sozinho. A tela de plano MUST ter "Trocar item".

Código: `src/lib/CraftSources.svelte`, `src/lib/CraftPanel.svelte`, `src/App.svelte`

#### Scenario: Item recém-checado

- **WHEN** o jogador abre a aba Craft depois de checar um item raro
- **THEN** a origem "Último item checado" vem selecionada, com o nome do item e o botão de craftar

#### Scenario: Sem build

- **WHEN** nenhuma build foi importada e o jogador escolhe "Um espaço da minha build"
- **THEN** a tela diz que não há build e oferece abrir a aba Build

### Requirement: Item personalizado

O jogador SHALL poder montar um item: classe e tipo de base com busca, nível do item, mods do conjunto que a base e o nível permitem, tier de cada um e, opcionalmente, um mod fraturado ou profanado. O último item MUST ficar em memória enquanto o app roda.

Código: `src/lib/CraftCustom.svelte`, `src/lib/craftCustomStore.svelte.ts`, `crates/crafting/src/custom.rs`

#### Scenario: Montar e planejar

- **WHEN** o jogador escolhe uma Siege Crossbow nível 82, adiciona três mods e aperta Planejar
- **THEN** a tela de plano abre com esse alvo e planeja com o planner existente

#### Scenario: Voltar ao item

- **WHEN** o jogador volta com "Trocar item" para o item personalizado
- **THEN** a base, o nível e os mods continuam como ele deixou

### Requirement: Validação do alvo personalizado

O backend SHALL validar o alvo personalizado (base, nível, limite de prefixos e sufixos, grupos repetidos, mods e tiers que a base e o nível não dão, fraturado e profanado) e a tela MUST mostrar os problemas traduzidos, com Planejar desligado enquanto houver.

Código: `crates/crafting/src/custom.rs` (`validate_custom`), `src-tauri/src/crafting.rs` (`craft_validate_custom`)

#### Scenario: Sufixos demais

- **WHEN** o alvo pede quatro sufixos numa base de raro com três
- **THEN** a tela diz que há sufixos demais, quanto cabe e quanto o alvo tem

#### Scenario: Mesmo grupo

- **WHEN** o alvo tem dois tiers do mesmo mod
- **THEN** a tela diz que são do mesmo grupo e que o item não pode ter os dois
