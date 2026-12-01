## MODIFIED Requirements

### Requirement: Só do nosso site e assinado

Os endpoints SHALL ser `https://exiledoverlay.com/updates/latest.json` e o antigo `https://exiled.denilsonlehner.com/updates/latest.json`, com `requireSignedVersion` e a chave pública minisign em `tauri.conf.json`. O app MUST recusar instalador que não seja HTTPS em um desses hosts, sem porta; build com a chave placeholder MUST NOT contatar o endpoint.

Código: `src-tauri/src/updater.rs` (`is_trusted_download`), `src-tauri/tauri.conf.json`

#### Scenario: URL de outro host

- **WHEN** `latest.json` aponta o instalador para outro domínio
- **THEN** a verificação devolve erro `the update is not hosted on exiledoverlay.com or exiled.denilsonlehner.com; ignoring it`

#### Scenario: Instalador no host antigo

- **WHEN** `latest.json` aponta o instalador para `https://exiled.denilsonlehner.com/updates/...`
- **THEN** o app novo aceita o download, e um app antigo (que só confia nesse host) também

#### Scenario: Primeiro endpoint indisponível

- **WHEN** `https://exiledoverlay.com/updates/latest.json` falha
- **THEN** o updater tenta `https://exiled.denilsonlehner.com/updates/latest.json`

## ADDED Requirements

### Requirement: Release serve os dois hosts

Enquanto houver build instalado que só confia no host antigo, o `latest.json` SHALL apontar o instalador para `exiled.denilsonlehner.com`. O `release.yml` MUST conferir os dois endpoints em `tauri.conf.json` e SHALL invalidar `/updates/latest.json` (e o `data.yml` os índices de dados) nas duas distribuições, a do host novo e a do antigo.

Código: `.github/workflows/release.yml`, `.github/workflows/data.yml`

#### Scenario: Release publicada

- **WHEN** o `release.yml` publica uma versão
- **THEN** `latest.json` responde `200` com a mesma versão nos dois hosts e o instalador que ele cita responde `200`
