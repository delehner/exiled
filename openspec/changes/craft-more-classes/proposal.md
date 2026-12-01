## Why

O Denilson mandou o Craft de um frasco mágico (Bubbling Ultimate Life Flask of the Bottomless, ilvl 80) com "#% of Recovery applied Instantly ≥ 30" e "#% increased Charges gained ≥ 47" e o plano respondeu "No plan: no crafting data for this base or item class". Duas causas: (1) o gerador de dados (`cargo xtask crafting-data`) só lia bases e mods dos domínios `item` e `misc`, então frascos e amuletos (domínio `flask` do jogo) não existiam nos dados; (2) o planner procurava a base pelo nome exato, e a linha de nome de um item mágico traz os afixos em volta da base ("Bubbling Ultimate Life Flask of the Bottomless"), então nenhum item mágico achava a base. Correção de bug do requisito de suporte de bases; a mensagem específica para classes sem craft é comportamento novo, pedido por ele.

## What Changes

- **Frascos de vida e de mana e amuletos entram nos dados** (classes `LifeFlask`, `ManaFlask`, `UtilityFlask`), com bases, mods, tiers e pesos lidos do jogo (sem lista à mão). São só mágicos: `class_limits` das regras dão 1 prefixo + 1 sufixo no mágico e nenhum espaço no raro.
- **O planner nunca propõe um método que a classe não pode usar** (`Engine::usable_on`): um método que leva a uma raridade sem espaço (Regal, Alchemy, essências, Chaos, Exalted, fratura, profanação) fica de fora dos planos e das políticas de frascos e amuletos; Transmutation, Augmentation (e Greater/Perfect), Annulment e Divine continuam. O limite de afixos do alvo é o da maior raridade que a classe segura (`RarityLimits::top`).
- **Item mágico acha a base** pelo nome dentro da linha de nome (a mais longa, em limite de palavra).
- **Classes sem craft com moeda** (hoje, Relics) dão "Relics can't be crafted with currency" (`CraftError::NotCraftable`, traduzido nos 7 idiomas) em vez de "no crafting data".
- Fora desta change, por falta de fonte para o limite de afixos: waystones e tablets.
- Os dados reais precisam ser regerados (**App: Data**); nenhum campo novo nos arquivos de dados. Sem dependência nova.

## Capabilities

### Modified Capabilities

- `crafting-planner`: requisitos adicionados abaixo.

## Impact

- `xtask/src/main.rs`, `xtask/rules/forbidden-rites/rules.json`, `crates/crafting/src/{data,engine,lumped,domain,custom,from_parsed}.rs`, `crates/crafting/src/strategies/optimize.rs`, `crates/domain/src/craft.rs`, `src-tauri/src/crafting.rs`, `src/lib/domain.ts`, 7 catálogos de i18n, testes (`crates/crafting/tests/more_classes.rs`).
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova.
