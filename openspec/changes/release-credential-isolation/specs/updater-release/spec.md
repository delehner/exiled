## MODIFIED Requirements

### Requirement: Assinatura e publicação isoladas

O build SHALL rodar num job sem environment nem segredos (`tauri build --no-sign`) e um job `sign` com o environment `release` SHALL só assinar o artefato. Job com segredo ou `id-token: write` MUST NOT compilar nem rodar código do projeto. A publicação SHALL subir instalador e assinatura em `updates/` e `latest.json` por último, invalidando-o; versão já publicada de outro build MUST ser recusada.

Código: `.github/workflows/release.yml`, `docs/release.md`

#### Scenario: Reexecutar a publicação do mesmo artefato

- **WHEN** o job `publish` roda de novo com o mesmo artefato
- **THEN** a publicação conclui sem erro

#### Scenario: Build sem credencial

- **WHEN** uma tag `v*` dispara o release
- **THEN** os jobs que compilam (`build`, `tree-data`, `crafting-data-build`) rodam sem environment, sem segredos e sem token OIDC
