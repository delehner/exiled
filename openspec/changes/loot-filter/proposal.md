## Why

O Denilson pediu (2026-11-30) integrar o exiled com o FilterBlade, ajudar a montar um loot filter, aplicá-lo no jogo e otimizar o filtro que o jogador já usa, e escolheu entregar completo no 1.0, salvando o resultado como o `.build`: botão "Save filter" e diálogo nativo. O pedido explícito dele conta como aprovação desta change e da mudança no inegociável "sem alterar arquivos do cliente" (ADR 0008 do handbook). Pesquisa e desenho em `~/.cache/exiled-research/loot-filter.md`.

## What Changes

- **Inegociáveis ajustados** (`CLAUDE.md`, `openspec/config.yaml`): (1) segunda exceção de escrita, só no clique e só pelo diálogo nativo de salvar: um arquivo `.filter` NOVO na pasta de filtros do jogador; (2) leitura da pasta de filtros só depois de o jogador confirmá-la, somente leitura e sem sair da máquina; (3) o exiled nunca seleciona, recarrega ou ativa um filtro no jogo e nunca envia entrada a ele; (4) filtros de terceiros (NeverSink, MIT) vão só para o cache do app; sites como o FilterBlade só abrem no navegador, sem scraping, sem endpoint privado e sem enviar nada.
- Crate novo `crates/filter` (puro): parser sem perdas da sintaxe de filtro do PoE 2 (`Document`, `to_text` devolve o texto original byte a byte), blocos gerados do build e dos preços (bases e classes do build, faixas de preço da poe2scout, "esconder inútil" conservador e desligado por padrão), `compose` que põe os blocos no topo de uma cópia do filtro do jogador (ou um `Import`, atrás de uma flag desligada até ser verificada no jogo) e confere o resultado relendo-o.
- Shell `src-tauri/src/filter.rs`: pasta do filtro (Known Folder de Documents, confirmada uma vez e guardada em `settings.json`), listagem e leitura somente leitura (só `*.filter` do primeiro nível, no máximo 5 MiB), download do filtro do NeverSink sob demanda (versão e sha256 fixados no código, cache no diretório de cache do app), `filter_preview` e `filter_save` com o diálogo nativo (`rfd`, Windows). O gravador protegido do `.build` virou um módulo comum (`src-tauri/src/fs_save.rs`) usado pelos dois.
- UI: tela "Filter" (fonte do filtro, opções, rigor do NeverSink, prévia dos blocos, Save filter, abrir o FilterBlade e as instruções para selecionar e recarregar o filtro no jogo), textos nos 7 idiomas.
- A API de Item Filters da GGG (OAuth) fica fora do 1.0; anotada para o 1.1.
- Dependência nova: nenhuma crate de terceiros (`rfd`, `reqwest` e `sha2` já estão na árvore).

## Capabilities

### New Capabilities

- `loot-filter`: ler o filtro do jogador, gerar blocos, salvar um filtro novo, baixar o filtro do NeverSink e abrir o FilterBlade.

### Modified Capabilities

(nenhuma; as specs `overlay-shell` e `build-guide` não mudam de comportamento, só o gravador é compartilhado)

## Impact

- `crates/filter/`, `crates/pricing/src/units.rs` (lista de preços), `src-tauri/src/filter.rs`, `src-tauri/src/fs_save.rs`, `src-tauri/src/guide.rs`, `src-tauri/src/settings.rs`, `src-tauri/src/lib.rs`, `src/lib/FilterPanel.svelte`, `src/lib/domain.ts`, `src/lib/nav.svelte.ts`, `src/App.svelte`, `src/lib/i18n/locales/*`, `CLAUDE.md`, `openspec/config.yaml`, `README.md`, `docs/install.md`, `docs/architecture.md`, `docs/dependencies.md`, `docs/launch-day.md`, `NOTICE`.
- Inegociáveis: nenhuma entrada ao jogo; a única escrita em pasta do jogo além do `.build` é o `.filter` novo que o jogador confirma no diálogo.
- Risco: a GGG não documenta ferramentas que escrevem `.filter` (diferente do `.build`); mitigação e pendências em `docs/launch-day.md`.
