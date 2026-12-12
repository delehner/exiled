# crafting-planner Specification

## Purpose

Planejador de craft: a partir do alvo (tiers, mods fraturados ou dessacrados, runas, alvo ampliado "pelo menos N de um conjunto") e do item level, busca entre todas as estratégias dos dados da liga a política mais barata, com limites e cancelamento, compara com o preço de compra no trade e explica quando o alvo é impossível ou o plano irrealista. Só propõe métodos que a classe do item usa (frascos, charms, waystones e tablets incluídos). As probabilidades vêm dos nossos dados, rotuladas como estimativa.

## Requirements

### Requirement: Item level do item

Um alvo de craft tirado de um item (item checado ou item do PoB num slot) SHALL usar o item level do próprio item.

Código: `crates/domain/src/craft.rs` (`CraftTarget::from_slot`, `from_item`), `crates/domain/src/build.rs` (`SlotTarget::from_item`)

#### Scenario: Besta de item level 86

- **WHEN** o jogador pede o craft da Onslaught Core (Gemini Crossbow, item level 86) importada do PoB
- **THEN** o plano usa item level 86

### Requirement: Tier em vez de valor exato

Cada linha sem tier no texto SHALL ser mapeada pelo planner para o tier em que os valores rolados caem (todos os números da linha), pedindo "esse tier ou melhor", mais `tier_tolerance` tiers abaixo quando pedido. O planner MUST NOT pedir o valor exato rolado. O alvo planejado SHALL voltar com os tiers.

Código: `crates/crafting/src/domain.rs` (`EnginePlanner::map_target`, `tier_of_roll`), `crates/domain/src/build.rs` (`StatTarget::values`)

#### Scenario: Valor acima de todos os tiers

- **WHEN** a linha tem um valor acima de toda faixa da base (santificado, legado) ou duas faixas ("Adds 9 to 313")
- **THEN** o valor acima de tudo vira tier 1, e a linha de dois valores usa os dois para achar o tier, nunca um mínimo exato nem "inalcançável"

#### Scenario: Valor rolado

- **WHEN** o alvo tem "135% increased Elemental Damage with Attacks" sem tier
- **THEN** o requisito é "tier 1 ou melhor", nunca "pelo menos 135"

### Requirement: Afrouxar o alvo

A UI SHALL mostrar os tiers do alvo planejado como seletores editáveis e SHALL deixar o jogador desmarcar mods e aceitar tiers piores ("Accept one tier lower").

Código: `src/lib/CraftPanel.svelte` (`adoptTiers`, `loosenAll`)

#### Scenario: Dois caminhos para afrouxar

- **WHEN** um pedido traz `tier_tolerance` maior que 0
- **THEN** ele só vale para linhas sem tier, mapeadas pelo valor rolado; a UI manda `tier_tolerance` 0 e afrouxa pelo `max_tier` de cada linha (o tier que o plano devolveu), e uma linha com `max_tier` nunca recebe a tolerância

#### Scenario: Um tier abaixo

- **WHEN** o jogador clica em "Accept one tier lower" e planeja de novo
- **THEN** cada mod marcado aceita um tier abaixo do anterior

### Requirement: Mod fraturado

Um mod fraturado no item SHALL gerar planos que começam de uma base com esse mod fraturado, além do caminho pela Fracturing Orb. Sem preço informado pelo jogador, a base fraturada SHALL ser contada como base comum e listada em `unpriced`.

Código: `crates/crafting/src/strategies/mod.rs` (`fractured_base`, `finish_fractured`), `crates/crafting/src/domain.rs`

#### Scenario: Base fraturada

- **WHEN** o item tem "135% increased Elemental Damage with Attacks" fraturado
- **THEN** há planos que partem de uma base com esse mod fraturado

### Requirement: Mod dessacrado

Um mod dessacrado no item SHALL gerar planos com uma etapa de dessacração (ossos, omens de necromancy, Omen of Light para refazer), não só rolagens comuns. A dessacração SHALL revelar mods regulares e abissais, e o mod que ela adiciona SHALL contar como dessacrado.

Código: `crates/crafting/src/strategies/mod.rs` (`desecrate_for`), `crates/crafting/src/engine.rs` (`with_regular`, `has_desecrated`)

#### Scenario: Dano de raio dessacrado

- **WHEN** o item tem "Adds 9 to 313 Lightning Damage" dessacrado
- **THEN** há planos que dessacram para esse mod

### Requirement: Linhas fora do alvo

As runas, os encantamentos e os implícitos MUST NOT entrar no alvo, com uma nota. Uma linha marcada crafted SHALL entrar no alvo com a origem: o mod que rola, senão a essência que a dá; só sem nenhum dos dois ela fica de fora. Cada caso SHALL ter nota. Num item corrompido, o alvo SHALL avisar que o resultado não será corrompido.

Código: `CraftTarget::from_slot`, `EnginePlanner::map_target`, `Lib::essence_guard`

#### Scenario: Item corrompido com mod crafted

