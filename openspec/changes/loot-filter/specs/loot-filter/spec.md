## ADDED Requirements

### Requirement: Leitura sem perdas

O crate `filter` SHALL ler a sintaxe de filtro do PoE 2 sem perder nada: comentários, linhas em branco, terminadores de linha, BOM e sintaxe desconhecida ficam como estão, e `Document::to_text` MUST devolver o texto lido byte a byte. Só um texto maior que 5 MiB ou com byte NUL SHALL ser recusado.

Código: `crates/filter/src/document.rs`, `crates/filter/src/syntax.rs`

#### Scenario: Ida e volta

- **WHEN** um filtro com CRLF, BOM e uma linha de sintaxe desconhecida é lido e escrito de volta
- **THEN** o texto é idêntico ao original

#### Scenario: Arquivo que não é texto

- **WHEN** o texto tem um byte NUL
- **THEN** a leitura é recusada

### Requirement: Pasta de filtros confirmada

O app MUST NOT listar nem ler a pasta de filtros antes de o jogador confirmá-la. A proposta SHALL ser `Documents\My Games\Path of Exile 2` (Known Folder, segue o OneDrive); a escolha fica em `settings.json`. A listagem SHALL ter só os `*.filter` do primeiro nível (nunca `OnlineFilters`), abertos só para leitura, com acesso compartilhado, até 5 MiB.

Código: `src-tauri/src/filter.rs` (`filter_folder`, `filter_set_folder`, `filter_list`, `filter_read`)

#### Scenario: Primeiro uso

- **WHEN** a tela Filter abre e nenhuma pasta foi confirmada
- **THEN** a tela mostra a pasta proposta e pede a confirmação; nada é listado

#### Scenario: Arquivo grande demais

- **WHEN** um `.filter` tem mais de 5 MiB
- **THEN** ele não é lido e a tela diz o motivo

### Requirement: Blocos do exiled

O gerador SHALL produzir, só de dados recebidos (build e preços da poe2scout), blocos comentados com `# exiled: <motivo>`: uniques do build de faixa de preço, moedas por faixa (topo: 1 Divine Orb; meio: 10 Exalted Orbs), bases do build e raros das classes do build. Só condições e ações da lista permitida; nomes com aspas, `#` ou quebra de linha ficam de fora. Sem build ou sem preço do Divine Orb, os blocos que dependem deles SHALL ser omitidos com aviso.

Código: `crates/filter/src/generate.rs`

#### Scenario: Build com preços

- **WHEN** há um build com arco, aljava e elmo único de 40 Exalted Orbs, e preços de moedas
- **THEN** saem blocos de unique de faixa média, de moedas de topo e meio, das bases do build e das classes do build, nessa ordem

#### Scenario: Sem build

- **WHEN** não há build importado
- **THEN** só as faixas de preço saem e o aviso `no_build` é mostrado

### Requirement: Esconder inútil é conservador e opcional

"Esconder inútil" SHALL estar desligado por padrão. Quando ligado, o único bloco `Hide` MUST ter `Rarity Normal Magic`, `AreaLevel >= N` e só classes de arma e armadura que o build não usa; nunca moeda, único, raro, gema, mapa, waystone, joia, bijuteria, frasco ou amuleto. Se um slot de arma ou armadura não tem classe conhecida, o bloco SHALL ser omitido com aviso.

Código: `crates/filter/src/generate.rs` (`hide_block`, `EQUIPMENT_CLASSES`)

#### Scenario: Padrão

- **WHEN** as opções são as padrão
- **THEN** nenhum bloco `Hide` é gerado

#### Scenario: Classe desconhecida

- **WHEN** o slot da arma não tem classe
- **THEN** nenhum bloco `Hide` sai e o aviso `unknown_class` nomeia o slot

### Requirement: Arquivo novo, original intacto

O resultado SHALL ser um texto novo: cabeçalho (versão, data, origem, build, preços, atribuição, como voltar), blocos do exiled e a cópia intacta do original, ou, só com a flag `loot_filter_import` (desligada), um `Import` dele. O app MUST reler o resultado e não oferecê-lo se a releitura diferir, houver regra fora da lista ou a cópia não estiver intacta. Nome: `exiled - <nome original>.filter`, sem caracteres inválidos no Windows.

Código: `crates/filter/src/compose.rs`

#### Scenario: Cópia

- **WHEN** o filtro original é composto com os blocos
- **THEN** o resultado termina com o texto original, byte a byte, e os blocos do exiled vêm antes do primeiro bloco do original

#### Scenario: Regra fora da lista

- **WHEN** um bloco gerado tem uma regra desconhecida
- **THEN** a composição falha e nada é oferecido para salvar

### Requirement: Salvar só pelo diálogo

O app SHALL escrever o `.filter` só no clique em "Save filter" e só no caminho confirmado num diálogo nativo de salvar (Windows) que começa na pasta de filtros confirmada. O gravador é o mesmo do `.build`: nunca cria pasta, nunca substitui sem a pergunta do diálogo nem um arquivo cujo nome o app alterou. O app MUST NOT escrever em `OnlineFilters` nem alterar, renomear ou apagar arquivo existente.

Código: `src-tauri/src/fs_save.rs`, `src-tauri/src/filter.rs` (`filter_save`)

#### Scenario: Cancelar

- **WHEN** o jogador fecha o diálogo
- **THEN** nada é escrito

#### Scenario: Nome sem extensão

- **WHEN** o jogador digita um nome sem `.filter` e já existe um arquivo com o nome acrescido
- **THEN** o arquivo existente não é substituído e o app pede outro nome

### Requirement: Sem entrada no jogo

O app MUST NOT selecionar, recarregar ou ativar um filtro no jogo, nem enviar entrada a ele por causa do filtro. A tela SHALL dizer ao jogador para escolher o filtro em Options → Game → Item Filter e recarregá-lo.

Código: `src/lib/FilterPanel.svelte`

#### Scenario: Depois de salvar

- **WHEN** o arquivo é salvo
- **THEN** a tela mostra as instruções e o jogo não recebe nada

### Requirement: Filtro do NeverSink sob demanda

O app SHALL baixar o filtro PoE2 do NeverSink (MIT) só no clique do jogador, do GitHub oficial (`NeverSinkDev/NeverSink-Filter-for-PoE2`) na versão fixada no código, conferir o sha256 fixado, guardar no cache do app (nunca na pasta do jogo nem no repositório) e manter o cabeçalho e os créditos como estão. Um download com tamanho ou hash diferente MUST ser recusado. O rigor (sete níveis) SHALL escolher o arquivo.

Código: `src-tauri/src/filter.rs` (`filter_download_neversink`, `NEVERSINK`)

#### Scenario: Hash diferente

- **WHEN** o arquivo baixado tem outro sha256
- **THEN** ele é descartado e a tela mostra o erro

### Requirement: FilterBlade só como link

O app SHALL oferecer apenas um link "Open FilterBlade" (`https://www.FilterBlade.xyz?game=Poe2`), aberto no navegador no clique, e uma nota de que o `.filter` gerado pode ser enviado lá. O app MUST NOT acessar o FilterBlade por conta própria (sem scraping, sem endpoint privado, sem enviar dados).

Código: `src/lib/FilterPanel.svelte`

#### Scenario: Clique

- **WHEN** o jogador clica em "Open FilterBlade"
- **THEN** o navegador abre a URL e o app não faz nenhuma requisição ao site
