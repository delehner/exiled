## ADDED Requirements

### Requirement: Alvo ampliado: pelo menos N de um conjunto de mods

Um alvo de craft SHALL poder pedir "pelo menos N dos mods {A, B, …}", cada membro com tier ou valor mínimo opcionais; o planner MUST tratar o acerto em qualquer membro como progresso do grupo (sucesso, política, MDP, simulação e diagrama). Um mod avulso é um grupo de um com N = 1, e alvos salvos sem grupos SHALL continuar carregando como antes.

Código: `crates/domain/src/craft.rs` (`CraftGroup`), `crates/crafting/src/{target,engine,lumped,model,evaluate,domain}.rs`

#### Scenario: Duas resistências elementais quaisquer

- **WHEN** o alvo pede 2 de {fogo, gelo, raio} em vez de fogo + gelo
- **THEN** o custo esperado do melhor plano não é maior que o do alvo estreito, e é menor quando o conjunto é maior que o pedido

#### Scenario: Um mod só serve a um espaço

- **WHEN** o alvo pede fogo e mais 1 de {fogo, gelo}
- **THEN** ele equivale a fogo + gelo: o mesmo mod de fogo não cumpre os dois espaços

#### Scenario: Alvo antigo

- **WHEN** um alvo salvo sem o campo de grupos é carregado
- **THEN** ele carrega sem grupos e planeja como antes

#### Scenario: N maior que os mods possíveis

- **WHEN** o grupo pede 3 mods e os membros marcados só têm 2 grupos de mods distintos
- **THEN** o planner recusa com a mensagem de que só 2 podem sair juntos, e o item próprio mostra o motivo

### Requirement: Cada mod conta para um espaço só

Cada mod do item SHALL contar para no máximo um espaço do alvo ampliado (emparelhamento, nunca contado duas vezes); dois mods do mesmo grupo de mods não saem juntos, então um grupo que pede mais mods que os grupos de mods distintos dos membros MUST ser recusado com motivo.

Código: `crates/crafting/src/engine.rs` (`assign_slots`), `crates/crafting/src/domain.rs`

#### Scenario: Um mod de resistência a todas

- **WHEN** um mod que dá todas as resistências elementais é o único mod do item e o alvo pede 2 de {fogo, gelo, raio}
- **THEN** ele cumpre um espaço só, não os dois

#### Scenario: Híbrido num alvo com grupo

- **WHEN** o alvo tem qualquer grupo ampliado (mesmo de um só mod) e um mod híbrido cumpriria dois requisitos
- **THEN** o híbrido conta uma vez só, para um espaço; em alvos sem grupo ele continua cumprindo os dois requisitos simples

#### Scenario: Espaços que não cabem

- **WHEN** os espaços do alvo (mods simples e grupos) não podem ser preenchidos por mods diferentes, por exemplo um grupo {fogo, gelo} em que fogo não rola, ao lado de um gelo simples
- **THEN** o planner devolve o motivo traduzido (grupo com poucos mods, contagem fora de 1 a 6, grupos demais ou espaços sem mods suficientes), a tela marca o chip do grupo, oferece reduzir a contagem ou planejar sem o grupo, e o botão Planejar espera enquanto o editor mostra a contagem acima do possível

### Requirement: Predefinições derivadas dos dados

As predefinições de grupos SHALL ser derivadas das tags e dos ids de stat dos mods do pool da base no item level, nunca de uma lista de mods escrita à mão. Uma predefinição só aparece com pelo menos dois mods, lista exatamente os mods do pool que inclui, e o jogador pode desmarcar membros.

Código: `crates/crafting/src/presets.rs`, `src-tauri/src/crafting.rs` (`craft_presets`)

#### Scenario: Resistência elemental

- **WHEN** o pool da base tem fogo, gelo, raio e caos
- **THEN** "resistência elemental" lista fogo, gelo e raio, e "qualquer resistência" lista também caos

### Requirement: Busca de compra do alvo ampliado

Com um alvo ampliado, a busca de preço de compra do Craft SHALL pedir cada grupo como um grupo `count` da API de trade (`min` = N, os stats dos membros) mais os stats avulsos, para que os anúncios casem com o que o craft aceitaria; continua uma busca e um fetch, só no clique do jogador.

Código: `crates/pricing/src/{filters,trade/query}.rs`, `src-tauri/src/crafting.rs` (`craft_buy_price`)

#### Scenario: Dois de três resistências

- **WHEN** o alvo pede 2 de {fogo, gelo, raio} e vida
- **THEN** a consulta tem o grupo `and` com vida e um grupo `count` com `min` 2 e os três stats; um membro fora da lista de stats é pulado e o `min` não passa do que sobrou

### Requirement: Editor de alvo ampliado no Craft

Cada chip do alvo (item próprio, espaço da build ou item checado) SHALL poder ser ampliado: escolher predefinição ou marcar mods do pool e o N, com tier opcional; o grupo SHALL aparecer como um chip ("2× Resistência elemental (qualquer)") que abre o editor ao clicar, com texto nos 7 idiomas e só tokens do tema.

Código: `src/lib/CraftPanel.svelte`, `src/lib/CraftGroupEditor.svelte`, `src/lib/craftGroups.ts`

#### Scenario: Ampliar um chip

- **WHEN** o jogador amplia o chip "Adds # to # Physical Damage"
- **THEN** o chip vira o grupo da predefinição que o lista, com todos os membros marcados e N = 1, e o editor abre
