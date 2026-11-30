## ADDED Requirements

### Requirement: Importador só de desenvolvimento

O importador SHALL ser o crate `xtask` (`cargo xtask crafting-data --id <liga>`), MUST NOT ser dependência de nenhum crate distribuído e MUST NOT rodar no app: o app nunca lê o RePoE nem os arquivos do jogo. Ele SHALL usar o export do RePoE PoE 2 fixado no commit de `xtask/rules/<liga>/league.json`, registrar fonte, pin, versão do jogo e data no `manifest.json` e gerar os mesmos bytes para a mesma entrada.

Código: `xtask/src/main.rs`, `xtask/Cargo.toml`, `.cargo/config.toml`

#### Scenario: Patch novo

- **WHEN** o desenvolvedor muda o pin e a data em `league.json` e roda `cargo xtask crafting-data --id <liga>`
- **THEN** os arquivos gerados saem com ordem estável, e a diferença para o patch anterior pode ser revisada localmente

#### Scenario: Mesma entrada

- **WHEN** a publicação roda duas vezes sobre o mesmo pin e as mesmas regras
- **THEN** o pacote tem o mesmo SHA-256 e o mesmo nome

### Requirement: Dados do jogo fora do repositório

Os dados derivados dos arquivos do jogo MUST NOT ser commitados: `data/*/` SHALL ficar no `.gitignore`, exceto `data/synthetic/` e `data/passive-tree/` (só manifesto e README do guia; o arquivo gerado é ignorado lá), uma liga inventada que serve aos testes e de reserva no app e que SHALL se declarar sintética no `manifest.json`.

Código: `.gitignore`, `data/synthetic/`

#### Scenario: Liga gerada localmente

- **WHEN** o desenvolvedor gera `data/forbidden-rites/`
- **THEN** o git não a lista como arquivo novo

#### Scenario: Testes sem a liga real

- **WHEN** os testes rodam sem `data/forbidden-rites/` (CI)
- **THEN** os testes da liga sintética rodam e os da liga real dizem que foram pulados, sem falhar

### Requirement: Arquivos escritos à mão com fonte

`rules.json`, `currencies.json` e `essences.json` SHALL ser escritos à mão em `xtask/rules/<liga>/`, cada entrada com a fonte (notas de patch ou texto do jogo), e o importador SHALL só copiá-los para a pasta gerada, sem alterá-los.

Código: `xtask/rules/forbidden-rites/`

#### Scenario: Reimportar

- **WHEN** o xtask roda de novo
- **THEN** `rules.json`, `currencies.json` e `essences.json` da pasta gerada são iguais aos de `xtask/rules/<liga>/`

### Requirement: Publicação versionada

`cargo xtask crafting-publish` SHALL gerar um pacote por liga, nomeado pelo seu SHA-256, e um `index.json` com caminho, hash e tamanho de cada um, conferidos como o app confere. No release, `crafting-data-build` (sem credenciais) SHALL gerá-los e `crafting-data` SHALL só subir os pacotes (imutáveis) e depois o índice (sem cache) em `updates/crafting-data/`.

Código: `xtask/src/main.rs` (`publish`), `.github/workflows/release.yml` (`crafting-data-build`, `crafting-data`)

#### Scenario: Release

- **WHEN** uma tag `v*` é publicada
- **THEN** o índice em `https://exiled.denilsonlehner.com/updates/crafting-data/index.json` aponta para pacotes que já estão no bucket

### Requirement: Download verificado no app

`LeagueStore::load` SHALL ler o índice, reaproveitar o pacote em cache que o índice anuncia ou baixá-lo com o tamanho limitado ao do índice, e SHALL recusar o pacote se tamanho, SHA-256, formato, id da liga, loader ou motor não baterem. O crate MUST NOT fazer rede: o app passa um `Fetch`.

Código: `crates/crafting/src/remote.rs`, `crates/crafting/tests/remote.rs`

#### Scenario: Pacote adulterado

- **WHEN** o pacote baixado não tem o SHA-256 do índice
- **THEN** ele não é usado nem guardado, e o app usa o cache anterior ou a liga sintética, com o motivo

#### Scenario: Caminho malicioso no índice

- **WHEN** uma entrada do índice aponta para fora da pasta da liga
- **THEN** ela é recusada sem download

### Requirement: Reserva quando o download falha

Em qualquer falha do download ou da verificação, `LeagueStore::load` SHALL usar o pacote em cache mais novo que ainda confere e, sem ele, a liga sintética embutida, informando a origem (`DataOrigin`) e o motivo para a UI avisar que os números estão desatualizados ou são sintéticos.

Código: `crates/crafting/src/remote.rs`, `crates/crafting/tests/remote.rs`

#### Scenario: Sem rede

- **WHEN** o índice não responde
- **THEN** o app usa o último pacote em cache que confere, marcado como desatualizado

#### Scenario: Sem rede e sem cache

