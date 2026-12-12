## Why

Os dados derivados do jogo (pacotes de crafting em `updates/crafting-data/` e a árvore de passivas do guia em `updates/data/passive-tree/`) só são publicados pelo `release.yml` numa tag `v*`. No início do PoE 2 1.0 (2026-12-11) as regras e os pins mudam antes de uma versão nova do app, e os jogadores ficam com a liga sintética até a próxima release. No teste do instalador do 1.0 (PR #83) o app do Denilson só tinha os dados sintéticos e a árvore deu HTTP 404 porque nada tinha sido publicado. Pedida pela sessão principal (tarefa "publicar dados sem release do app"); conta como aprovada (ADR 0008 do handbook).

## What Changes

- Workflow novo `.github/workflows/data.yml` ("App: Data"): `workflow_dispatch` e agendamento semanal, só na `main`; jobs `verify` (ref é `refs/heads/main`), `tree-data` e `crafting-data-build` (sem environment, sem segredos, compilam e geram os artefatos, iguais aos do `release.yml`) e `publish` (environment `data`, OIDC, nada compilado nem checkout: sobe a árvore em `updates/data/passive-tree/`, os pacotes em `updates/crafting-data/` e o `index.json` por último, e invalida o índice).
- Environment novo `data` no GitHub (deployment branch só `main`, só o segredo `AWS_DATA_ROLE_ARN`, nenhuma chave de assinatura); o `release` continua só com tags `v*`.
- Role nova no `exiled-site` (`us-east-1-exiled-data-production`), que confia só em `environment:data` e só escreve em `updates/crafting-data/` e `updates/data/`: nunca `latest.json` nem instalador. Branch `agent/exiled-data-role` no `exiled-site`.
- `docs/release.md`, `data/README.md`, `data/passive-tree/README.md` e `CLAUDE.md`: como publicar dados sem release.

## Capabilities

### Modified Capabilities

- `updater-release`: publicação dos dados sem release do app, isolada das credenciais de assinatura e do `latest.json`.

## Impact

- Nenhuma mudança no app: ele já baixa, confere e usa o índice publicado.
- Antes do primeiro run: merge e apply da role no `exiled-site`, environment `data` com o segredo `AWS_DATA_ROLE_ARN`.
- Risco: um pacote gerado na `main` com regra que só um engine mais novo entende é recusado pelos apps antigos (caem no cache anterior ou na liga sintética); regra que exige engine novo sai com uma release, não pelo `data.yml`. Um run do `data.yml` e o job `crafting-data` de uma release ao mesmo tempo escrevem o mesmo `index.json`; vale o último (nomes por hash, nada quebra).
