# item-kinds Specification

## Purpose

Classificação do item lido pelo F2 (equipamento, frasco, charm, joia, currency, omen, runa, gemas, waystone, tablet e outros) e as ações que o item view mostra para cada tipo: usar como item atual do personagem, definir como alvo da build num slot, comparar gemas com os grupos de skill da build e mostrar o que runas e omens fazem.

## Requirements

### Requirement: Classificação por tipo de item

O app SHALL classificar o item lido pelo F2 (a linha `Item Class:` e o item do parser) num tipo copiável (equipamento, frasco, joia, moeda, runa, gema, waystone, tablet e os demais) ou em desconhecido. O F2 MUST continuar sendo um único Ctrl+C por aperto manual e uma leitura da área de transferência, sem ler tela ou memória.

Código: `crates/domain/src/kind.rs` (`classify`), `src-tauri/src/targets.rs` (`classify_item`)

#### Scenario: Gema não lapidada

- **WHEN** o item copiado tem `Item Class: Uncut Skill Gems`
- **THEN** o tipo é gema de habilidade e o item é marcado como não lapidado

#### Scenario: Classe desconhecida

- **WHEN** o item tem uma classe que nenhuma regra conhece
- **THEN** o tipo é desconhecido

### Requirement: Ações por tipo

A view do item SHALL mostrar só as ações do tipo do item, e, no aperto, ver o preço SHALL vir ligado por padrão desde o 1.0.2 (ADR 0016), para qualquer tipo de item; as outras ações automáticas do aperto MUST continuar desligadas por padrão.

Código: `crates/domain/src/kind.rs` (`ItemKind::actions`), `src/lib/ItemHub.svelte`, `src/lib/KindActions.svelte`

#### Scenario: Equipamento

- **WHEN** o item é um anel
- **THEN** a view oferece preço, filtros, anúncios, craft, comprar, usar como item atual e alvo da build

#### Scenario: Gema

- **WHEN** o item é uma gema de habilidade
- **THEN** a view oferece preço, nível e qualidade, "a build usa esta gema?" e adicionar à build

#### Scenario: Runa

- **WHEN** o item é uma runa, um núcleo de alma ou um presságio
- **THEN** a view oferece preço e "o que faz", sem craft

#### Scenario: Moeda

- **WHEN** o item é um Divine Orb
- **THEN** a view oferece preço e atualizar Wealth, sem craft nem anúncios

#### Scenario: Item não copiável

- **WHEN** o item lido é de um tipo desconhecido
- **THEN** a view mostra a nota de que o F2 só identifica itens

### Requirement: Usar como meu item atual

"Usar como meu item atual" SHALL gravar o último item lido no slot escolhido do personagem ativo no GearStore, como uma captura de um slot; o seletor de slot SHALL vir com os slots válidos para a classe (os dois anéis, os dois conjuntos de arma). A ação MUST NOT enviar outro Ctrl+C nem ler a área de transferência.

Código: `crates/domain/src/capture.rs` (`GearStore::use_item`), `src-tauri/src/targets.rs` (`use_as_current`)

#### Scenario: Anel no slot 2

- **WHEN** há dois personagens com equipamento salvo e o jogador usa um anel no Anel 2
- **THEN** só o personagem ativo muda, só o Anel 2, e houve uma única leitura

#### Scenario: Sem captura anterior

- **WHEN** nenhum equipamento foi capturado e o jogador usa um item como atual
- **THEN** o registro do personagem é criado na hora (o do log, o escolhido ou o digitado na própria view) e o item é salvo no slot

#### Scenario: Armas de duas mãos

- **WHEN** o item é uma besta, um arco ou outra arma de duas mãos
- **THEN** só os slots de arma principal são oferecidos, e o primeiro vazio vem escolhido

#### Scenario: Slot que não serve

- **WHEN** o jogador tenta usar um anel no Elmo
- **THEN** a ação é recusada

### Requirement: Alvo da build neste slot

"Definir como alvo da build neste slot" SHALL guardar localmente o item como o desejado da build no slot, por cima do item do PoB, e alimentar Comparar, Upgrades e Craft; "Restaurar PoB" SHALL devolver o slot ao item do PoB.

Código: `crates/domain/src/capture.rs` (`BuildTargets`), `src-tauri/src/builds.rs` (`set_targets`, `Builds::active`), `src-tauri/src/targets.rs`

#### Scenario: Sem novo Ctrl+C

- **WHEN** o jogador define o alvo da build ou usa o item como atual
- **THEN** não há leitura da área de transferência nem Ctrl+C: o item é o do último aperto

#### Scenario: Outra build

- **WHEN** o jogador importa outra build
- **THEN** os alvos e as gemas locais da build anterior ficam inativos, e voltam se ela for importada de novo

#### Scenario: Definir e restaurar

- **WHEN** o jogador define um elmo como alvo e depois restaura
- **THEN** a build mostra o elmo escolhido enquanto vale e o do PoB depois

### Requirement: Gemas e a build

Para uma gema lapidada, a view SHALL mostrar nível e qualidade e dizer se algum grupo de habilidade da build importada a usa (como habilidade ou suporte); "Adicionar à build" SHALL guardar uma entrada local de habilidade quando ela não está lá.

Código: `crates/build/src/summary.rs` (`BuildSummary::gem_uses`), `src-tauri/src/targets.rs` (`gem_in_build`, `add_gem_to_build`)

#### Scenario: Adicionar gema sem novo Ctrl+C

- **WHEN** o jogador adiciona a gema à build
- **THEN** não há leitura da área de transferência nem Ctrl+C

#### Scenario: Gema que a build usa

- **WHEN** a gema é "Lightning Arrow" e um grupo da build a usa
- **THEN** a view diz que a build usa a gema
