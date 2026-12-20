## MODIFIED Requirements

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
