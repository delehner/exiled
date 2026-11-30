## ADDED Requirements

### Requirement: Motor puro e sem rede

O crate `crafting` SHALL ser Rust puro, sem Tauri, sem rede e sem runtime assíncrono, dependendo só de `serde` e `serde_json` (e de crates do workspace). Ele MUST ser testável offline.

Código: `crates/crafting/Cargo.toml`, `crates/crafting/src/lib.rs` (branch `agent/57-crafting-engine`)

#### Scenario: Testes offline

- **WHEN** `cargo test -p crafting` roda sem rede
- **THEN** todos os testes passam

### Requirement: Regras do jogo nos dados

As regras de crafting (caps de afixo, o que cada currency faz, nível mínimo de mod, mods de essência) SHALL vir do `Dataset` JSON e MUST NOT estar no código. Os métodos SHALL ser compostos de efeitos genéricos, e dados inválidos SHALL ser recusados por `Engine::new` com mensagem.

Código: `crates/crafting/src/data.rs`, `crates/crafting/src/engine.rs`

#### Scenario: Currency nova no patch

- **WHEN** um patch muda o nível mínimo de mod do Greater Exalted Orb
- **THEN** só o arquivo de dados muda; o código do motor não

#### Scenario: Dados inválidos

- **WHEN** um método referencia um mod inexistente
- **THEN** `Engine::new` retorna erro dizendo qual referência falhou

### Requirement: Chances exatas de um passo

`Engine::pool` SHALL dar o pool elegível (ilvl, afixo livre, exclusividade de grupo, pesos por tag) e `Engine::step` SHALL dar a distribuição exata de um uso de um método, ou o motivo quando ele não se aplica. Acima de 100 mil resultados, o passo SHALL cair para 10 mil sorteios com semente, marcados como tal.

Código: `crates/crafting/src/engine.rs`

#### Scenario: Chaos no fixture

- **WHEN** o teste aplica Chaos Orb ao item de referência do fixture sintético
- **THEN** `p_hit` é exatamente 15/112 (`tests/engine.rs`)

#### Scenario: Método inaplicável

- **WHEN** se tenta Regal Orb num item normal
- **THEN** o passo sai com `blocked: Rarity`

### Requirement: Estratégias como árvore

Uma estratégia SHALL ser uma árvore serializável de use, use-until (com máximo), if/otherwise, restart e stop, com `stop_on_hit`. O motor SHALL trazer prontas transmute/augment → regal → exalt, spam de essência e spam de chaos.

Código: `crates/crafting/src/strategy.rs`

#### Scenario: Ida e volta em JSON

- **WHEN** uma estratégia é serializada e lida de volta
- **THEN** a árvore resultante é igual à original

### Requirement: Avaliação contra o item-alvo

`Engine::evaluate` SHALL dar P(acerto) por tentativa, tentativas esperadas, custo esperado e desvio padrão (exatos quando cabem nos orçamentos de estados e profundidade) e p10/p50/p90 por Monte Carlo com semente. Preços SHALL chegar pelo trait `Prices`, e o que não tiver preço SHALL ser listado.

Código: `crates/crafting/src/evaluate.rs`, `crates/crafting/src/lumped.rs`, `crates/crafting/src/rng.rs`

#### Scenario: Simulação converge

- **WHEN** a simulação roda numa estratégia pequena do fixture
- **THEN** P(acerto), média e desvio ficam próximos dos valores exatos

#### Scenario: Mesma semente

- **WHEN** a avaliação roda duas vezes com a mesma semente
- **THEN** os percentis são idênticos

#### Scenario: Pool real grande

- **WHEN** o pool tem cerca de 2.600 mods
- **THEN** o exato usa estados agrupados ou sai como `TooLarge`, sem estourar memória ou pilha, e a simulação respeita o orçamento de tempo

### Requirement: Guia da mesma árvore

`Engine::guide` SHALL gerar passos legíveis, com os pontos de decisão, a partir da mesma árvore de estratégia que foi precificada.

Código: `crates/crafting/src/guide.rs`

#### Scenario: Guia de spam de essência

- **WHEN** o guia é gerado para o spam de essência
- **THEN** ele diz qual essência usar e quando parar

### Requirement: Chances são estimativas com confiança

Toda chance SHALL ser tratada como estimativa dos pesos dos dados (os arquivos do jogo não trazem pesos reais) e SHALL levar `Confidence` e a origem dos pesos alinhada a `domain::WeightsOrigin`. Pesos SHALL ser plugáveis: dos dados, uniformes, `weights.json` ou posterior de Dirichlet de contagens locais.

Código: `crates/crafting/src/weights.rs`

#### Scenario: Pesos uniformes

- **WHEN** o motor usa `UniformWeights`
- **THEN** cada chance sai marcada como estimativa, sem intervalo de confiança observado

### Requirement: Inferência do método

`Engine::infer` SHALL listar os métodos que explicam uma mudança observada entre o item antes e depois, com verossimilhança e posterior. Ele MUST NOT ler o jogo; os dois itens vêm de price checks manuais.

Código: `crates/crafting/src/infer.rs`

#### Scenario: Exalt observado

- **WHEN** o item depois tem um mod a mais que o antes
- **THEN** os métodos de exalt aparecem ranqueados por posterior
