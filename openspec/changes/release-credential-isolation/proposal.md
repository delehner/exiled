## Why

Revisão do PR de integração do 1.0 (#82): o job `crafting-data` compilava e rodava o `xtask` (build scripts e proc-macros do Cargo) num job com o environment `release` e `id-token: write`, e o job `build` compilava o instalador num job com os segredos de assinatura no environment. Código de terceiros no build poderia alcançar o token OIDC ou os segredos. Pedida pela sessão principal na revisão do PR; tarefa já decidida.

## What Changes

- Invariante do `release.yml`: nenhum job com segredo ou token OIDC compila ou roda código do projeto; build só em jobs sem environment.
- `build` (Windows) sem environment: só gera o instalador sem assinatura e o guarda como artefato.
- `sign` (Linux, environment `release`, sem AWS): checkout esparso dos lockfiles, `npm ci --ignore-scripts`, baixa o instalador e só roda o `tauri signer sign`.
- `crafting-data-build` (sem environment, `cargo run --locked -p xtask -- crafting-publish`) gera os pacotes como artefato; `crafting-data` (environment `release`, OIDC) só baixa e sobe para o S3.
- `tree-data` sem environment e com `permissions: contents: read` explícito; `publish` continua só baixando artefatos.

## Capabilities

### Modified Capabilities

- `updater-release`: assinatura e publicação isoladas, agora com o invariante de jobs com credencial sem build.

## Impact

- `.github/workflows/release.yml`, `docs/release.md`, `data/README.md`; delta em `openspec/changes/crafting-data-importer` (job `crafting-data-build`).
- Nenhuma mudança no app; a próxima tag `v*` usa os jobs novos.
