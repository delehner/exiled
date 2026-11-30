# domain-layer Specification

## Purpose

Camada de domínio compartilhada do exiled (ADR 0009, `docs/architecture.md`): o vocabulário comum que price check, build cost, crafting, upgrades, guia e agente usam para trocar dados sem depender uns dos outros, mais as regras de consentimento de telemetria.

## Requirements

### Requirement: Crate de domínio pura

O crate `domain` SHALL ser Rust puro, sem I/O, rede, runtime assíncrono nem Tauri, e MUST depender só de `item_parser`, `serde` e `thiserror` (mais `serde_json` apenas em testes). Ele MUST NOT depender de nenhum crate de feature.

Código: `crates/domain/Cargo.toml`, `crates/domain/src/lib.rs`

#### Scenario: Dependência nova no domínio

- **WHEN** um PR adiciona a `crates/domain/Cargo.toml` uma dependência que não seja `item_parser`, `serde` ou `thiserror`
- **THEN** o PR viola esta spec e precisa de uma change aprovada

#### Scenario: Teste offline

- **WHEN** `cargo test -p domain` roda numa máquina sem rede
- **THEN** todos os testes passam, porque nenhum tipo do domínio faz I/O

### Requirement: Features dependem do domínio, não umas das outras

Cada crate de feature SHALL depender de `domain` e MUST NOT depender de outro crate de feature (exceção prevista no ADR 0009: `guide` lê `build`). Cada crate SHALL converter seus tipos para os do domínio num único arquivo adaptador, e só o shell Tauri (`src-tauri`) SHALL compor features.

Código: `crates/pricing/src/to_domain.rs`, `crates/build/src/profile.rs`, `crates/pricing/Cargo.toml`, `crates/build/Cargo.toml`

#### Scenario: Preços para outra feature

- **WHEN** uma feature precisa de preços ou taxas de câmbio
- **THEN** ela usa `domain::Price` e o trait `domain::Rates`, implementado em `pricing/src/to_domain.rs`, sem depender do crate `pricing`

#### Scenario: Build como perfil

- **WHEN** outra feature precisa do build importado
- **THEN** ela recebe `domain::BuildProfile` de `Build::profile` (`build/src/profile.rs`), em ordem canônica de slot, sem os itens que o `item_parser` não leu

### Requirement: Espelho TypeScript no mesmo PR

Todo tipo do domínio que cruza para a UI SHALL ter espelho em `src/lib/domain.ts` com o mesmo formato JSON que o Rust serializa, e uma mudança de tipo no domínio MUST atualizar o espelho no mesmo PR. O formato JSON SHALL ser fixado por testes em `crates/domain/src/lib.rs` (módulo `json_shape`).

Código: `src/lib/domain.ts`, `crates/domain/src/lib.rs`

#### Scenario: Campo renomeado

- **WHEN** um PR renomeia um campo de `domain::Price`
- **THEN** o mesmo PR renomeia o campo em `src/lib/domain.ts` e ajusta o teste `price_shape`

### Requirement: Dinheiro numa unidade só e preço com origem

Todo custo comparado ou somado entre features SHALL estar na moeda base do poe2scout da liga (`Rates::base_unit`); divines são só exibição. Todo `Price` SHALL levar a origem (`poe2scout`, `trade`, `craft_estimate`) e, quando há taxas conhecidas, o valor na moeda base (`base_value`).

Código: `crates/domain/src/price.rs`, `crates/pricing/src/to_domain.rs`

#### Scenario: Conversão para a moeda base

- **WHEN** um preço vem em `Divine Orb` e as taxas dão 200 da moeda base por divine
- **THEN** `Rates::to_base(2.0, "Divine Orb")` retorna 400 e o `Price` convertido tem `base_value` 400

#### Scenario: Sem taxas

- **WHEN** o poe2scout está indisponível e não há taxas
- **THEN** o `Price` sai com `base_value` nulo, sem valor inventado

### Requirement: Perfil do build e alvos por slot

`BuildProfile` SHALL descrever classe, ascendência, nível, skill principal e um `SlotTarget` por item equipado. `SlotTarget::from_item` SHALL gerar um `StatTarget` por linha com template, com o primeiro número da linha como mínimo, o tier quando o texto o mostra e peso 1.0.

Código: `crates/domain/src/build.rs`, `crates/domain/src/slot.rs`

#### Scenario: Item do PoB vira alvo

- **WHEN** um anel raro do PoB tem a linha "+35% to Fire Resistance"
- **THEN** o `SlotTarget` do slot tem um `StatTarget` com template "+#% to Fire Resistance", `min` 35 e `weight` 1.0

### Requirement: Fronteira do crafting

