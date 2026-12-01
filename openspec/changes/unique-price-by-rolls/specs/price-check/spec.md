## ADDED Requirements

### Requirement: Único é precificado pelos rolls

O preço de um item único SHALL vir de uma busca no trade iniciada pelo jogador (clique, ou o aperto quando ele ligou a ação), com o nome e a base do único, um filtro por linha que rola com o mínimo do roll do item menos a folga e sem máximo, e o estado corrompido quando o item é corrompido. A busca MUST ser uma busca e uma busca de itens, pelo mesmo limitador de taxa dos raros.

Código: `crates/pricing/src/trade/query.rs` (`StatIndex::filters`), `src-tauri/src/lib.rs` (`price_event`)

#### Scenario: Único corrompido

- **WHEN** o jogador pede o preço de um único corrompido
- **THEN** a busca leva o nome, a base, o mínimo de cada linha que rola e corrompido ligado

#### Scenario: Linha fixa

- **WHEN** o único tem uma linha que não rola
- **THEN** ela fica na lista de filtros, desligada

#### Scenario: Cópia melhor rolada

- **WHEN** existe uma cópia melhor rolada anunciada acima do preço do poe2scout
- **THEN** o preço vem das listagens que atendem aos rolls, não do preço pelo nome

### Requirement: Filtros editáveis para únicos

O botão Filtros SHALL abrir, para um único, o mesmo editor dos raros: ligar e desligar cada linha, editar mínimos e máximos, e os filtros de corrompido e qualidade; anúncios e comprar valem para únicos.

Código: `src/lib/ItemHub.svelte`, `src/lib/TradeFilterEditor.svelte`

#### Scenario: Editar e buscar de novo

- **WHEN** o jogador desliga uma linha de um único e busca de novo
- **THEN** a nova busca usa os filtros editados

### Requirement: Preço base rotulado

O preço do poe2scout pelo nome de um único SHALL aparecer só como "Preço base do único", um piso com dica, e MUST NOT ser mostrado como o preço do item. "Por unidade" e a faixa x–y MUST valer só para empilháveis.

Código: `src/lib/ItemHub.svelte`, `src/lib/PriceHero.svelte`

#### Scenario: Único sem busca

- **WHEN** o trade está desligado e o jogador confere um único
- **THEN** a view mostra o preço base rotulado e nenhum preço do item

### Requirement: Veredito compara os rolls com o alvo da build

Quando a build usa o mesmo único num slot, o veredito "para a sua build" SHALL comparar os rolls do item com os do alvo: melhor é melhoria para o slot e pior nunca é melhoria.

Código: `crates/upgrades/src/vendor.rs` (`verdict`)

#### Scenario: Mesmo único pior rolado

- **WHEN** o item é o único do alvo da build com rolls piores
- **THEN** o veredito não é "melhoria" e cita o slot
