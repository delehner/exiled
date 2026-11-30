## ADDED Requirements

### Requirement: Dados publicados sem release do app

O `data.yml` SHALL publicar só os dados do jogo (árvore de passivas, pacotes de crafting e o `index.json` por último), por `workflow_dispatch` ou semanalmente, só da `main`. Jobs que compilam MUST NOT ter environment, segredo ou `id-token`; o upload SHALL usar o environment `data` (só `main`, sem chave de assinatura), com uma role que MUST NOT escrever `latest.json` nem instaladores.

Código: `.github/workflows/data.yml`, `docs/release.md`

#### Scenario: Regra nova de crafting na main

- **WHEN** o Denilson roda o "App: Data" na `main` depois do merge de uma regra em `xtask/rules/`
- **THEN** o índice em `updates/crafting-data/index.json` aponta para o pacote novo, sem versão nova do app

#### Scenario: Run fora da main

- **WHEN** o workflow roda de outra branch
- **THEN** o job `verify` falha e nada é compilado nem publicado

#### Scenario: Instalador intocado

- **WHEN** o `data.yml` publica
- **THEN** `updates/latest.json` e os instaladores não mudam