- **WHEN** o item é corrompido e tem o mod crafted de Onslaught, que só a Perfect Essence of Haste dá
- **THEN** o Onslaught entra no alvo com nota da essência, os planos usam a essência (ela troca um mod fora do alvo, com o omen do lado cheio), e o alvo avisa que o resultado não será corrompido

#### Scenario: Linha crafted sem essência

- **WHEN** nenhum mod nem essência dos dados dá a linha marcada crafted
- **THEN** ela fica fora do alvo com a nota "Crafted mod left out"

### Requirement: Busca por todas as estratégias

O planner SHALL avaliar todos os templates que os dados permitem e a política ótima do MDP, ordenando pelo custo esperado; a política SHALL ter parte garantida do orçamento de tempo. Um omen sem preço ou fora das currencies do jogador SHALL fazer o template usar a currency simples.

Código: `crates/crafting/src/strategies/optimize.rs` (`Engine::optimize`), `crates/crafting/src/strategies/mod.rs`

#### Scenario: O template simples não vence

- **WHEN** existe uma rota melhor (base fraturada, dessacração, política)
- **THEN** "Transmute, augment, regal, exalt" não é o primeiro plano

### Requirement: Limites e cancelamento da busca

A política do MDP SHALL parar no cancelamento; `timed_out` SHALL valer só quando a busca inteira estoura o orçamento. As políticas SHALL partir de 0, não do custo de um template (bem acima do delas, ele as atrasa). O `craft_plan` do agente SHALL ter 8 s e os limites rígidos da tela de craft.

Código: `SolveOptions::cancel`, `Engine::optimize`, `craft_plan_for_agent`

#### Scenario: Agente

- **WHEN** o agente pede um plano para um slot
- **THEN** a resposta vem em até 8 s de cálculo com `timed_out` dizendo se a busca parou antes de avaliar tudo (o plano é o melhor até ali), ou um erro dizendo que não terminou

### Requirement: Omens, ossos e orbs especiais nos dados

Os dados da liga SHALL trazer os omens de crafting (`omens.json`, opcional no loader e no bundle), os ossos, a Fracturing Orb e o Hinekora's Lock, cada entrada citando o texto do jogo.

Código: `crates/crafting/src/loader.rs`, `crates/crafting/src/remote.rs`, `xtask/rules/conquerors-of-wraeclast/`

#### Scenario: Omen de lado

- **WHEN** a liga Conquerors of Wraeclast é carregada
- **THEN** o Exalted Orb tem as variantes com Omen of Sinistral e Dextral Exaltation

### Requirement: Comparação com a compra

A UI SHALL comparar o custo esperado do plano com o preço de compra conhecido (preço do build, item checado ou uma busca no trade feita só por clique) e dizer "Buying is cheaper" quando for o caso.

Código: `src/lib/CraftPanel.svelte` (`verdict`), `src-tauri/src/crafting.rs` (`craft_buy_price`)

#### Scenario: Comprar sai mais barato

- **WHEN** o preço de compra é menor que o custo esperado do plano
- **THEN** a UI diz "Buying is cheaper"

### Requirement: Plano irrealista

Um custo acima de 10.000 div MUST ser mostrado como "> 10,000 div", com a mensagem de que o craft não é realista (comprar ou afrouxar o alvo).

Código: `src/lib/CraftPanel.svelte` (`money`, `unrealistic`)

#### Scenario: Plano absurdo

- **WHEN** o melhor plano custa mais de 10.000 div
- **THEN** a UI mostra "> 10,000 div" e "Not realistic to craft: buy instead, or loosen the targets"

### Requirement: Preço da base fraturada no trade

Com um mod fraturado no alvo e o trade ligado, a UI SHALL oferecer a busca do preço de uma base com esse mod (tipo de base, mod no grupo `fractured`, item level mínimo, não corrompida), só no clique, uma busca e um fetch pelo rate limiter (ADR 0005). O preço SHALL virar o preço da base fraturada do plano.

Código: `Pricer::price_fractured_base` (`crates/pricing`), `craft_fractured_base_price` (`src-tauri/src/crafting.rs`), `CraftPanel.svelte`

#### Scenario: Buscar a base fraturada

- **WHEN** o jogador clica em "Search price" ao lado do preço da base fraturada
- **THEN** o app faz uma busca no trade por uma Gemini Crossbow com o mod de dano elemental fraturado, item level 86 ou mais, não corrompida, e planeja de novo com o preço encontrado

### Requirement: Política a partir da base fraturada

Com um mod fraturado no alvo, o planner SHALL resolver também (e antes) a política ótima do MDP a partir de uma base com esse mod fraturado, recomeçando com outra base dessas pelo preço informado, além da política a partir de uma base nova.

Código: `crates/crafting/src/strategies/optimize.rs` (`PolicyStart`, `solve_policy`), `crates/crafting/src/strategies/mod.rs` (`fractured_start`)

#### Scenario: Duas políticas

