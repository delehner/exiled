## ADDED Requirements

### Requirement: Mecânicas avançadas como dados

Omens, desecration, fracturing, foresight (Hinekora's Lock), limites de mods crafted e desecrated, caps por classe e restrições de método (ilvl máximo, tags exigidas) SHALL ser descritos no `Dataset` e MUST NOT ser codificados por nome de item.

Código: `crates/crafting/src/data.rs` (`Limits`, `OmenDef`, `OmenModifier`, `Effect::Fracture`, `Effect::Foresee`; branch `agent/72-crafting-strategies`)

#### Scenario: Omen novo no patch

- **WHEN** um patch adiciona um omen que só restringe adições a prefixos
- **THEN** basta descrevê-lo nos dados como `only_affix`, sem mudar código

#### Scenario: Limite de desecrated

- **WHEN** o item já tem um mod desecrated e o limite é 1
- **THEN** um método que adiciona outro mod desecrated fica bloqueado

#### Scenario: Caps de joia

- **WHEN** a classe declara 2 prefixos e 2 sufixos para raros
- **THEN** o pool de um raro dessa classe com 2 prefixos só oferece sufixos, e um item com 3 prefixos é recusado como inválido

#### Scenario: Operação que o modelo lumped não segue

- **WHEN** uma estratégia usa desecration, fracturing, foresight ou um omen além de lado e quantidade
- **THEN** a avaliação exata usa itens concretos ou cai na simulação, nunca o modelo lumped

### Requirement: Biblioteca de estratégias montada pelo efeito

A biblioteca SHALL montar estratégias para o alvo a partir dos métodos que os dados oferecem, achando-os pelo que fazem e não pelo nome, cada uma com regras de parada, guia e notas de modelagem; o que não se aplica SHALL ser listado como pulado, com o motivo.

Código: `crates/crafting/src/strategies/mod.rs`

#### Scenario: Essência nova

- **WHEN** os dados ganham uma essência que garante um mod pedido pelo alvo
- **THEN** a biblioteca gera estratégias `essence_spam:<id>` com ela, sem código novo

#### Scenario: Estratégia grande demais

- **WHEN** `repeat`s aninhados passariam de `MAX_INSTRUCTIONS` instruções desenroladas
- **THEN** a estratégia é recusada com `InvalidStrategy` antes de alocar a memória

#### Scenario: Suposição incerta

- **WHEN** uma estratégia usa omens
- **THEN** as notas dizem que se assume um omen por uso de currency (empilhamento não confirmado)

### Requirement: Otimizador ranqueado por custo esperado

`Engine::optimize` SHALL precificar todas as estratégias aplicáveis e ordená-las pelo menor custo esperado, informando se é exato, P(acerto), desvio, p50/p90, chance dentro do orçamento e risco. Métodos com custo sem preço MUST NOT ser usados, e o orçamento de tempo MUST NOT ser excedido: o que não couber sai em `skipped` com `timed_out`.

Código: `crates/crafting/src/strategies/optimize.rs`

#### Scenario: Mesma entrada

- **WHEN** o otimizador roda duas vezes com a mesma entrada
- **THEN** o ranking e os números são iguais (semente fixa)

#### Scenario: Valor de salvamento inválido

- **WHEN** o salvamento é negativo, não finito ou maior que o preço da base
- **THEN** o otimizador recusa a requisição, porque recomeçar não pode dar lucro

#### Scenario: Orçamento de tempo curto

- **WHEN** o orçamento de tempo acaba antes de todas as estratégias
- **THEN** o resultado volta no prazo com as restantes em `skipped`

### Requirement: Comprar base parcial e terminar

O otimizador SHALL aceitar itens parcialmente craftados à venda, com preço, e precificar cada um como uma estratégia "comprar e terminar" no mesmo ranking. Ele MUST NOT buscar esses itens na rede; quem chama os fornece.

Código: `crates/crafting/src/strategies/mod.rs` (`PartialBase`, `buy_partial`)

#### Scenario: Base parcial mais barata

- **WHEN** uma base com dois mods do alvo custa menos que o custo esperado de craftá-los
- **THEN** `buy_partial:<n>` aparece acima das estratégias do zero

### Requirement: Política ótima por MDP

O solver SHALL tratar o craft como caminho mais curto estocástico e dar, para cada estado do item, a ação de menor custo esperado até o alvo, inclusive recomeçar com base nova (vendendo o item pelo valor de salvamento), enumerando estados até `max_states` e sendo determinístico.

Código: `crates/crafting/src/mdp.rs`, `crates/crafting/src/strategies/policy.rs`

#### Scenario: Política entra no ranking

- **WHEN** a requisição pede a política e ela é resolvida no prazo
- **THEN** ela aparece no ranking marcada como `policy`, para comparar com os templates

#### Scenario: Estados demais

- **WHEN** o problema passa de `max_states`
- **THEN** o solver para com `Error::TooLarge`, sem travar quem chamou

#### Scenario: Alvo inalcançável

- **WHEN** nenhuma sequência de ações a partir da base leva ao alvo, mesmo podendo recomeçar
- **THEN** o solver devolve custo esperado vazio, e a política não entra no ranking

#### Scenario: Ações grátis em ciclo

- **WHEN** uma ação de custo 0 leva de um estado a outro e volta
- **THEN** o solver não trata o ciclo como craft terminado de graça e escolhe a ação que chega ao alvo

#### Scenario: Pool grande

- **WHEN** os itens concretos passam de `policy_max_states`
- **THEN** o otimizador resolve a política no MDP lumped de `Engine::mdp`, com os métodos que esse modelo segue, e diz isso nas notas
