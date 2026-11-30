## 1. Alvo a partir de um item

- [x] 1.1 `StatTarget.values`/`origin`, `SlotTarget.item_level`/`corrupted`, `CraftTarget.notes`, `CraftRequest.tier_tolerance`/`fractured_base_price` (+ `domain.ts`)
- [x] 1.2 `from_slot`/`from_item`: item level do item; runas, encantamentos e implícitos fora com nota (crafted fica, com a origem); nota de corrupção
- [x] 1.3 `EnginePlanner::map_target`: valor → tier (com tolerância), alvo planejado com tiers, linha dessacrada casa com mods dessacrados

## 2. Origens dos mods e busca

- [x] 2.1 `with_regular` na dessacração, mod dessacrado marcado, condição `has_desecrated`
- [x] 2.2 `omens.json` no loader, bundle e xtask; Fracturing Orb, Hinekora's Lock, ossos e omens em `xtask/rules/forbidden-rites/`
- [x] 2.3 Templates da base fraturada e de "construir e dessacrar"; omen indisponível cai para a currency simples
- [x] 2.4 Política primeiro com metade do orçamento; orçamento padrão 20 s

## 3. UI e comparação com a compra

- [x] 3.1 Tiers editáveis após o plano, "Accept one tier lower", marcas de origem, notas, preço da base fraturada
- [x] 3.2 Acima de 10.000 div: "> 10,000 div" e "Not realistic to craft"

## 4. Testes

- [x] 4.1 Fixture do item (texto simples e PoB) e testes no `item_parser`, `build` e `domain`
- [x] 4.2 `crates/crafting/tests/realism.rs`: equivalente sintético sempre; dados reais quando presentes (pulado sem eles)

## 5. Continuação

- [x] 5.1 Busca do preço da base fraturada no trade, por clique (`craft_fractured_base_price`)
- [x] 5.2 Política do MDP também a partir da base fraturada
- [x] 5.3 `cargo xtask ... --essences fetch|<dir>`: essências das tabelas do jogo (`pathofexile-dat`), mods garantidos no `mods.json`
- [x] 5.4 Rodar a exportação real (0.5.5.10) e publicar as essências: `--essences fetch` nos jobs de build de dados do `release.yml` e do `data.yml` (autorizado pelo Denilson)
- [x] 5.5 Linha marcada crafted planejada pela essência que a dá (Onslaught → Perfect Essence of Haste), nos templates de base fraturada e de dessacração e na política
- [x] 5.6 Árvore do `pathofexile-dat` fixada (`xtask/dat/package-lock.json`, `npm ci --ignore-scripts`, `npx --no-install`) e SHA-256 das tabelas no `league.json`
