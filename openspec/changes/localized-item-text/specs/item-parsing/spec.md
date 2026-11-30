## MODIFIED Requirements

### Requirement: Rust puro e só cliente em inglês

O crate `item_parser` SHALL ser Rust puro, sem Tauri, rede ou arquivos. `parse(text)` SHALL ler o texto do cliente em inglês; `parse_localized(text, dictionaries)` SHALL ler qualquer cliente, traduzindo o texto de outro idioma para o layout em inglês antes de `parse`. `Item.language` SHALL dizer o idioma do cliente.

Código: `crates/item_parser/src/lib.rs`, `crates/item_parser/src/lang.rs`

#### Scenario: Biblioteca isolada

- **WHEN** `cargo test -p item_parser` roda sem rede
- **THEN** todos os testes passam usando só as fixtures locais

#### Scenario: Inglês sem dicionário

- **WHEN** `parse_localized` recebe o texto de um anel raro em inglês e nenhum dicionário
- **THEN** devolve o mesmo `Item` que `parse`, com `language` `en`

## ADDED Requirements

### Requirement: Dicionários a partir do site oficial de trade

Um `Dictionary` SHALL vir só das listas públicas (`/api/trade2/data/stats`, `items`, `static`, `filters`) do site oficial de trade do idioma e do site em inglês, geradas por `cargo xtask item-text`. Os arquivos gerados MUST NOT ir para o git; rótulos escritos à mão ficam em `xtask/rules/item-text/<code>.json`, com a fonte.

Código: `xtask/src/item_text.rs`, `xtask/rules/item-text/`, `crates/item_parser/src/lang.rs` (`Dictionary`)

#### Scenario: Moeda pelo id

- **WHEN** o `static` em inglês tem `exalted` = "Exalted Orb" e o português `exalted` = "Orbe Exaltado"
- **THEN** "Orbe Exaltado" vira "Exalted Orb", do tipo moeda

### Requirement: Pareamento dos textos

Stats SHALL ser pareados pelo id do trade, sem o sufixo "(Local)"; itens estáticos pelo id; únicos por posição quando as contagens batem; bases pelas bases dos únicos e por posição entre âncoras. Um nome que leve a dois nomes em inglês MUST ser descartado.

Código: `xtask/src/item_text.rs` (`stats`, `names`, `align`)

#### Scenario: Stat local

- **WHEN** o site em inglês tem "#% increased Physical Damage (Local)" e o português "#% de aumento de Dano Físico (Local)" com o mesmo id
- **THEN** o dicionário mapeia "#% de aumento de dano físico" para "#% increased Physical Damage"

### Requirement: Detecção do idioma

O idioma SHALL ser detectado pela palavra de raridade do dicionário no valor de uma linha do cabeçalho; sem ela, pela escrita (kana, hangul, han, cirílico, latino). Entre candidatos, SHALL vencer o dicionário que reconhece mais linhas. Texto com cara de item sem idioma reconhecido SHALL dar `ParseError::UnknownLanguage`.

Código: `crates/item_parser/src/lang.rs` (`candidates`, `by_script`, `known_lines`, `not_english_error`)

#### Scenario: Português e espanhol

- **WHEN** um anel raro em português ("Raro") é lido com os dicionários de português e espanhol
- **THEN** os dois são candidatos e o item sai com `language` `pt-BR`

#### Scenario: Russo sem dicionário

- **WHEN** um anel raro em russo é lido sem dicionários
- **THEN** o erro é `UnknownLanguage`

### Requirement: Tradução para o layout em inglês

O cabeçalho SHALL ser lido por posição; item level pelo rótulo ou por uma seção de uma linha `Chave: número`; qualidade e pilha pelo rótulo ou pela forma do valor; cada linha de mod pelo texto do stat, com os números do jogo na mesma ordem. Uma linha sem tradução MUST ficar como o jogo escreveu.

Código: `crates/item_parser/src/lang.rs` (`translate`, `translate_header`, `single_line`, `property`, `mod_line`)

#### Scenario: Anel raro em japonês

- **WHEN** o texto tem "アイテムレアリティ: レア", a base "サファイアの指輪", "アイテムレベル: 81", uma seção "冷気耐性 +24% (marcador)" e depois "最大ライフ +68"
- **THEN** o item é raro, "Sapphire Ring", item level 81, com o implícito "+24% to Cold Resistance" e o explícito "+68 to maximum Life"

### Requirement: Nunca chutar o tipo do mod

Um cabeçalho `{ ... }` cujo tipo os rótulos não reconhecem MUST fazer todos os cabeçalhos saírem, com os mods lidos como texto simples. Seções de mods com stats antes da última, de tipo desconhecido, SHALL ser marcadas como implícitas.

Código: `crates/item_parser/src/lang.rs` (`translate`, `advanced_header`)

#### Scenario: Ctrl+Alt+C com cabeçalhos desconhecidos

- **WHEN** um arco em russo vem com cabeçalhos `{ ... }` que os rótulos não reconhecem
- **THEN** o item sai com `advanced` falso e os quatro mods explícitos, com as faixas de valores preservadas

### Requirement: Cliente Tencent recusado

Texto do cliente Tencent (`zh-CN`, realm `tencent`, dicionário com `supported` falso) SHALL dar `ParseError::UnsupportedLanguage`: o realm tem ligas e economia próprias, e os preços internacionais não valem lá.

Código: `crates/item_parser/src/lang.rs` (`parse_localized`), `xtask/rules/item-text/zh-CN.json`

#### Scenario: Anel em chinês simplificado

- **WHEN** um anel raro com "物品稀有度: 稀有" é lido com os dicionários
- **THEN** o erro é `UnsupportedLanguage(ChineseSimplified)`

### Requirement: Publicação dos dicionários

Os workflows de release e **App: Data** SHALL rodar `cargo xtask item-text` e enviar a saída para `updates/data/item-text/`: os arquivos `<code>/<sha256>.json` primeiro (imutáveis) e o `index.json` por último (sem cache).

Código: `.github/workflows/release.yml`, `.github/workflows/data.yml`, `xtask/src/item_text.rs` (`run`)

#### Scenario: Dicionário novo no dia do lançamento

- **WHEN** a GGG muda os textos dos stats e o **App: Data** roda
- **THEN** o `index.json` aponta para os novos arquivos e o app os baixa ao iniciar, sem nova versão
