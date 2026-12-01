## ADDED Requirements

### Requirement: Mod híbrido é um requisito só

As linhas de um mesmo modificador de um item (um híbrido) SHALL virar um requisito só: o mod híbrido dos dados, com um afixo e um tier. Em texto simples, duas linhas adjacentes só se agrupam se um híbrido da base as explica e os valores cabem num tier. A tela SHALL mostrá-lo numa linha.

Código: `crates/domain/src/build.rs`, `crates/crafting/src/domain.rs` (`group_hybrids`), `src/lib/craftIssues.ts`

#### Scenario: Luvas com o Stag's

- **WHEN** o item tem o modificador híbrido "Stag's" (Evasion e Life) e um prefixo de Evasion dessacrado
- **THEN** o alvo tem um requisito do grupo híbrido e outro do prefixo de Evasion, e a tela mostra o híbrido numa linha com as duas linhas de texto

#### Scenario: Texto simples

- **WHEN** o item vem em texto simples, com "41% increased Evasion Rating" e "+47 to maximum Life" juntos
- **THEN** o planner os trata como o híbrido dos dados, e dois valores que nenhum tier do híbrido tem continuam dois mods

### Requirement: Motivo de um alvo impossível

Quando o alvo não pode ser craftado, o planner SHALL devolver cada motivo com as linhas envolvidas e as que saem para resolvê-lo: afixos demais, mesmo grupo, mod que a base não rola (ou só em item level maior), tier inalcançável, profanado sem método. A tela MUST marcá-las, traduzir os motivos e oferecer "Planejar sem as linhas impossíveis".

Código: `crates/domain/src/craft.rs` (`CraftIssue`), `crates/crafting/src/domain.rs`, `src/lib/CraftPanel.svelte`

#### Scenario: Mod que a base não rola

- **WHEN** o alvo pede "#% increased Projectile Damage" numa Stalking Bracers e os dados não têm esse mod para luvas
- **THEN** o motivo é "#% increased Projectile Damage can't roll on Stalking Bracers", a linha fica marcada e "Planejar sem as linhas impossíveis" planeja o resto

#### Scenario: Afixos demais

- **WHEN** o alvo tem quatro prefixos e um item raro comporta três
- **THEN** o motivo diz "4 wanted, a rare holds 3" e aponta as linhas do lado, com a última delas como a que sai

#### Scenario: Mesmo grupo

- **WHEN** duas linhas iguais (uma normal e uma dessacrada) caem no mesmo grupo de mod
- **THEN** o motivo diz que as duas dividem o grupo e a segunda é a que sai
