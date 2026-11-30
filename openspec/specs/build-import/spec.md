# build-import Specification

## Purpose

Importação de uma build do Path of Building (fork PoE 2): o jogador cola o código de exportação na view Build, o crate `build` o decodifica num `Build` tipado e o app guarda só o código em `build.json`. Sem rede, sem código ou dados do PoB embutidos.

## Requirements

### Requirement: Decodificação do código de exportação

`build::decode` SHALL aceitar o código do "Import/Export Build" do PoB: base64 URL-safe (o alfabeto padrão e padding opcional também), espaços ignorados, inflado com zlib ou gzip, até o XML com raiz `<PathOfBuilding2>` lido com `roxmltree`.

Código: `crates/build/src/lib.rs` (`decode`, `decode_to_xml`, `inflate`), `crates/build/src/xml.rs`

#### Scenario: Código real

- **WHEN** o código de uma fixture `tests/fixtures/real_*.code` é decodificado
- **THEN** o resultado tem classe, ascendência, nível, árvore, skills e itens da build

### Requirement: Limites contra entradas maliciosas

O decodificador MUST recusar código acima de 2 MiB (`CodeTooLong`), XML inflado acima de 8 MiB (`TooLarge`, lendo no máximo esse tanto) e XML com DTD (`allow_dtd: false`, contra bombas de entidades).

Código: `crates/build/src/lib.rs` (`MAX_CODE_LEN`, `MAX_XML_LEN`, `inflate`), `crates/build/src/xml.rs` (`ParsingOptions`)

#### Scenario: Zip bomb

- **WHEN** o código infla para 9 MiB de espaços
- **THEN** `decode` devolve `TooLarge` sem guardar mais de 8 MiB + 1 byte

### Requirement: Erros claros de importação

`decode` SHALL devolver um erro distinto para código vazio, base64 inválido, dado que não é zlib/gzip, texto que não é UTF-8, XML malformado, raiz diferente de `PathOfBuilding2` (sugerindo build de PoE 1), XML sem `<Build>` e atributo inválido.

Código: `crates/build/src/lib.rs` (`DecodeError`)

#### Scenario: Build de Path of Exile 1

- **WHEN** o código decodifica para um XML com raiz `PathOfBuilding`
- **THEN** o erro diz que a raiz é `PathOfBuilding`, esperava `PathOfBuilding2`, e pergunta se é uma build de Path of Exile 1

### Requirement: Itens convertidos e texto bruto preservado

O texto de cada item do PoB SHALL ser convertido para o layout do Ctrl+C do jogo e lido com o `item_parser`; o texto bruto (`raw`) MUST ser sempre guardado, e `item` SHALL ficar `None` quando a conversão ou o parser falhar.

Código: `crates/build/src/item_text.rs`, `crates/build/src/model.rs` (`BuildItem`)

#### Scenario: Item que o parser não lê

- **WHEN** um item do PoB não converte para um texto que o `item_parser` aceita
- **THEN** o `BuildItem` tem `item = None` e `raw` com o texto do PoB

### Requirement: Sem rede e sem código do PoB

O crate `build` MUST NOT fazer requisições: links de sites de build (pobb.in, poe.ninja) não são buscados, e a UI SHALL pedir o código de exportação. Só o formato de exportação SHALL ser lido; código e dados do PoB MUST NOT ser copiados.

Código: `crates/build/src/lib.rs`, `crates/build/Cargo.toml`, `src/lib/BuildPanel.svelte`, `docs/research/pob-poe2-format.md`

#### Scenario: Link colado

- **WHEN** o jogador cola um link do pobb.in
- **THEN** nenhuma requisição é feita e a importação falha com erro de código inválido

### Requirement: Resumo da build no overlay

`Build::summary` SHALL dar classe, ascendência, nível, skill principal, os grupos de skill do conjunto ativo (com skills e suportes) e o equipamento do conjunto de itens ativo. `Build::equipped_items` SHALL listar uma entrada por item (um item em dois slots aparece uma vez, com os dois) na ordem canônica de slots.

Código: `crates/build/src/summary.rs` (`SLOT_ORDER`, `summary`, `equipped_items`)

#### Scenario: Arma também no swap

- **WHEN** a mesma arma está em "Weapon 1" e "Weapon 1 Swap"
- **THEN** `equipped_items` a lista uma vez com os slots `["Weapon 1", "Weapon 1 Swap"]`

### Requirement: Só o código salvo em build.json

`import_build` SHALL decodificar o código colado, torná-lo a build ativa e salvar só o código em `build.json` no diretório de configuração do app, de forma atômica (arquivo temporário e rename). O código MUST NOT ser registrado em log. `clear_build` SHALL apagar o arquivo e a build da memória.

Código: `src-tauri/src/builds.rs` (`Stored`, `save`, `import_build`, `clear_build`, `Builds::load`)

#### Scenario: Reabrir o app

- **WHEN** o jogador importa uma build e reinicia o app
- **THEN** a build volta a partir do código em `build.json`, decodificada no primeiro uso

#### Scenario: Arquivo inválido

- **WHEN** `build.json` está corrompido na partida
- **THEN** o app ignora o arquivo, sem build, e o log traz só linha e coluna do erro, nunca o conteúdo

### Requirement: Importar e remover excluem o preço da build

Importar ou remover a build MUST ser recusado enquanto a build está sendo precificada ou alterada, com a mensagem "The build is being priced; cancel it first" (ou "is being changed"). Importar uma nova build SHALL descartar o último preço.

Código: `src-tauri/src/builds.rs` (`busy`, `busy_message`, `import_build`)

#### Scenario: Importar durante o preço

- **WHEN** o jogador tenta importar outra build durante "Price this build"
- **THEN** a importação é recusada com "The build is being priced; cancel it first"

### Requirement: Fixtures reais anonimizadas

Os testes do crate `build` SHALL usar fixtures em `crates/build/tests/fixtures/`: `real_*.code` são exportações reais com identificadores zerados, e as sintéticas MUST dizer isso num comentário de cabeçalho.

Código: `crates/build/tests/real.rs`, `crates/build/tests/decode.rs`, `crates/build/tests/fixtures/`

#### Scenario: Nova fixture

- **WHEN** um PR adiciona uma fixture sintética
- **THEN** a fixture começa com um comentário dizendo que é sintética
