## ADDED Requirements

### Requirement: Importador só de desenvolvimento

O importador SHALL ser o crate `xtask` (`cargo xtask crafting-data`), MUST NOT ser dependência de nenhum crate distribuído e MUST NOT rodar no app: nada de dados de crafting é baixado em tempo de execução. Ele SHALL usar por padrão o export do RePoE PoE 2 fixado num commit e registrar fonte, pin, versão do jogo e data no `manifest.json`.

Código: `xtask/src/main.rs`, `xtask/Cargo.toml`, `.cargo/config.toml` (branch `agent/71-crafting-data-import`)

#### Scenario: Patch novo

- **WHEN** o desenvolvedor roda `cargo xtask crafting-data --league <nome> --out data/<pasta>` com um pin novo
- **THEN** os arquivos gerados saem com ordem estável, e a diferença para o patch anterior aparece como diff revisável

#### Scenario: App instalado

- **WHEN** o app roda na máquina do jogador
- **THEN** ele só lê o JSON em `data/`, sem baixar dados de crafting

### Requirement: Arquivos escritos à mão com fonte

`rules.json`, `currencies.json` e `essences.json` SHALL ser escritos à mão, cada entrada com a fonte (notas de patch ou texto do jogo), e o importador MUST NOT sobrescrevê-los.

Código: `data/forbidden-rites/rules.json`, `data/forbidden-rites/currencies.json`, `data/forbidden-rites/essences.json`

#### Scenario: Reimportar

- **WHEN** o xtask roda de novo na mesma pasta
- **THEN** `rules.json`, `currencies.json` e `essences.json` continuam iguais

### Requirement: Loader da pasta da liga

`League::load` SHALL montar o `Dataset` do motor a partir de `data/<liga>/`, recusando arquivos inválidos com o nome do arquivo e o erro, e um teste SHALL carregar todas as pastas de `data/*/` e checar a integridade referencial (mods de essência existem, grupos existem, tiers em ordem de nível).

Código: `crates/crafting/src/loader.rs`

#### Scenario: Campo desconhecido no manifest

- **WHEN** `manifest.json` tem um campo fora do esquema
- **THEN** o load falha com `LoadError` apontando `manifest.json`

#### Scenario: Essência com mod inexistente

- **WHEN** uma essência referencia um mod que não está em `mods.json`
- **THEN** o teste de integridade falha (incerto: teste ainda não escrito na branch)

### Requirement: Regras de limite e caps nos dados

O limite de 1 mod crafted e 1 desecrated, os caps de afixo por raridade, os caps 2+2 de joia rara e os tiers por base SHALL vir dos dados da liga e MUST NOT ser fixados no código.

Código: `data/forbidden-rites/rules.json`, `crates/crafting/src/loader.rs` (`League`)

#### Scenario: Joia rara

- **WHEN** o motor avalia uma joia rara
- **THEN** ela aceita no máximo 2 prefixos e 2 sufixos, conforme `rules.json`

### Requirement: Item parseado para o motor

`Engine::from_parsed` SHALL converter um `item_parser::Item` no item do motor, casando cada mod pelo template, afixo, faixa de valores e tier, e SHALL reportar o que não casou, o que foi deixado de fora de propósito (implícitos, runas, crafted, desecrated) e o que ficou ambíguo; MUST NOT inventar um mod.

Código: `crates/crafting/src/from_parsed.rs`

#### Scenario: Mod que os dados não têm

- **WHEN** o item checado tem uma linha explícita que não existe nos dados
- **THEN** a linha aparece em `unmatched` e o item segue sem ela

### Requirement: Dados mínimos e atribuição

`data/` SHALL guardar só os campos que o motor usa (ids, níveis, grupos, tags, faixas, texto do mod), sem arte, áudio ou conteúdo do PoE2DB, wiki ou Craft of Exile, e `NOTICE`, `data/README.md` e `manifest.json` SHALL dizer que os dados derivam dos arquivos do jogo e pertencem à GGG.

Código: `NOTICE`, `data/README.md`, `data/forbidden-rites/manifest.json`

#### Scenario: Pedido de remoção

- **WHEN** a GGG pedir a remoção dos dados
- **THEN** a pasta é removida prontamente (pesquisa, seção 1.3)

### Requirement: Desempenho com dados reais

O motor SHALL avaliar alvos sobre o pool real de cerca de 2.600 mods dentro dos orçamentos de tempo e estados do motor, verificado por um teste de desempenho.

Código: planejado em `crates/crafting/tests/`

#### Scenario: Pool real

- **WHEN** o teste de desempenho carrega `data/forbidden-rites/` e avalia uma estratégia
- **THEN** a avaliação termina dentro do orçamento, exata ou simulada
