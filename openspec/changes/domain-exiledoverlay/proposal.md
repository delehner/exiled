## Why

O Denilson decidiu (2026-12-01) tirar o exiled do domínio com o nome dele e passar para `exiledoverlay.com` (ainda a comprar), antes do 1.0. Hoje o site, o canal de atualização e os dados vivem em `exiled.denilsonlehner.com`, e a API de telemetria em `exiled-api.denilsonlehner.com`. Pedido explícito dele, conta como aprovada (ADR 0008 do handbook).

## What Changes

- O app 1.0 passa a falar com `exiledoverlay.com` (site, `updates/`, `telemetry/<liga>/weights.json`) e `api.exiledoverlay.com` (API de telemetria); o User-Agent vira `exiled/<versão> (+https://exiledoverlay.com)`.
- Compatibilidade: os apps já instalados (builds de teste) continuam consultando `https://exiled.denilsonlehner.com/updates/latest.json` e só aceitam instalador nesse host. O host antigo continua servindo o mesmo conteúdo (mesmo bucket, segunda distribuição CloudFront; mudança no `exiled-site`) e o `latest.json` aponta o instalador para o host novo a partir da release 1.0 (builds de teste são descartáveis). O host antigo serve por pelo menos 6 meses depois do 1.0 (até 2027-06-11), sem redirecionar a API antiga. O app novo aceita instalador nos dois hosts e lista os dois endpoints (`tauri-plugin-updater` tenta o seguinte se o primeiro falha). Nada é redirecionado: o JSON e os instaladores respondem `200` nos dois hosts.
- `release.yml` e `data.yml` invalidam as duas distribuições; `release.yml` confere os dois endpoints em `tauri.conf.json`.
- ADR 0011 registra a decisão; o ADR 0003 não muda (o endpoint antigo continua valendo para os apps antigos).

## Capabilities

### Modified Capabilities

- `updater-release`: endpoints e hosts aceitos para o instalador.
- `price-check`: host do User-Agent.

## Impact

- Ordem: Denilson compra o domínio; infraestrutura (`core-infra-aws`, `exiled-site`) no ar com o domínio novo respondendo; só então este PR entra (senão o app e o `release.yml` falham ao resolver a distribuição nova).
- Não mexe em segredos nem em dependências.
