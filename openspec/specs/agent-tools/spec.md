# agent-tools Specification

## Purpose

Contrato das ferramentas do agente de IA em `crates/domain/src/tools.rs` (ADR 0009): cada feature exposta como uma função tipada e só de leitura, com o orçamento por mensagem do jogador que mantém o agente dentro da política da GGG. O agente em si (provedor, BYOK, UI) ainda não está na `main` (issue #66); esta spec cobre os tipos e regras já implementados.

## Requirements

### Requirement: Ferramentas tipadas com JSON schema

O agente SHALL ter exatamente as ferramentas `price_item`, `build_summary`, `build_cost`, `slot_targets`, `craft_plan`, `suggest_upgrades`, `guide_next_steps` e `vendor_search_string`, cada uma com nome, descrição, JSON schema de entrada e uso de rede (`local`, `aggregated` ou `trade`). As chamadas SHALL ser parseadas para o enum `ToolCall` no formato `{"name", "input"}`.

Código: `crates/domain/src/tools.rs` (`ToolName::spec`, `ToolSpec`, `ToolCall`)

#### Scenario: Schema válido

- **WHEN** o teste percorre `ToolName::ALL`
- **THEN** cada `input_schema` é um JSON válido de tipo `object`

#### Scenario: Chamada do provedor

- **WHEN** o provedor devolve `{"name": "craft_plan", "input": {"slot": "Ring 1"}}`
- **THEN** ela vira `ToolCall::CraftPlan { slot: "Ring 1" }`

#### Scenario: Busca do vendedor

- **WHEN** o provedor devolve `{"name": "vendor_search_string", "input": {"preset": "crafting_bases"}}`
- **THEN** ela vira `ToolCall::VendorSearchString { preset: Some(CraftingBases) }`, de uso de rede `local`, e a saída é a mesma `VendorSearch` do Upgrades view; o agente não copia nem digita o texto

### Requirement: Ferramentas só de leitura

Nenhuma ferramenta MUST enviar input ao jogo, ler o clipboard ou a tela, ou escrever arquivos do jogo. O item de `price_item` SHALL ser o último checado com o hotkey, um item do build ou texto colado pelo jogador (`ItemRef`), nunca o clipboard.

Código: `crates/domain/src/tools.rs` (`ItemRef`)

#### Scenario: Preço do último item

- **WHEN** o agente pede `price_item` com `{"kind": "last_checked"}`
- **THEN** usa o item do último price check, sem novo Ctrl+C nem leitura do clipboard

### Requirement: Orçamento por mensagem do jogador

Um `TurnBudget` SHALL ser criado para cada mensagem do jogador e descartado com a resposta; toda chamada MUST passar por `TurnBudget::admit` antes de rodar. O orçamento SHALL permitir no máximo 8 chamadas (`TurnLimits::MAX_TOOL_CALLS`), e nenhum timer, evento ou linha de log MUST iniciar o agente ou uma ferramenta.

Código: `crates/domain/src/tools.rs` (`TurnBudget`, `TurnLimits`)

#### Scenario: Nona chamada

- **WHEN** o modelo faz a nona chamada na mesma mensagem
- **THEN** `admit` retorna `ToolError::TooManyCalls`

#### Scenario: Limite menor

- **WHEN** `with_max_tool_calls(20)` é chamado
- **THEN** o limite fica em 8

### Requirement: No máximo uma busca de trade por mensagem

Uma busca de trade do agente SHALL exigir um `TradePermit`, que só `TurnBudget::admit` cria, no máximo um por mensagem e só com o trade pricing e "Let the assistant search trade" ligados. O permit MUST NOT ser `Clone` nem desserializável, vai para a primeira chamada de rede `trade` e é gasto mesmo que ela não busque.

Código: `crates/domain/src/tools.rs` (`TradePermit`, `Admission`, `TurnLimits::from_settings`)

#### Scenario: Segunda busca na mesma mensagem

- **WHEN** a mesma mensagem chama `price_item` duas vezes com trade permitido
- **THEN** só a primeira recebe `TradePermit`; a segunda responde do cache ou com `TradeNotAllowed`

#### Scenario: Trade do assistente desligado

- **WHEN** o trade pricing está ligado mas "Let the assistant search trade" está desligado
- **THEN** nenhuma chamada recebe `TradePermit`

### Requirement: Busca do agente passa pelo rate limiter e build cost só no clique

A busca autorizada pelo permit SHALL passar pelo rate limiter do pricer, sem retentativas. Nenhuma ferramenta MUST iniciar o preço do build (ADR 0006): `build_cost` SHALL devolver o último resultado ou nada, e o jogador usa o botão "Price this build".

Código: `crates/domain/src/tools.rs` (`ToolName::BuildCost`, `ToolBackend`)

#### Scenario: Sem preço de build

- **WHEN** o agente chama `build_cost` e o build nunca foi precificado
- **THEN** a saída é `{"tool": "build_cost", "result": null}`, sem busca nova

### Requirement: Progresso do log só com opt-in

Um `ProgressPermit` SHALL existir só com a leitura do log e "Share level and zone with the AI provider" ligados. Um `PassivePermit`, de "Share passive changes with the AI provider", SHALL ser a única saída de nomes de passivas e da árvore ao vivo.

Código: `crates/domain/src/tools.rs` (`ProgressPermit`, `PassivePermit`), `src-tauri/src/builds.rs` (`active_for_provider`)

#### Scenario: Log ligado, compartilhamento desligado

- **WHEN** a leitura do log está ligada mas o compartilhamento com o provedor não
- **THEN** `guide_next_steps` não recebe `ProgressPermit`, usa só o nível dito pelo jogador ou o do build e a árvore importada do PoB

#### Scenario: Nível e zona sem passivas

- **WHEN** só "Share level and zone with the AI provider" está ligado
- **THEN** o progresso compartilhado não tem `passive_changes` e a árvore vista é a importada do PoB

#### Scenario: Ferramenta sem uso de progresso

- **WHEN** o jogador compartilha progresso e o agente chama `price_item`
- **THEN** a chamada não recebe `ProgressPermit`

### Requirement: SharedProgress só pelo permit

Uma saída de ferramenta SHALL carregar progresso só como `SharedProgress`, que só `ProgressPermit::share` cria, com nível, classe, zona e nível da área; `passive_changes` só entra pelo `PassivePermit`, e o nome do personagem MUST NOT existir no tipo.

Código: `crates/domain/src/tools.rs` (`SharedProgress`, `ToolOutput`), `crates/domain/src/progress.rs` (`PassiveChange`)

#### Scenario: Serialização

- **WHEN** `build_summary` sai com progresso compartilhado
- **THEN** o JSON de `progress` tem só `class`, `level`, `area`, `area_level` e, se houver, `passive_changes`

### Requirement: Backend das ferramentas

As ferramentas SHALL rodar por meio do trait `ToolBackend`, implementado pelo shell Tauri; o crate do agente só vê o trait. Uma implementação MUST NOT iniciar busca de trade sem `admission.trade`, nem preço de build. A implementação no shell ainda não existe na `main` (issue #66).

Código: `crates/domain/src/tools.rs` (`ToolBackend`)

#### Scenario: Erro devolvido ao modelo

- **WHEN** uma chamada pede um slot que o build não tem
- **THEN** o backend devolve `ToolError::UnknownSlot`, serializado para o modelo explicar ao jogador
