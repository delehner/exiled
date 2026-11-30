# updater-release Specification

## Purpose

Atualização automática do app pelo updater oficial do Tauri, servida de `https://exiled.denilsonlehner.com/updates/latest.json`, instalada só depois do clique do jogador (ADR 0003), e o fluxo de release que publica instaladores assinados (`release.yml`, `docs/release.md`).

## Requirements

### Requirement: Verificação ao iniciar e sob pedido

O app SHALL verificar atualizações uma vez ao iniciar, em segundo plano, sem bloquear os atalhos, e quando o jogador pede (**Check for updates** no tray ou nas configurações). Na verificação de início, só uma atualização encontrada SHALL ser anunciada (erros só no log); numa verificação pedida, "atualizado" e erros MUST ser mostrados também.

Código: `src-tauri/src/updater.rs` (`init`, `check_in_background`, `check_update`), `src-tauri/src/lib.rs` (`on_tray_menu`), `src/lib/UpdateCheck.svelte`

#### Scenario: Check for updates pelo tray

- **WHEN** o jogador escolhe **Check for updates** no tray e já está na última versão
- **THEN** o overlay aparece e o banner informa que está atualizado

#### Scenario: Erro na verificação de início

- **WHEN** a verificação de início falha por falta de rede
- **THEN** o erro vai para o log como `update check failed` e nada aparece no overlay

### Requirement: Instalação só depois do clique

Nada MUST ser baixado nem instalado antes do clique do jogador em "Install and restart". O clique SHALL baixar o instalador, verificar a assinatura, rodar o NSIS em modo passivo e reiniciar o app; um segundo clique durante a instalação MUST ser recusado.

Código: `src-tauri/src/updater.rs` (`install_update`, `Pending`), `src/lib/UpdateBanner.svelte`, `src-tauri/tauri.conf.json` (`plugins.updater.windows.installMode`)

#### Scenario: Atualização encontrada

- **WHEN** a verificação encontra a versão X
- **THEN** o banner mostra a versão X com o botão "Install and restart" e nenhum download começa até o clique

### Requirement: Só do nosso site e assinado

O endpoint SHALL ser `https://exiled.denilsonlehner.com/updates/latest.json`, com `requireSignedVersion` ligado e a chave pública minisign em `tauri.conf.json`. O app MUST recusar instalador que não seja HTTPS nesse host sem porta, e build com a chave placeholder MUST NOT contatar o endpoint.

Código: `src-tauri/src/updater.rs` (`SITE_HOST`, `is_trusted_download`, `pubkey_is_set`), `src-tauri/tauri.conf.json` (`plugins.updater`)

#### Scenario: URL de outro host

- **WHEN** `latest.json` aponta o instalador para outro domínio
- **THEN** a verificação devolve erro `the update is not hosted on exiled.denilsonlehner.com; ignoring it`

### Requirement: Sem telemetria no updater

As únicas requisições do updater SHALL ser o GET de `latest.json` (limite de 15 s) e, depois do clique, o do instalador (limite de 300 s); nada sobre o jogador ou a máquina MUST ser enviado além do que qualquer requisição HTTP carrega.

Código: `src-tauri/src/updater.rs` (`CHECK_TIMEOUT`, `DOWNLOAD_TIMEOUT`), `docs/adr/0003-auto-update.md`

#### Scenario: Verificação

- **WHEN** o app verifica atualizações
- **THEN** a única requisição é o GET de `latest.json` no nosso site

### Requirement: Workflow de release por tag

`.github/workflows/release.yml` SHALL rodar no push de tag `v*` (ou manualmente com uma tag existente) e MUST recusar tag que não seja `vX.Y.Z` num commit da `main`, versões divergentes em `tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` e `Cargo.lock`, ou chave pública placeholder. Releases SHALL rodar uma de cada vez, sem cancelar.

Código: `.github/workflows/release.yml` (job `verify`, `concurrency`), `docs/release.md`

#### Scenario: Versões divergentes

- **WHEN** a tag é `v0.3.0` e o `package.json` ainda diz `0.2.0`
- **THEN** o job `verify` falha e nada é publicado

### Requirement: Assinatura e publicação isoladas

O build SHALL rodar sem segredos (`tauri build --no-sign`) e só um passo separado SHALL assinar com os segredos do environment `release`. A publicação SHALL subir instalador e assinatura em `updates/` e `latest.json` por último, invalidando-o; versão já publicada de outro build MUST ser recusada.

Código: `.github/workflows/release.yml` (jobs `build` e `publish`), `docs/release.md`

#### Scenario: Reexecutar a publicação do mesmo artefato

- **WHEN** o job `publish` roda de novo com o mesmo artefato
- **THEN** a publicação conclui sem erro

### Requirement: Quem corta a release

Releases SHALL ser cortadas pelo agente `release-manager`: PR de release em draft (versão nos manifestos e seção no `CHANGELOG.md`); depois do merge do Denilson, tag anotada `vX.Y.Z` no commit de merge, e conferência de `latest.json` e da URL do instalador. Tag publicada MUST NOT ser apagada, movida nem reenviada à força.

Código: `docs/release.md`, `CLAUDE.md` (`src-tauri/src/updater.rs`)

#### Scenario: Tag errada

- **WHEN** uma tag publicada saiu com um erro
- **THEN** a correção é uma nova versão; a tag existente fica como está

### Requirement: Rollback sem substituir instaladores

Instaladores publicados MUST NOT ser substituídos. Para conter uma release ruim, SHALL ser reexecutado só o job **publish** da última release boa (artefato guardado por 30 dias), apontando `latest.json` de volta; a correção vem numa versão nova.

Código: `docs/release.md` (Fixing a bad release), `docs/launch-day.md`, `.github/workflows/release.yml`

#### Scenario: Release ruim no dia 1

- **WHEN** a versão publicada quebra o price check
- **THEN** o job **publish** da release anterior é reexecutado e `latest.json` volta a apontar para ela