- **WHEN** o índice não responde e não há cache válido
- **THEN** o app usa a liga sintética, marcada como tal

### Requirement: Loader da pasta da liga

`League::load` SHALL montar o `Dataset` do motor a partir de `data/<liga>/` (ou de um pacote publicado), recusando arquivos inválidos com o nome do arquivo e o erro, e um teste SHALL carregar todas as pastas de liga de `data/*/` presentes e checar a integridade referencial (classes com bases, pools com mods existentes do afixo certo, tiers em ordem de nível, caps por classe com classe existente).

Código: `crates/crafting/src/loader.rs`, `crates/crafting/tests/league_data.rs`

#### Scenario: Campo desconhecido no manifest

- **WHEN** `manifest.json` tem um campo fora do esquema
- **THEN** o load falha com `LoadError` apontando `manifest.json`

### Requirement: Só pastas de liga contam como liga

`League::folders` SHALL devolver só as pastas de `data/` cujo `manifest.json` tem o campo `league`; outros dados do jogo em `data/` (como `data/passive-tree/` do guia) SHALL ficar de fora. Uma pasta com `manifest.json` inválido SHALL contar como liga, para falhar no load em vez de sumir.

Código: `crates/crafting/src/loader.rs` (`League::folders`), `crates/crafting/tests/league_data.rs` (`folders_skip_non_league_data`)

#### Scenario: Árvore passiva ao lado das ligas

- **WHEN** `data/` tem `synthetic/` e `passive-tree/`
- **THEN** o teste de integridade carrega só `synthetic/`

### Requirement: Regras de limite e caps nos dados

O limite de 1 mod crafted e 1 desecrated, os caps de afixo por raridade e por classe (joia rara 2+2) e os tiers por base SHALL vir dos dados da liga e MUST NOT ser fixados no código: o loader SHALL levar os limites para `Dataset::limits` e os caps por classe para `classes[].rarities`, que o motor aplica.

Código: `xtask/rules/forbidden-rites/rules.json`, `crates/crafting/src/loader.rs`, `crates/crafting/tests/league_data.rs`

#### Scenario: Joia rara

- **WHEN** a liga é carregada
- **THEN** a classe `Jewel` tem caps de 2 prefixos e 2 sufixos no rare, e o `Dataset` tem 1 crafted e 1 desecrated como limites

### Requirement: Tipo e tags dos mods

O loader SHALL marcar cada mod com `kind` (regular, crafted, desecrated) e com as tags do mod, e o importador SHALL acrescentar `ulaman`, `amanamu` ou `kurgal` aos mods desecrated, para os omens que filtram por tag.

Código: `xtask/src/main.rs` (`mod_tags`), `crates/crafting/src/loader.rs`

#### Scenario: Mods desecrated

- **WHEN** a liga real é carregada
- **THEN** os mods desecrated chegam ao motor com `kind` desecrated e a tag do seu deus

### Requirement: Item parseado para o motor

`Engine::from_parsed` SHALL converter um `item_parser::Item` no item do motor, casando cada mod pelo template, afixo, faixa de valores e tier, e SHALL reportar o que não casou, o que foi deixado de fora de propósito (implícitos, runas, crafted, desecrated) e o que ficou ambíguo; MUST NOT inventar um mod.

Código: `crates/crafting/src/from_parsed.rs`

#### Scenario: Mod que os dados não têm

- **WHEN** o item checado tem uma linha explícita que não existe nos dados
- **THEN** a linha aparece em `unmatched` e o item segue sem ela

### Requirement: Dados mínimos e atribuição

Os dados publicados SHALL guardar só os campos que o motor usa (ids, níveis, grupos, tags, faixas, texto do mod), sem arte, áudio ou conteúdo do PoE2DB, wiki ou Craft of Exile, e `NOTICE`, `data/NOTICE`, `data/README.md` e `manifest.json` SHALL dizer que os dados derivam dos arquivos do jogo e pertencem à GGG.

Código: `NOTICE`, `data/README.md`, `xtask/src/main.rs` (manifest)

#### Scenario: Pedido de remoção

- **WHEN** a GGG pedir a remoção dos dados
- **THEN** os pacotes e o índice são removidos de `updates/crafting-data/` e o app passa a usar a liga sintética

### Requirement: Desempenho com dados reais

O motor SHALL avaliar alvos e otimizar estratégias sobre o pool real (1.711 mods regulares e 241 desecrated) dentro dos orçamentos de tempo e estados do motor, verificado por um teste de tempo quando a liga foi gerada localmente.

Código: `crates/crafting/tests/league_data.rs` (`real_pool_evaluates_quickly`, `real_pool_timings_and_validation`)

#### Scenario: Pool real

- **WHEN** o teste de tempo carrega `data/forbidden-rites/`, avalia estratégias e roda `Engine::optimize` com a política do MDP
- **THEN** tudo termina dentro do orçamento, e a chance exata (agrupada) fica perto da simulada
