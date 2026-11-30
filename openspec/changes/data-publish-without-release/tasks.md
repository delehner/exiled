## 1. Workflow

- [x] 1.1 `.github/workflows/data.yml`: `workflow_dispatch` e semanal, só `main`
- [x] 1.2 `tree-data` e `crafting-data-build` sem environment, sem segredos
- [x] 1.3 `publish` no environment `data` (OIDC `AWS_DATA_ROLE_ARN`), só baixa artefatos e roda a AWS CLI; `index.json` por último
- [x] 1.4 `docs/release.md`, `data/README.md`, `data/passive-tree/README.md`, `CLAUDE.md`

## 2. Infraestrutura (delehner/exiled-site)

- [x] 2.1 Role `us-east-1-exiled-data-production` na branch `agent/exiled-data-role`
- [ ] 2.2 PR, `plan` e merge no `exiled-site` (apply automático)
- [ ] 2.3 Environment `data` (só `main`) e segredo `AWS_DATA_ROLE_ARN` neste repositório

## 3. Verificação

- [x] 3.1 YAML válido, actionlint, `openspec validate --all --strict`
- [ ] 3.2 Primeiro run do `data.yml` na `main` publica `updates/crafting-data/index.json` e a árvore
