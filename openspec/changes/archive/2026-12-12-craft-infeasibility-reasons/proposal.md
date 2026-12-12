## Why

O Denilson mandou o Craft de um par de luvas raras (Blood Talons, Stalking Bracers, ilvl 81) com 8 linhas no alvo e o plano respondeu só "No plan: the target can't be reached with the supported methods", sem dizer qual linha atrapalha. Duas causas: (1) as duas linhas de um mod híbrido ("#% increased Evasion Rating" e "+# to maximum Life" do "Stag's") viravam dois mods do alvo, cada um casando com um mod simples, então o alvo contava um afixo a mais e perdia o híbrido real; (2) duas linhas (Projectile Damage e +# to Level of all Projectile Skills, liberadas por uma runa "Can roll Marksman modifiers") não existem na lista de mods das luvas, e o planner só dizia "inalcançável". Correção de bug do requisito "Tier em vez de valor exato" e dos alvos tirados de um item; o motivo específico é comportamento novo, pedido por ele.

## What Changes

- **Mod híbrido é um mod só.** Quando o texto do item diz onde cada modificador termina (texto avançado, Ctrl+Alt+C), as linhas de um mesmo modificador chegam ao alvo com o mesmo número (`StatTarget.hybrid`); o planner as mapeia para um único requisito (o mod híbrido dos dados, um afixo, um tier) e a tela mostra uma linha só, com as duas linhas de texto, uma caixa e um seletor de tier. Em texto simples (sem cabeçalhos, como um item do PoB), o planner agrupa duas linhas adjacentes quando um híbrido dos dados na base tem exatamente essas duas linhas e os dois valores cabem no mesmo tier dele.
- **Motivo específico quando o alvo é impossível** (`CraftError::Infeasible` com `CraftIssue`): afixos demais por lado ou no total (um híbrido conta uma vez), dois mods do mesmo grupo, mod que a base não rola, mod que só rola num item level maior, tier que a base nunca dá, e mod profanado sem nenhum método de profanação aplicável à base. Cada motivo aponta as linhas envolvidas e as que, se saírem, o resolvem.
- **Tela:** as linhas envolvidas ficam marcadas, os motivos aparecem em lista traduzida (7 idiomas) e a ação "Planejar sem as linhas impossíveis" desmarca as linhas apontadas e planeja de novo.
- Sem dependência nova; o formato do alvo ganha um campo opcional (`hybrid`), então alvos antigos continuam válidos.

## Capabilities

### Modified Capabilities

- `crafting-planner`: requisitos adicionados abaixo.

## Impact

- `crates/domain/src/{build,craft,lib}.rs`, `crates/crafting/src/domain.rs`, `src-tauri/src/crafting.rs`, `src/lib/{CraftPanel.svelte,craftIssues.ts,domain.ts}`, 7 catálogos de i18n, testes.
- Inegociáveis: nada é lido do jogo nem enviado a ele; nenhuma requisição nova.
