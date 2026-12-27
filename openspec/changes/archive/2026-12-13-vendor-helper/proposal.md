## Why

No 1.0, o Denilson pediu (2026-11-30) ajuda para escolher itens de vendedor (NPC) para o build. Hoje o jogador precisa ler cada item da loja. O jogo já tem uma caixa de busca na janela do vendedor que destaca os itens que casam com o texto; o exiled pode gerar esse texto a partir do build, sem ler a tela nem mandar nada ao jogo além do Ctrl+C do price check (ADR 0007). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `domain::vendor`: `VendorPreset` (`upgrades`, `crafting_bases`), `VendorTerm` (id, rótulo, padrão, papel `any`/`all`, prioridade, slots, status `included`/`off`/`over_limit`), `VendorSearch`, `CraftBase`, `BuildVerdict` e `VerdictKind` (espelho em `src/lib/domain.ts`).
- `upgrades::vendor` (puro): `vendor_search` gera a string de busca do PoE 2 a partir do `BuildProfile` (preset "Upgrades for my build": velocidade de movimento, resistências, vida, outros stats dos itens e bases; preset "Good crafting bases": bases não únicas do build, só normal/mágico, item level mínimo do planner), por prioridade dentro do limite de 250 caracteres, com termos desligáveis pelo jogador; `crafting_bases` e `verdict` ("For your build": upgrade para um slot, base de craft, útil ou não útil, com o motivo).
- Shell `src-tauri/src/vendor.rs`: `vendor_search`, `copy_vendor_search` (escreve o texto no clipboard só no clique do jogador; nunca digita no jogo), `get_build_verdict` (só memória: `last_check` e o build); item level via `EnginePlanner::map_target` quando os dados de crafting estão carregados.
- Ferramenta do agente `vendor_search_string` (`local`), com o preset opcional; o prompt diz que o agente não copia nem digita o texto.
- UI: seção "Vendor" no Upgrades view (`VendorSearch.svelte`: presets, string, contagem de caracteres, Copy e checkboxes por termo) e linha "For your build" no price view (`BuildVerdictLine.svelte`).
- Pesquisa da sintaxe em `docs/research/vendor-search.md`.

## Capabilities

### New Capabilities

- `vendor-helper`: string de busca do vendedor a partir do build e veredito "For your build" no price check.

### Modified Capabilities

- `agent-tools`: nova ferramenta `vendor_search_string`.

## Impact

- `crates/domain/src/vendor.rs`, `crates/domain/src/tools.rs`, `crates/upgrades/src/vendor.rs`, `crates/upgrades/tests/vendor.rs` (+ fixtures), `crates/agent/src/prompt.rs`, `src-tauri/src/vendor.rs`, `src-tauri/src/agent.rs`, `src-tauri/src/crafting.rs` (`loaded_planner`), `src-tauri/src/lib.rs`, `src/lib/VendorSearch.svelte`, `src/lib/BuildVerdictLine.svelte`, `src/lib/UpgradesPanel.svelte`, `src/App.svelte`, `src/lib/domain.ts`; docs `CLAUDE.md`, `README.md`, `docs/install.md`, `docs/architecture.md`, `docs/research/vendor-search.md`.
- Política (inegociáveis): nenhuma entrada nova ao jogo, nenhuma leitura de tela, memória ou clipboard; a única escrita no clipboard é do texto do próprio exiled, por clique. O veredito não faz busca de trade nem novo Ctrl+C.
- Sem dependência nova.
- A sintaxe da busca vem de ferramentas da comunidade (poe2.re), não de documentação da GGG: conferir no jogo no dia do lançamento.
