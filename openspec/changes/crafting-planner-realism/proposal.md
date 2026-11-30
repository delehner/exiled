## Why

O teste real do Denilson (2026-11-30) com a besta "Onslaught Core" (Gemini Crossbow, item level 86, um mod fraturado, um dessacrado, um "crafted" de essência, runas, corrompida) deu um plano absurdo: "Transmute, augment, regal, exalt — 30.562.728 div", item level 81, todo mod pedido com o valor exato ("135% ou mais"), o mod fraturado e o dessacrado tratados como rolagens comuns, e só o template simples apareceu. Crafting é a prioridade do 1.0. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook).

Causas: (1) `CraftTarget::from_slot` descartava o item level do item do PoB e o planner escolhia o menor nível que rola os tiers (81); (2) sem tier no texto (PoB, Ctrl+C simples), o valor rolado virava mínimo exato; (3) `SlotTarget::from_item` ignorava as marcas fractured/desecrated/crafted; (4) os dados reais (Forbidden Rites) só tinham as orbs básicas: sem omens (o loader nem lia omens), ossos, Fracturing Orb nem Hinekora's Lock, então só os templates de orbs básicas existiam; (5) com mínimos exatos o MDP estourava os estados e os templates simulados não achavam acerto, sobrando o template simples; (6) os templates simulados gastavam o orçamento de 8 s antes da política.

## What Changes

- `domain`: `StatTarget` ganha `values` (todos os números da linha) e `origin` (`StatOrigin`: rolled, fractured, desecrated, crafted); `SlotTarget` ganha `item_level` e `corrupted`; `CraftTarget` ganha `notes` e passa a usar o item level do item; mod crafted, runas, encantamentos e implícitos ficam fora do alvo com nota; item corrompido gera nota de que o resultado não será corrompido. `CraftRequest` ganha `tier_tolerance` e `fractured_base_price`. Espelho em `src/lib/domain.ts`.
- `crates/crafting/src/domain.rs`: valor rolado → tier em que cai (todos os valores da linha; com tolerância opcional), nunca valor exato; o alvo planejado volta com os tiers para a UI; linha dessacrada também casa com os mods dessacrados.
- Motor: `Effect::AddRandom::with_regular` (a dessacração revela mods regulares e abissais), mod adicionado por dessacração marcado como dessacrado (limite de 1, Omen of Light), condição `has_desecrated`; o loader lê `omens.json` (opcional, também no bundle e no xtask).
- Dados (`xtask/rules/forbidden-rites/`): Fracturing Orb, Hinekora's Lock, ossos (Gnawed/Preserved/Ancient Jawbone, Rib, Collarbone) e `omens.json` com os omens de crafting, cada um citando o texto do jogo.
- Estratégias: plano a partir de uma base com o mod fraturado (preço informado pelo jogador ou contado como base comum, listado em `unpriced`), "construir e dessacrar" para o mod dessacrado (necromancy, Omen of Light), omens indisponíveis caem para a currency simples; a política (MDP) roda primeiro com metade do orçamento; orçamento padrão 20 s.
- UI: tiers mapeados viram seletores editáveis, "Accept one tier lower", marca fractured/desecrated, notas do alvo, preço da base fraturada, valores acima de 10.000 div mostrados como "> 10,000 div" com "Not realistic to craft: buy instead, or loosen the targets"; "Buying is cheaper" continua com o preço de compra (busca só por clique).

## Capabilities

### New Capabilities

- `crafting-planner`: alvo a partir de um item (item level, tiers, origens dos mods), estratégias para mods fraturados e dessacrados, busca que inclui omens, ossos e a política, e comparação com a compra.

### Modified Capabilities

(nenhuma; `crafting-ui` ainda está na change `crafting-ui-integration`, não arquivada)

## Impact

- `crates/domain/src/{build,craft,lib}.rs`, `src/lib/domain.ts`, `src/lib/CraftPanel.svelte`.
- `crates/crafting/src/{domain,data,engine,loader,remote,strategy,evaluate,guide,model,lumped,target,from_parsed}.rs`, `crates/crafting/src/strategies/{mod,optimize}.rs`, `xtask/src/main.rs`, `xtask/rules/forbidden-rites/*`, `data/README.md`.
- `src-tauri/src/crafting.rs` (orçamento padrão, notas), `src-tauri/src/vendor.rs` (item level mais baixo para a busca de bases, como antes).
- Fixtures: `crates/item_parser/tests/fixtures/rare_crossbow_fractured_corrupted_simple.txt`, `crates/build/tests/fixtures/pob_item_crossbow_fractured_desecrated.txt`, `crates/crafting/tests/fixtures/synthetic_ring_fractured_desecrated.txt`; teste `crates/crafting/tests/realism.rs` (sintético sempre; real só com os dados locais, nunca versionados).
- Fora do escopo (próximo passo): busca de preço de base fraturada no trade por clique (hoje o jogador informa o preço), essências da liga real (dependem da extração de `EssenceMods`), política do MDP partindo da base fraturada.
