## ADDED Requirements

### Requirement: Marcas de feito reversíveis

O painel do guia SHALL permitir desmarcar um passo marcado como feito (os passos marcados ficam listados com a caixa marcada) e SHALL oferecer "Reset progress", com confirmação, que apaga todas as marcas do build. As marcas MUST ficar só na máquina.

Código: `src/lib/GuidePanel.svelte` (`toggleDone`, `resetProgress`)

#### Scenario: Desmarcar

- **WHEN** o jogador marca um passo e depois desmarca a caixa dele na lista de passos feitos
- **THEN** o passo volta para os próximos passos e a marca some do armazenamento local

#### Scenario: Reset progress

- **WHEN** o jogador clica em "Reset progress" e confirma com o segundo clique
- **THEN** nenhum passo do build fica marcado

### Requirement: Ordem das passivas por valor

Com os dados da árvore, o guia SHALL alocar as passivas de cada estágio em caminhos conectados a partir do já alocado, indo a cada vez ao destino alcançável que vale mais por ponto: notables de vida, defesa e dano da skill principal valem mais, keystones entram quando perto. Empates SHALL ir ao caminho mais curto e ao menor id.

Código: `crates/guide/src/passives.rs` (`Focus`, `order`)

#### Scenario: Vida antes de notable comum

- **WHEN** um notable de vida a três pontos e um notable sem vida, defesa nem dano da skill a dois pontos estão alcançáveis
- **THEN** o notable de vida vem primeiro

#### Scenario: Caminho por um jewel socket

- **WHEN** o caminho até o notable escolhido passa por um jewel socket
- **THEN** o guia dá um passo até o jewel socket e outro até o notable

#### Scenario: Build real com a árvore real

- **WHEN** o guia é gerado de `real_0_5_0.code` com os dados da árvore 0.5.5
- **THEN** todo passo de passiva começa ligado ao início da classe ou a um nó já alocado, há pelo menos dois notables de vida ou defesa entre os cinco primeiros, e gerar de novo dá os mesmos passos

### Requirement: Dano da skill principal

O dano da skill principal, para a ordem das passivas, SHALL vir do nome da skill principal, do tipo da arma principal e dos tipos de dano que aparecem em pelo menos 30% (e duas vezes ou mais) dos notables de dano do build.

Código: `crates/guide/src/passives.rs` (`Focus::of`)

#### Scenario: Arma principal

- **WHEN** a arma principal do build é uma besta (crossbow)
- **THEN** notables de dano de ataque, de projétil e de besta contam como dano da skill principal

### Requirement: Tags dos nós da árvore

O gerador `gen-passive-tree` SHALL derivar de cada nó, a partir do texto dos stats do export oficial, tags (`life`, `defence`, `damage` e tipos de dano como `fire`, `attack`, `bow`), sem guardar o texto dos stats; a mudança de layout SHALL subir `SCHEMA_VERSION` e gerar um manifest novo do mesmo commit fixado.

Código: `crates/guide/src/tree.rs` (`tags_of`, `SCHEMA_VERSION`), `data/passive-tree/manifest.json`

#### Scenario: Stat de resistência

- **WHEN** um nó tem só "+10% to Fire Resistance"
- **THEN** a tag dele é `defence`, sem `fire` nem `damage`

#### Scenario: Linha que enfraquece o inimigo

- **WHEN** um nó tem "Damage Penetrates 15% Fire Resistance", uma resistência ou armadura reduzida de inimigos, exposure, curse ou armour break
- **THEN** a linha conta como `damage` (com os tipos que nomeia), nunca como `defence`

### Requirement: Árvore no Build Planner do jogo

O painel do guia SHALL dizer em destaque que o Path of Exile 2 tem um Build Planner no jogo que carrega arquivos `.build` da pasta `Documents\My Games\Path of Exile 2\BuildPlanner`, e que os passos no jogo podem mudar com patches. O aviso MUST NOT escrever no clipboard; salvar o arquivo é a change `build-planner-save`.

Código: `src/lib/GuidePanel.svelte`

#### Scenario: Painel aberto

- **WHEN** o jogador abre o guia com um build importado
- **THEN** o aviso do Build Planner aparece acima dos próximos passos, sem botão de copiar nem escrita no clipboard

### Requirement: Ids dos passos de passivas estáveis

O id de um passo de passivas SHALL nomear o estágio e o nó a que o passo leva (`p<estágio>-n<nó>`; só travessia: `p<estágio>-t<primeiro nó>`; resto sem ordem: `p<estágio>-u`), e as marcas de feito SHALL ser guardadas por um hash dos ids ordenados, para que uma ordem nova não perca as marcas. Marcas salvas com os ids antigos (por posição) não são migradas e SHALL ser apagadas uma vez.

Código: `crates/guide/src/passives.rs` (`chunk_id`), `src/lib/GuidePanel.svelte` (`buildKey`)

#### Scenario: Ordem nova

- **WHEN** a ordem das passivas muda e os nós de destino continuam os mesmos
- **THEN** os passos marcados continuam marcados

### Requirement: Itens do build final como objetivo

Os itens do último item set do PoB SHALL ser apresentados como objetivo ("Goal:"), no nível do título do set, do requisito do item ou, sem nenhum dos dois, do build.

Código: `crates/guide/src/gear.rs`

#### Scenario: Item sem requisito de nível

- **WHEN** o build de nível 70 tem um anel sem requisito de nível num único item set
- **THEN** o guia traz "Goal: Ring 1: …" no nível 70

### Requirement: Progressão de equipamento

No nível da posição do guia, o guia SHALL mostrar por slot um alvo para agora (item da mesma classe que o personagem pode equipar, com os stats do tier budget numa fração do item final que cresce com o nível, de 20% a 70%) e o item final como objetivo. O preço do alvo SHALL vir só do clique em "Price it", uma busca por clique.

Código: `upgrades/src/progression.rs`, `src-tauri/src/guide.rs`, `price_guide_gear`, `GuidePanel.svelte`

#### Scenario: Nível 30 de um build de nível 90

- **WHEN** o jogador está no nível 30 e o anel final tem +68 de vida e requisito de nível 40
- **THEN** o alvo para agora pede um anel que ele pode equipar no nível 30 com cerca de 40% da vida e das resistências do anel final, e o anel final aparece como objetivo, ainda não equipável

#### Scenario: Sem clique

- **WHEN** o jogador abre o guia ou muda o nível
- **THEN** nenhuma busca de trade é feita, e preços de outro nível somem

#### Scenario: Texto e busca iguais

- **WHEN** o jogador clica em "Price it" num slot
- **THEN** a busca usa exatamente os stats do texto "Now:" (mesma ordem, no máximo 3, mesmos mínimos)

#### Scenario: Nível muda durante a busca

- **WHEN** o nível muda enquanto um "Price it" está em andamento
- **THEN** a resposta dessa busca é descartada
