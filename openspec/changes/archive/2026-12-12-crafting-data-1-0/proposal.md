## Why

Os dados de crafting nunca foram publicados (`https://exiledoverlay.com/updates/crafting-data/index.json` dá 404), e o Craft só tem a liga sintética offline. No release v1.0.0 o job "Build crafting league data" falhou: a única liga de `xtask/rules/`, Forbidden Rites, fixa as tabelas de essências na 0.5.5.10, e o CDN de patch da GGG já não serve os bundles dessa versão (`Folders/data/C0/balance.datc64.bundle.bin` dá 404; o índice ainda responde). Além disso, o app escolhe o bundle pelo nome da liga do poe2scout, e a liga do PoE 2 1.0 é Conquerors of Wraeclast: um bundle de Forbidden Rites nunca seria usado. Pedida explicitamente pelo Denilson, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- `xtask/rules/forbidden-rites/` vira `xtask/rules/conquerors-of-wraeclast/` (liga `Conquerors of Wraeclast`): RePoE no commit `9f756c1867074254dee86eeb2b1c000653d588ba` (export 1.0.0.2.4), `dat_patch` 1.0.0.2.4 (a mesma versão, para os mods das essências baterem com o `mods.json`) e os SHA-256 novos das três tabelas de essências. A liga encerrada sai: o `crafting-publish` gera todas as pastas, e a dela não exporta mais.
- As regras escritas à mão seguem as mesmas: todas as moedas e omens existem no 1.0 com o mesmo texto, exceto a Fracturing Orb ("at least 4 Fracturable modifiers", modelada como pelo menos 4 mods). As moedas novas do 1.0 (Forgemark e Bloodmark) ficam fora por enquanto, anotado no `currencies.json`.
- `pathofexile-dat` continua no 16.0.1 (já lê o 1.0: o `build-export` usa a 1.0.0.2.3; o 16.1.x só acrescenta turco e um ajuste de sprites).
- Testes de dados reais, `data/README.md` e `CLAUDE.md` apontam para a pasta nova; o README diz como achar o patch servido e fixar as tabelas.

## Capabilities

### Modified Capabilities

- `crafting-planner`: a liga dos dados reais passa a ser Conquerors of Wraeclast (1.0.0.2.4) nos requisitos que citam a pasta de regras ou a liga.

## Impact

- `xtask/rules/conquerors-of-wraeclast/`, `crates/crafting/tests/` (pasta dos dados reais), `crates/crafting/src/remote.rs` e `xtask/src/main.rs` (comentários), `data/README.md`, `CLAUDE.md`.
- Sem código novo no app nem dependência nova. Nada da GGG entra no git.
- O `dat_patch` fixado vai parar de exportar quando a GGG tirar a 1.0.0.2.4 do CDN, como aconteceu com a 0.5.5.10: aí basta um PR com o pin novo (passos no `data/README.md`).
