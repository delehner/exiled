## Why

No escopo do 1.0 decidido pelo Denilson (2026-11-30, issue #64), o overlay passa a guiar o leveling a partir do build importado do PoB: ordem das passivas, gemas e equipamento por nível e ato (Fase 2 do `docs/plan.md`, "roteiro por nível"; `docs/architecture.md`, "Build guide"; ADR 0009). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- Pesquisa: `docs/research/passive-tree-data.md`. Fonte da árvore: o export oficial da GGG (`grindinggear/poe2-skilltree-export`, commit fixado), sem licença explícita, publicado pela GGG para ferramentas de terceiros; nenhum dado do PoB. Sem export oficial de gemas nem de zonas: gemas pelos skill sets do PoB, ato pelos títulos dos estágios.
- Direção do Denilson (2026-11-30) para dados do jogo: nada de dataset grande derivado da GGG no repositório (que vai ser público). Fica no git um gerador (`cargo run -p guide --bin gen-passive-tree`) e `data/passive-tree/manifest.json` com os hashes; o workflow de release regenera o arquivo, confere os hashes e publica em `https://exiled.denilsonlehner.com/updates/data/passive-tree/<arquivo>`; o app baixa no primeiro uso do guia, confere o SHA-256 contra o manifest compilado e guarda no cache. Os testes usam fixtures sintéticas pequenas.
- Novo `crates/guide` (puro, sem Tauri, sem rede): `build::Build` (+ `TreeData` opcional) → `Vec<domain::GuideStep>`, `position(steps, level, area) -> GuidePosition` e `agent::next_steps` para a ferramenta `guide_next_steps`.
- `src-tauri/src/guide.rs`: posição pelo nível digitado, pelo `CharacterProgress` local (com o log ligado) ou pelo nível do build; evento `guide-position`; comandos `get_guide` e `set_guide_level`; download verificado da árvore.
- `src/lib/GuidePanel.svelte`: próximos passos, marcar feito, links de equipamento para upgrades e crafting; botão **Guide** no cabeçalho (o #63 move para `nav.route`).
- `release.yml`: job `tree-data` e upload do arquivo da árvore no `publish`.

## Capabilities

### New Capabilities

- `build-guide`: passos de passivas, gemas e equipamento a partir do build, posição do jogador, dados da árvore verificados e painel do guia.

### Modified Capabilities

(nenhuma)

## Impact

- Issue #64; branch `agent/64-build-guide`.
- `crates/guide/**`, `docs/research/passive-tree-data.md`, `data/passive-tree/**` (só manifest e README), `data/NOTICE`, `src-tauri/src/guide.rs`, `src/lib/GuidePanel.svelte`, `.github/workflows/release.yml`, `docs/install.md`, `docs/release.md`.
- Pontos de contato: `Cargo.toml` (`members`), `src-tauri/Cargo.toml` (`guide`, `domain`, `reqwest` já na árvore), `src-tauri/src/lib.rs`, `src-tauri/src/builds.rs` (`active` visível no crate), `src/App.svelte`, `CLAUDE.md`, `README.md`, `NOTICE`, `docs/architecture.md`.
- Lê, sem mudar comportamento, `crates/build` e `crates/log_watcher`.
- Rede nova: um GET ao nosso CDN no primeiro uso do guia (não é servidor da GGG; nada do jogador é enviado).
