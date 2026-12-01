## ADDED Requirements

### Requirement: Efeitos de runa no alvo

O alvo SHALL carregar os efeitos das runas e implícitos do item: "+N Prefix|Suffix Modifier allowed" muda o limite de afixos e "Can roll X modifiers" faz a família X rolar na base. A família MUST vir dos dados, sem lista à mão; sem par, o efeito é dito numa nota e ignorado. Nenhum método remove os efeitos.

Código: `crates/domain/src/build.rs`, `crates/crafting/src/engine.rs`, `crates/crafting/src/domain.rs`

#### Scenario: Luvas com a runa de Marksman

- **WHEN** o item tem "+1 Suffix Modifier allowed" e "Can roll Marksman modifiers" e pede quatro sufixos e Projectile Damage
- **THEN** a base comporta o quarto sufixo e Projectile Damage rola nela

#### Scenario: Alvo antigo

- **WHEN** um alvo salvo não tem `effects`
- **THEN** ele vale como antes, sem efeitos

### Requirement: Runas no item personalizado e chips

O construtor de item personalizado SHALL permitir adicionar runas (+1 prefixo, +1 sufixo, "Pode rolar" uma família dos dados) com os mesmos efeitos, e a tela MUST mostrar os efeitos do item como chips na base, nos 7 idiomas.

Código: `src/lib/CraftCustom.svelte`, `src/lib/CraftEffects.svelte`, `crates/crafting/src/custom.rs`

#### Scenario: Item personalizado com runa

- **WHEN** o jogador adiciona "Pode rolar Marksman"
- **THEN** o conjunto de mods da base ganha os mods da família e a validação os aceita
