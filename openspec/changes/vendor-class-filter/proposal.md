## Why

O Denilson testou a busca no vendedor (F6) no jogo e, num build de besta (Mercenary), ela destacava até varinhas e lanças: o preset "Upgrades for my build" era só um grupo de alternativas (mods e bases) e qualquer item de qualquer classe com um desses mods acendia. Pedida por ele, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- O preset `upgrades` ganha um filtro de classe que todo item MUST casar (grupo separado, E com as alternativas): `"class: (crossbows|rings|boots)"`, com as classes de item (`Item Class:`) dos slots do build. O prefixo `class: ` ancora no começo do nome, então `bows` nunca casa `Crossbows`, nem a besta casa varinha ou lança.
- O filtro entra antes das alternativas, então o limite de 250 caracteres tira alternativas, nunca a classe. O jogador pode desligá-lo como qualquer termo (id `class`).
- Só com o filtro de classe sobrando, a string é vazia (nota nova `vendor_all_terms_off`).
- O atalho F6 e a ferramenta do agente usam a mesma string.

## Capabilities

### Modified Capabilities

- `vendor-helper`: "Preset de upgrades".

## Impact

- `crates/upgrades/src/vendor.rs`, `crates/upgrades/tests/vendor.rs`, `crates/upgrades/tests/fixtures/rare_crossbow.txt`, `src/lib/i18n/` (7 idiomas), `docs/research/vendor-search.md`.
- Sem mudança nas inegociáveis (nenhuma entrada nova ao jogo), sem dependência nova.
- Conferir no jogo: que a linha `Item Class:` entra mesmo no texto buscado (a sintaxe vem de ferramentas da comunidade, não da GGG) e os nomes das classes em inglês.
