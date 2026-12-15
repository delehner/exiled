# vendor-helper Specification

## Purpose

Ajuda no vendedor: a string de busca do vendedor montada a partir da build (presets de upgrades e de bases de craft, dentro do limite de 250 caracteres do jogo) e o veredito de um item checado, copiada só no clique; o único envio ao jogo é o atalho opcional do ADR 0010.

## Requirements

### Requirement: String de busca do vendedor a partir do build

`upgrades::vendor::vendor_search` SHALL gerar, a partir do `BuildProfile`, uma string para a caixa de busca do vendedor do PoE 2: um grupo entre aspas com as alternativas separadas por `|` e, depois, um grupo entre aspas por filtro que todo item MUST casar.

Código: `crates/upgrades/src/vendor.rs` (`vendor_search`, `render`), `crates/domain/src/vendor.rs`

#### Scenario: Sem build

- **WHEN** não há build importado
- **THEN** a string é vazia e uma nota pede para importar um build

### Requirement: Preset de upgrades

O preset `upgrades` SHALL usar as linhas de prefixo, sufixo e explícitas dos itens do build (velocidade de movimento, resistências, vida, defesas, atributos e as demais pelo texto) e as bases dos itens não únicos. Linhas implícitas, de runa, de encantamento e de único MUST NOT entrar.

Código: `crates/upgrades/src/vendor.rs` (`upgrade_terms`, `stat_drafts`, `stat_pattern`)

#### Scenario: Upgrades do build

- **WHEN** o build tem botas raras com velocidade de movimento, resistência ao fogo e vida, dois anéis raros e um elmo único
- **THEN** a string começa com `"movement speed|` e inclui resistências, vida, destreza e as bases das botas e dos anéis, sem as linhas do elmo único nem a resistência implícita dos anéis

### Requirement: Padrões de resistência

Os padrões de resistência SHALL exigir a palavra antes do elemento (`to fire.*resi`, `(to|and) cold.*resi`, `(to|and) lightning resi`, `to chaos resi`, `all elemental resi`), para não casar com linhas de penetração.

Código: `crates/upgrades/src/vendor.rs` (`stat_drafts`)

#### Scenario: Penetração não é resistência

- **WHEN** um item do vendedor tem "Damage Penetrates 15% Fire Resistance"
- **THEN** nenhum padrão de resistência da string casa com essa linha

### Requirement: Preset de bases de craft

O preset `crafting_bases` SHALL usar as bases não únicas do build com os filtros "só normal ou mágico" e item level mínimo: o menor que o planner de crafting pede entre as bases. Sem planner carregado, a string SHALL sair sem o filtro de item level e com uma nota.

Código: `crates/upgrades/src/vendor.rs` (`crafting_terms`, `crafting_bases`, `item_level_at_least`)

#### Scenario: Bases de craft

- **WHEN** o planner pede item level 75 para as botas e 82 para os anéis
- **THEN** a string é `"sandsworn sandals|sapphire ring" "y: (n|m)" "m level: (7[5-9]|[8-9]\d)"`

#### Scenario: Sem dados de crafting

- **WHEN** os dados de crafting não estão carregados
- **THEN** a string é `"sandsworn sandals|sapphire ring" "y: (n|m)"` e uma nota diz que o item level não foi filtrado

### Requirement: Limite de caracteres e prioridade

A string MUST NOT passar de 250 caracteres (`SEARCH_LIMIT`). Os termos SHALL entrar por prioridade (filtros primeiro; depois velocidade de movimento, resistências, vida, outras defesas, atributos, outros stats e bases; um stat pedido por mais slots sobe), cada um só se a string continuar dentro do limite; os que não couberem SHALL ficar com status `over_limit`, nunca cortados no meio. O mesmo build SHALL dar sempre a mesma string.

Código: `crates/upgrades/src/vendor.rs` (`assemble`)

#### Scenario: Build grande

- **WHEN** os termos do build somam mais de 250 caracteres
- **THEN** a string tem no máximo 250 caracteres, começa pela velocidade de movimento e os termos de menor prioridade ficam `over_limit`

### Requirement: Termos escolhidos pelo jogador

O jogador SHALL poder desligar qualquer termo (inclusive filtros) pelo id; um termo desligado SHALL ficar com status `off` e fora da string. Texto literal (bases, linhas de mod) SHALL ir em minúsculas, com os caracteres de regex escapados e sem `"` nem `!`.

Código: `crates/upgrades/src/vendor.rs` (`assemble`, `escape`), `src/lib/VendorSearch.svelte`

#### Scenario: Termo desligado

- **WHEN** o jogador desliga "Movement speed"
- **THEN** `movement speed` sai da string e o termo fica `off`

#### Scenario: Só filtros sobrando

- **WHEN** no preset `crafting_bases` o jogador desliga todas as bases
- **THEN** a string é vazia (nunca só os filtros, que realçariam todo item normal ou mágico) e uma nota pede para ligar uma base

#### Scenario: Base com caracteres especiais

- **WHEN** uma base se chama `Odd "Base" (Test) v1.0`
- **THEN** o termo é `odd base \(test\) v1\.0` e as únicas aspas da string são as do grupo

### Requirement: Cópia só no clique, nada digitado no jogo

A string SHALL ir para o clipboard só quando o jogador clica em "Copy" (`copy_vendor_search`), uma escrita do texto do próprio exiled por clique. O exiled MUST NOT digitar, colar ou enviar a string ao jogo, nem ler a tela ou o clipboard para isso; o jogador a cola no vendedor. A única exceção é o atalho opcional (requisito seguinte).