O crafting SHALL ser usado pelas outras features só pelo trait `CraftPlanner` (puro e síncrono, recebe `CraftTarget`, `&dyn Rates` e o preço opcional da base) e pelo `CraftPlanSummary`, que MUST informar custo esperado, desvio, percentis, chance, se os números são exatos ou simulados, itens sem preço, versão dos dados e `WeightsOrigin`.

Código: `crates/domain/src/craft.rs`

#### Scenario: Alvo de craft a partir do slot

- **WHEN** `CraftTarget::from_slot` recebe um slot com linhas implícita, prefixo com tier 3 e explícita sem tier
- **THEN** o alvo mantém só o prefixo (sem `min`, com `max_tier` 3) e a explícita (com `min`)

#### Scenario: Único não se crafta

- **WHEN** o slot é um item único
- **THEN** `CraftTarget::from_slot` retorna `None`

### Requirement: Sugestões de upgrade e passos do guia

`SlotComparison` SHALL comparar stats e pesos, nunca dano simulado; `UpgradeSuggestion` SHALL ser ranqueada por `gain_per_divine` e indicar a fonte (item checado, compra no tier do build cost ou craft). `GuideStep` e `GuidePosition` SHALL descrever passos por nível e só os próximos passos.

Código: `crates/domain/src/upgrade.rs`, `crates/domain/src/guide.rs`

#### Scenario: Fonte da sugestão serializada

- **WHEN** uma sugestão vem do item recém-checado sem preço
- **THEN** a fonte serializa como `{"kind": "checked", "price": null}`

### Requirement: Progresso do personagem fica local

`CharacterProgress` SHALL ter só classe/ascendência, nível, área e nível da área, e MUST NOT ter o nome do personagem. Ele SHALL ficar na máquina, salvo com o opt-in de compartilhar nível e zona com o provedor de IA (ver spec `agent-tools`).

Código: `crates/domain/src/progress.rs`

#### Scenario: Log sem level up

- **WHEN** o log ainda não mostrou um level up
- **THEN** os campos ausentes ficam nulos, sem valor inventado

### Requirement: Telemetria opt-in, desligada por padrão

A telemetria SHALL vir desligada (`TelemetryConsent::default()` = `Off`) e MUST NOT enviar nada sem um aceite atual do termo. Campos ausentes em `settings.json` MUST significar desligada.

Código: `crates/domain/src/telemetry.rs`

#### Scenario: Ligada sem aceite

- **WHEN** `enabled` é verdadeiro mas não há versão aceita
- **THEN** o estado é `NeedsConsent` e `allows(CraftingOutcomes)` é falso

#### Scenario: Configuração vazia

- **WHEN** o consentimento é lido de `{}`
- **THEN** o estado é `Off`

### Requirement: Termo versionado e novo aceite

O consentimento SHALL valer para uma `TERMS_VERSION` e um conjunto de `TelemetryDataType`; um novo tipo de dado MUST gerar nova versão do termo, e qualquer mudança de versão ou de tipos SHALL voltar o estado a `NeedsConsent`. Desligar SHALL limpar o aceite, de modo que religar exige aceitar o termo de novo.

Código: `crates/domain/src/telemetry.rs`

#### Scenario: Nova versão do termo

- **WHEN** o app passa a enviar o termo versão 2 e o jogador aceitou a versão 1
- **THEN** o estado é `NeedsConsent` e nada é enviado até novo aceite

#### Scenario: Religar sem a tela de termos

- **WHEN** o jogador desliga e religa o toggle sem passar pela tela de termos
- **THEN** o estado é `NeedsConsent`; o id de instalação continua para pedir exclusão, e `forget` o apaga

### Requirement: Telemetria só no servidor e lista do que nunca sai

Toda telemetria SHALL ir para o backend do projeto, que agrega, e o app SHALL só baixar agregados; sem telemetria o jogador usa só dados locais. MUST NOT ser enviados nomes de item, conta, personagem, texto do clipboard nem dados do `Client.txt`. O envio e o backend ainda não existem na `main` (issue #68).

Código: `crates/domain/src/telemetry.rs`, `CLAUDE.md`

#### Scenario: Registro coletado

- **WHEN** um registro de telemetria for montado
- **THEN** ele usa campos parseados (base, item level, raridade, ids e tiers de mod), nunca texto bruto do item

### Requirement: Origem dos pesos do crafting

Toda estimativa de craft SHALL informar de onde vêm as probabilidades por `WeightsOrigin`: `uniform` (padrão, uniforme por grupo de mod), `data` (dataset em `data/`), `local` (aprendido nesta máquina) ou `server` (agregados do backend, só com telemetria).

Código: `crates/domain/src/telemetry.rs`, `crates/domain/src/craft.rs`

#### Scenario: Sem telemetria

- **WHEN** o jogador nunca ligou a telemetria
- **THEN** a origem dos pesos é `uniform`, `data` ou `local`, nunca `server`
