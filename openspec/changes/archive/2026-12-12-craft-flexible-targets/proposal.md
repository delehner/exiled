## Why

O Denilson pediu, na área de Craft, que alguns mods possam ser mais amplos, por exemplo resistências: muitas vezes acertar uma resistência, mesmo que não seja exatamente a que ele queria, já serve para o craft; o mesmo vale para dano, habilidades e outros mods. Hoje cada alvo é um mod específico, então "fogo + gelo" custa muito mais que "2 resistências elementais quaisquer", que é o que ele realmente aceita. Pedido por ele explicitamente, portanto conta como change aprovada.

## What Changes

- **Alvo como grupo de requisitos.** Um alvo passa a poder ser "pelo menos N de {mod A, mod B, …}", cada membro com tier ou valor mínimo opcionais (`CraftTarget.groups`, `CraftGroup`). Um mod avulso é um grupo de um com N = 1: alvos e configurações antigos continuam carregando, sem o campo novo.
- **Predefinições** (`craft_presets`) derivadas dos dados do pool (tags e ids de stat dos mods), nunca de listas escritas à mão: resistência elemental, qualquer resistência (caos incluído), atributo, dano fixo elemental, dano fixo de qualquer tipo, níveis de habilidade, % de dano elemental, % de dano, vida e escudo de energia, defesas, crítico. Um grupo lista exatamente os mods do pool que inclui, e o jogador desmarca membros.
- **Planner.** Predicado de sucesso, busca de política, estado do MDP, simulação e diagrama tratam o acerto em qualquer membro como progresso do grupo. Cada grupo vira N espaços iguais (cada um aceita qualquer membro) e cada mod do item ocupa no máximo um espaço, por emparelhamento (nunca contado duas vezes); dois mods do mesmo grupo de mods não saem juntos, então N não passa dos grupos de mods distintos dos membros. Alvos sem grupo mantêm a contagem anterior (um mod híbrido que cumpre dois requisitos simples cumpre os dois).
- **Interface.** No editor do alvo do Craft (item próprio e alvos de build ou espaço), cada chip pode ser ampliado: escolher predefinição ou marcar alternativas do pool e o N; o grupo vira um chip ("2× Resistência elemental (qualquer)") que abre o editor ao clicar. Textos nos 7 idiomas.
- **Busca de compra.** Para um alvo ampliado, a busca de preço de compra usa o grupo `count` da API de trade (`type: count`, `min: N`, com os stats dos membros), para a comparação comprar × craftar aceitar o mesmo que o craft.
- Sem dependência nova; sem requisição nova (a busca de compra continua sendo uma busca e um fetch por clique).

## Capabilities

### Modified Capabilities

- `crafting-planner`: requisitos adicionados abaixo.

## Impact

- `crates/domain/src/craft.rs`, `crates/crafting/src/{target,engine,lumped,model,evaluate,domain,custom,presets,guide,strategies,lib}.rs`, `crates/pricing/src/{filters,lib,trade}`, `src-tauri/src/{crafting,lib}.rs`, `src/lib/{CraftPanel,CraftGroupEditor,CraftCustom}.svelte`, `src/lib/{craftGroups,domain}.ts`, 7 catálogos de i18n, testes.
- Inegociáveis: nada é lido do jogo nem enviado a ele; a busca de compra segue só no clique do jogador (ADR 0005).
