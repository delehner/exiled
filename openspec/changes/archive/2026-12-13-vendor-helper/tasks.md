## 1. Domínio e geração

- [x] 1.1 `domain::vendor`: `VendorPreset`, `VendorTerm`, `VendorSearch`, `CraftBase`, `BuildVerdict`, `VerdictKind`; espelho em `src/lib/domain.ts`
- [x] 1.2 `upgrades::vendor::vendor_search`: termos por preset, prioridade, limite de 250 caracteres, termos desligados, escape de regex, aspas e `!`
- [x] 1.3 `item_level_at_least` (padrão `m level: (...)`), `crafting_bases` com o item level do planner
- [x] 1.4 `upgrades::vendor::verdict`: upgrade, base de craft, útil, não útil, com motivo
- [x] 1.5 Testes com fixtures: prioridade, limite, termos desligados, escape, presets, build grande, sem build, veredito por tipo

## 2. Shell, agente e UI

- [x] 2.1 `src-tauri/src/vendor.rs`: `vendor_search`, `copy_vendor_search` (clipboard só no clique), `get_build_verdict` (só memória)
- [x] 2.2 Ferramenta `vendor_search_string` em `domain::tools`, ligada no `ToolBackend`; regra no prompt
- [x] 2.3 `VendorSearch.svelte` no Upgrades view e `BuildVerdictLine.svelte` no price view
- [x] 2.4 Docs: `CLAUDE.md`, `README.md`, `docs/install.md`, `docs/architecture.md`, `docs/research/vendor-search.md`

## 3. Verificação

- [x] 3.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build`, `openspec validate --all --strict`
- [ ] 3.2 Conferir no jogo (1.0) os dois presets numa janela de vendedor