Código: `src-tauri/src/vendor.rs`, `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/hud.rs` (`toast`), `crates/hotkey/src/press.rs`, `src/lib/VendorSearch.svelte`

#### Scenario: Copy

- **WHEN** o jogador clica em "Copy" no Upgrades view
- **THEN** o texto vai para o clipboard e nenhuma tecla é enviada ao jogo

### Requirement: Atalho opcional da busca no vendedor

Com o atalho da busca no vendedor (`vendor_hotkey`, desligado por padrão, ADR 0010), num aperto manual com a opção ligada e o Path of Exile 2 em primeiro plano, o exiled SHALL salvar o texto do clipboard, escrever a busca da seção Vendor (último preset e termos, ou "Upgrades for my build"), enviar Ctrl+F, Ctrl+A e Ctrl+V uma vez cada e devolver o clipboard anterior.

Código: o mesmo do requisito "Cópia só no clique, nada digitado no jogo".

#### Scenario: Atalho ligado com o jogo em primeiro plano

- **WHEN** a opção está ligada, o Path of Exile 2 está em primeiro plano, há um build e o jogador aperta F6 com "Good crafting bases" escolhido
- **THEN** o clipboard é salvo, recebe a busca desse preset, o jogo recebe Ctrl+F, Ctrl+A e Ctrl+V uma vez cada, nessa ordem, o clipboard anterior volta e o mini HUD mostra "Busca aplicada"

#### Scenario: Atalho sem o jogo em primeiro plano ou desligado

- **WHEN** a opção está desligada, ou o jogo não está em primeiro plano, e o atalho é apertado
- **THEN** nenhuma tecla é enviada, o clipboard não é lido nem escrito e nenhum toast aparece

#### Scenario: Falha no envio

- **WHEN** o jogo bloqueia a entrada (roda como administrador) depois do Ctrl+F
- **THEN** o envio para, o clipboard anterior volta e o mini HUD mostra o toast de falha

#### Scenario: Jogo perde o foco no meio

- **WHEN** o jogo deixa de estar em primeiro plano depois do Ctrl+F
- **THEN** Ctrl+A e Ctrl+V não são enviados, o clipboard anterior volta e o mini HUD mostra "O jogo não está em foco"

#### Scenario: Jogador copiou durante o aperto

- **WHEN** outro programa ou o jogador escreve no clipboard depois do texto do exiled
- **THEN** o clipboard anterior não é escrito por cima

### Requirement: Limites do atalho da busca no vendedor

Sem build ou sem termos ligados, o atalho MUST NOT enviar nada e SHALL mostrar um toast no mini HUD, sem abrir o overlay. O aperto MUST NOT repetir, rodar por timer ou outro gatilho, enviar Enter, clique, movimento do cursor ou qualquer outra tecla, nem ler a tela.

Código: o mesmo do requisito "Cópia só no clique, nada digitado no jogo".

#### Scenario: Sem build

- **WHEN** a opção está ligada, o jogo está em primeiro plano e não há build importado
- **THEN** nenhuma tecla é enviada, o clipboard não é tocado e o mini HUD mostra o toast pedindo um build e o overlay não abre

#### Scenario: Aperto durante o price check ou repetição da tecla

- **WHEN** o atalho é apertado enquanto um price check roda, ou menos de 600 ms depois do fim de um aperto (repetição da tecla segurada)
- **THEN** nada é enviado nem tocado no clipboard (no primeiro caso o mini HUD mostra o toast de ocupado)

### Requirement: Veredito "For your build" no price check

Depois de um price check (o mesmo Ctrl+C do ADR 0007), o price view SHALL mostrar uma linha "For your build" com o motivo, só com o `last_check`, o build e os dados de crafting já carregados, sem busca de trade nem nova leitura do clipboard. Itens que não são equipamento (moeda, gemas) SHALL ficar sem veredito.

Código: `crates/upgrades/src/vendor.rs` (`verdict`), `src-tauri/src/vendor.rs` (`get_build_verdict`), `src/lib/BuildVerdictLine.svelte`

#### Scenario: Moeda

- **WHEN** o item checado é uma Chaos Orb
- **THEN** não há veredito

### Requirement: Tipos de veredito

O veredito SHALL ser, nesta ordem: `upgrade` (score maior que o do item do build num slot em que cabe), `crafting_base` (base do build, normal ou mágica, não corrompida, com item level pelo menos o que o planner pede, ou não conferido sem dados), `useful` (pelo menos 2 dos stats do slot e 40% do valor do item do build) ou `not_useful`.

Código: `crates/upgrades/src/vendor.rs` (`verdict`, `crafting_verdict`)

#### Scenario: Anel melhor

- **WHEN** o item checado é um anel com mais vida e resistências que o anel do build
- **THEN** o veredito é `upgrade` para "Ring 1"

#### Scenario: Base com item level baixo

- **WHEN** o item checado é a base das botas do build, normal, item level 45, e o planner pede 75
- **THEN** o veredito é `not_useful` dizendo que o item level está abaixo de 75

#### Scenario: Botas para o leveling

- **WHEN** o item checado são botas raras com velocidade de movimento, resistência ao fogo e vida menores que as do build
- **THEN** o veredito é `useful` para "Boots"

#### Scenario: Um stat só não basta

- **WHEN** o slot do build pede só vida e o item checado tem 44% dessa vida
- **THEN** o veredito é `not_useful`, porque `useful` pede pelo menos 2 stats
