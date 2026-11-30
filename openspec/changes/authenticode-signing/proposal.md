## Why

O instalador NSIS do exiled só tem a assinatura minisign do updater do Tauri, que o Windows não reconhece: SmartScreen e antivírus bloqueiam ou avisam. Assinatura Authenticode resolve; o programa gratuito para código aberto da SignPath Foundation fornece o certificado. Change pedida explicitamente pelo Denilson (escolheu a SignPath). Fica sem PR até a SignPath aprovar o projeto e o #82 entrar na `main` (ADR 0012).

## What Changes

- Novo job `authenticode` no `release.yml` (Linux, environment `release`, segredo `SIGNPATH_API_TOKEN`, nada compilado): envia o instalador sem assinatura do job `build` à SignPath (`signpath/github-action-submit-signing-request`, verificação de origem) e guarda o instalador assinado.
- O job `sign` (minisign do updater) passa a assinar o instalador já assinado em Authenticode, e não o do `build`.
- `.signpath/artifact-configuration.xml` (ZIP com o `.exe` assinado em Authenticode).
- Seção "Code signing policy" no README (exigida pela SignPath) e `docs/release.md` com a configuração e o fluxo.

## Capabilities

### Modified Capabilities

- `updater-release`: o instalador publicado é assinado em Authenticode antes da assinatura do updater.

## Impact

- `.github/workflows/release.yml`, `.signpath/`, `README.md`, `docs/release.md`.
- Pré-requisitos fora do código (pendências do Denilson): repositório público com licença OSI (hoje privado e `UNLICENSED`), aprovação da SignPath Foundation, projeto e política de assinatura na SignPath, token no environment `release`. O workflow só funciona depois disso; até lá, não mesclar.
- Nenhuma mudança no app.
