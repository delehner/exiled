## 1. App

- [x] 1.1 Hosts, User-Agent, URLs de dados e API em `crates/`, `src-tauri/`, `xtask/`
- [x] 1.2 `updater.rs`: aceita instalador nos dois hosts; `tauri.conf.json`: dois endpoints
- [x] 1.3 `release.yml` e `data.yml`: invalidam as duas distribuições; `latest.json` mantém o instalador no host antigo
- [x] 1.4 `CLAUDE.md`, README, `docs/`, ADR 0011

## 2. Antes do merge

- [ ] 2.1 Denilson compra `exiledoverlay.com`
- [ ] 2.2 `core-infra-aws` e `exiled-site` aplicados (host novo respondendo, `latest.json` igual nos dois hosts)
- [ ] 2.3 Secret/variáveis: nenhum novo; a role de release ganha a distribuição nova (`exiled-site`)