- **WHEN** o alvo tem um mod fraturado e há tempo para as duas políticas
- **THEN** os planos trazem "Best policy" e "Best policy from the fractured base"

### Requirement: Essências das tabelas do jogo

O xtask SHALL poder gerar o `essences.json` a partir das tabelas de essências da versão fixada (`dat_patch`), exportadas para o cache e nunca versionadas: um método por essência com o mod garantido por classe de item. Só as famílias comuns (Lesser a Perfect) SHALL entrar; os mods garantidos SHALL entrar no `mods.json`. Tabelas sem essência MUST falhar o build.

Código: `xtask/src/essences.rs`, `xtask/src/main.rs`, `xtask/dat/`

#### Scenario: Exportação das essências

- **WHEN** o desenvolvedor roda `cargo xtask crafting-data --id conquerors-of-wraeclast --essences fetch`
- **THEN** `data/conquerors-of-wraeclast/essences.json` traz as essências da 1.0.0.2.4 e as estratégias de essência entram no ranking

### Requirement: Ferramenta de exportação fixada

A exportação SHALL rodar o `pathofexile-dat` da árvore do `xtask/dat/package-lock.json`, sem scripts de instalação. As tabelas exportadas MUST bater com o SHA-256 fixado por `dat_patch` no `league.json` (`dat_tables`), senão o build falha.

Código: `essences::run_dat_tool`, `essences::verify_tables`

#### Scenario: Deriva da ferramenta

- **WHEN** outra versão do schema ou do jogo muda uma tabela exportada
- **THEN** o build falha com os dois hashes, em vez de publicar essências lidas com as colunas erradas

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

### Requirement: Frascos e charms são craftáveis, só como mágicos

Os dados SHALL ter frascos de vida, de mana e charms (do jogo), só mágicos (1 prefixo e 1 sufixo). O planner SHALL planejá-los. A base de um item mágico SHALL ser achada pelo nome dentro da linha de nome do item.

Código: `xtask/src/main.rs`, `xtask/rules/conquerors-of-wraeclast/rules.json`, `from_parsed.rs` (`base_named`)

#### Scenario: Frasco mágico de vida

- **WHEN** o alvo é "Bubbling Ultimate Life Flask of the Bottomless" (ilvl 80) com "#% of Recovery applied Instantly ≥ 30" e "#% increased Charges gained ≥ 47"
- **THEN** o planner devolve um plano com Transmutation e Augmentation (e Annulment, se compensar) e nenhum passo com Regal, Exalted, Chaos ou Alchemy

### Requirement: Nunca propor método que a classe não usa

O planner MUST NOT propor um método que a classe não pode usar: os que levam ao raro numa classe só mágica (Regal, Alchemy, essências, Chaos, Exalted, fratura, profanação).

Código: `crates/crafting/src/engine.rs` (`usable_on`, `check`)

#### Scenario: Limite do mágico

- **WHEN** o alvo de um frasco pede dois prefixos
- **THEN** o planner recusa com o motivo de afixos demais, com o limite de 1 prefixo

### Requirement: Classe sem craft com moeda tem mensagem própria

Quando o item é de uma classe que nenhuma moeda craftea (Relics), o planner SHALL responder "Relics can't be crafted with currency" (traduzido nos 7 idiomas) em vez de "no crafting data".

Código: `crates/domain/src/craft.rs` (`uncraftable_class`, `CraftError::NotCraftable`), `src-tauri/src/crafting.rs`

#### Scenario: Relic

- **WHEN** o Craft recebe um item da classe "Relics"
- **THEN** a tela mostra "Relics can't be crafted with currency"

### Requirement: Waystones e tablets são craftáveis

Os dados SHALL ter as waystones (3+3 afixos como rara) e os tablets (2+2 como raro), mágicos com 1+1, com bases, mods, tiers e pesos do jogo. Os mods de uma classe MUST NOT rolar em outra.

Código: `xtask/src/main.rs`, `xtask/rules/conquerors-of-wraeclast/rules.json`

#### Scenario: Waystone rara

- **WHEN** o Craft recebe uma waystone rara tier 16 com 3 prefixos e 3 sufixos
- **THEN** a base "Waystone (Tier 16)" é achada, os seis mods mapeiam e o limite é 3+3

#### Scenario: Tablet raro

- **WHEN** o Craft recebe um tablet raro com 2 prefixos e 2 sufixos
- **THEN** a base do tipo do tablet é achada, a linha implícita fica de fora do alvo e o limite é 2+2

### Requirement: Métodos que a classe não usa

As regras SHALL poder listar métodos que uma classe não usa (`class_excluded_methods`, com nota de fonte), e o planner MUST NOT propô-los: o Fracturing Orb não vale em waystones nem tablets; o Divine Orb vale.

#### Scenario: Waystone

- **WHEN** o planner monta um plano para uma waystone rara
- **THEN** nenhum passo usa o Fracturing Orb nem osso de profanação, e o Divine Orb pode aparecer
