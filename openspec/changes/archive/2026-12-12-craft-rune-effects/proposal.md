## Why

As luvas Blood Talons do Denilson têm uma runa que dá "+1 Suffix Modifier allowed" e outra que dá "Can roll Marksman modifiers". O planner ignorava as duas: contava só três sufixos e não achava Projectile Damage nem +# to Level of all Projectile Skills no conjunto de mods das luvas, então o alvo de 8 linhas ficava "impossível". Pedida explicitamente por ele para o 1.0, esta change conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Efeitos de runa no alvo** (`ItemEffect`, `SlotTarget.effects`, `CraftTarget.effects`): lidos das linhas de runa, encantamento e implícito do item (texto avançado, simples e itens do PoB, que chegam como texto simples com "(rune)"): "+N / -N Prefix|Suffix Modifier allowed" muda o limite de afixos do raro; "Can roll <X> modifiers" faz a família X rolar na base.
- **Família vem dos dados.** Os soul cores `RuneWarping<X>Influence` do export do jogo dão as famílias, e os mods `<X>Influence…` (peso numa tag que nenhuma base tem, como `marksman`) passam a ser exportados pelo xtask. O motor acha a tag pela família (`Engine::influence_tag`) e a soma às tags da base (`Engine::with_base_effects`), junto com os limites; o planner usa esse motor para mapear, validar e planejar. Os efeitos ficam no motor, não no item: nenhuma moeda os remove. Nenhuma lista à mão.
- **Lacuna documentada:** o export não diz em que classe de item cada runa serve nem o texto exato de cada família além do nome (ex.: o soul core `Time` roda sob a tag `chronomancy`). A família do texto é casada com o nome do soul core sem diferenciar maiúsculas (ou por prefixo); sem par nos dados, o efeito é dito numa nota e o alvo cai na mensagem de impossibilidade de antes.
- **Item personalizado:** o construtor ganha "Runas e encaixes" (+1 prefixo, +1 sufixo, "Pode rolar…" com as famílias dos dados); o conjunto de mods e a validação usam os efeitos.
- **Tela:** os efeitos aparecem como chips na base (`Chip`, com glifo e texto), nos 7 idiomas.
- Alvos salvos sem `effects` continuam válidos (campo com padrão vazio). Sem dependência nova.

## Capabilities

### Modified Capabilities

- `crafting-planner`: requisitos adicionados abaixo.

## Impact

- `crates/domain/src/{build,craft,lib}.rs`, `crates/crafting/src/{engine,domain,custom,texts}.rs`, `xtask/src/main.rs`, `src-tauri/src/crafting.rs`, `src/lib/{CraftEffects.svelte,craftEffects.ts,CraftCustom.svelte,CraftPanel.svelte,craftCustomStore.svelte.ts,domain.ts}`, 7 catálogos de i18n, testes.
- Os dados publicados passam a ter ~130 mods a mais (as famílias de runa); eles só rolam numa base com a tag, então o resto dos planos não muda.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova.
