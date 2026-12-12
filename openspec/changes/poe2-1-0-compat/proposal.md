## Why

O Path of Exile 2 1.0 sai hoje (2026-12-11). As notas do patch ([oficial](https://pathofexile2.com/community/post/683), lidas pelas citações literais do [poe-vault](https://www.poe-vault.com/poe2/news/path-of-exile-2-1-0-patch-notes-the-biggest-changes)) mudam coisas que o exiled lê:

- **Classes novas:** Duelist (ascensões Knight e Master at Arms) e Shadow (Assassin e Infiltrator); Huntress ganha Spirit Walker e Monk ganha Martial Artist. Uma classe desconhecida fazia `same_base_class` devolver verdadeiro, então a checagem de identidade aceitava um membro do grupo com o nome de um personagem salvo.
- **Duas ligas atuais:** a liga do Early Access segue jogável ao lado da nova ("Conquerors of Wraeclast"). Com duas ligas softcore atuais, `default_league` devolvia `None` e toda checagem com o campo League em branco falhava com `NoLeague`. O site de trade hoje responde só Standard e Hardcore (`/api/trade2/data/leagues`).
- **Escudos:** "Shields have been split into three different item classes: Tower Shields, Crest Shields, and Targes."
- **Interlúdios removidos:** os Atos 5 e 6 os substituem. Nossos dados tinham os interlúdios como ato 6 (`free_acts: [4, 6]`), o rótulo "Interlúdio" para ato ≥ 6 e uma recompensa em Kingsmarch "depois dos três interlúdios".
- **Mapas que podem falhar:** Jade Isles, Derelict Mansion, Patriarch Halls e Matriarch Halls (e os novos Sacred Reservoir e Sealed Vault) não podem ser repetidos depois da morte.

Pedida explicitamente pelo Denilson, esta change conta como aprovada (ADR 0008 do handbook). Mudanças pequenas e seguras para o dia do lançamento; o que depende do jogo ao vivo vai para o checklist do `docs/launch-day.md`.

## What Changes

- **Classes do 1.0** (`log_watcher::base_class`): Duelist, Shadow e as ascensões novas; "Master at Arms" e "Master-at-Arms" iguais (hífen, caixa e espaços ignorados), e o parser do log aceita hífen dentro da palavra da classe. Uma classe desconhecida MUST NOT provar que um nome salvo é o jogador: vai para a pergunta ("É você?"). Telemetria (`CharacterClass`) ganha as classes novas; qualquer outra continua `other`. Os seletores (`CLASS_SUGGESTIONS`) listam as novas.
- **Liga em branco com duas ligas** (`pricing::leagues::default_league`): a primeira softcore atual na ordem do site de trade (a mais nova), porque no dia do lançamento o poe2scout pode ainda marcar a liga do Early Access; sem resposta do trade, a que o poe2scout marca; senão Standard; senão uma liga HC, que Settings avisa ("só há ligas hardcore"). Nunca `None` com alguma liga listada. Sem dados do poe2scout para a liga escolhida, o app diz que ainda não há preços para ela, nunca serve outra liga. A liga escolhida em Settings sempre vence. Substitui, da change `selected-league-everywhere` (ainda aberta, atualizada junto), a regra "com mais de uma, MUST NOT escolher".
- **Escudos** (`Tower Shields`, `Crest Shields`, `Targes` como aliases de `Shields`): categoria de trade `armour.shield`, só no off-hand (captura e comparação), slots da build e o filtro de loot escreve só classes da tabela `ItemClasses` do cliente 1.0 (`POE2_ITEM_CLASSES`), porque o jogo pode recusar o filtro inteiro por uma classe desconhecida: o 1.0 não tem `Shields`, então o filtro escreve `Tower Shields`, `Crest Shields` e `Targes`. "Shields" continua valendo na leitura.
- **Atos 5 e 6** (`crates/guide/data/campaign.json`): as zonas dos interlúdios ficam com `legacy: true` e nunca são carregadas; `free_acts` vira `[4]`; sai a linha `kingsmarch:reward`. O rótulo do ato é sempre "Ato N" (sem "Interlúdio"). Uma zona dos Atos 5/6 que os dados não têm não mostra aviso, e a aba Guia mostra "<área>: esta zona ainda não está no guia". O filtro de regeneração de `crates/telemetry/src/acts.rs` passa a `G[1-6]`, mantendo `P[1-9]`.
- **Mapas que podem falhar** (`crates/guide/data/maps.json`): destaque "Uma tentativa só: morrer encerra o mapa" (en, pt-BR e as demais línguas do modelo) com `verify: true` em Jade Isles, Derelict Mansion, Patriarch Halls e Matriarch Halls; entradas mínimas de Sacred Reservoir e Sealed Vault.
- **Checklist do lançamento** (`docs/launch-day.md`): o texto exato das classes de escudo, a linha de nível dos monstros do waystone, o nome da moeda de reforja, os ids de liga do trade (e se a liga do Early Access aparece), as linhas de nível, zona, entrada e morte do log, os nomes das zonas dos Atos 5/6, a grafia de "Master at Arms", os slots de charm 4 a 6 e o export da árvore passiva (rodar **App: Data** quando o `poe2-skilltree-export` tiver o 1.0).

## Capabilities

### Modified Capabilities

- `game-log`: classes do 1.0 e classe desconhecida vai para a pergunta.
- `price-check`: liga em branco com duas ligas atuais.
- `item-parsing`: as três classes de escudo do 1.0.
- `active-guide`: Atos 5 e 6 no lugar dos interlúdios (com as zonas nos dados); mapas que podem falhar.

## Impact

- `crates/log_watcher/src/identity.rs` (`base_class`, `surely_same_base_class`), `parse.rs`; `crates/domain/src/telemetry/events.rs` (`CharacterClass`, `ItemCategory`), `slot.rs` (`SHIELD_CLASSES`, `is_shield_class`), `capture.rs`; `crates/pricing/src/leagues.rs` (`Listed::scout_current`, `default_league`), `lib.rs`, `trade/query.rs`, `build_cost.rs`; `crates/filter/src/generate.rs`; `crates/guide/data/campaign.json`, `maps.json`, `crates/guide/src/active/data.rs`; `crates/telemetry/src/acts.rs`; `src/lib/classes.ts`, `activeGuide.ts`, `CampaignStep.svelte`, catálogos de i18n; `docs/launch-day.md`, `docs/install.md`.
- Testes: fixtures de identidade (Duelist, classe desconhecida, Master-at-Arms), ligas (duas atuais, só Standard e Hardcore, liga escolhida), escudos (fixtures sintéticas de item, a confirmar no lançamento), guia (interlúdios fora, zona desconhecida dos Atos 5/6, mapas que podem falhar), filtro de regeneração dos atos.
- Política: nada novo sai da máquina; nenhuma requisição nova; sem dependência nova.
