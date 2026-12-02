## Why

No teste 20 (screenshot 51), o Denilson entrou em Cemetery of the Eternals e a pílula ainda dizia "Hunting Grounds · WP / Defeat The Crowbell → Ogham Farmlands". Nas palavras dele: "só essa dica? existem outras coisas mais relevantes nesse mapa e em todos os demais mapas... por que não faz o highlight de TUDO?". São dois problemas: a pílula mostrava a zona errada (bug) e mostrava uma dica só, quando cada zona e mapa tem várias coisas que valem a pena (chefes, recompensas permanentes, provas, waypoint, saída, loot, perigos, conteúdo). Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). Complementa a change `active-guide` (ainda aberta).

**Causa da zona errada:** (1) o aviso de uma zona que a rota já considera "passada" (Cemetery, um hub ao qual se volta depois de Hunting Grounds) era descartado como irrelevante (`relevant` exigia a zona não feita), então nada da zona nova substituía a pílula; (2) a bomba do shell escolhia o aviso sob a trava e o HUD o desenhava fora dela, sem conferir de novo: uma entrada de zona nesse intervalo deixava o aviso da zona anterior na tela até o tick de 10 s. Ambos corrigidos: a zona em que o jogador está é sempre relevante (só ✓ a encerra), o aviso de lugar vai para o início da fila, e `Pump::shown` confere de novo, sob a trava, depois que o HUD desenha; um aviso que ficou velho no meio do caminho some na hora.

## What Changes

- **Dados:** cada zona da campanha (atos 1–4 e interlúdios, 90 zonas com as cidades), cada mapa (71) e área de conteúdo (43) ganha uma lista `highlights`: `id` único, `kind` (boss, quest, item, reward, trial, waypoint, exit, side, npc, loot, mechanic, danger, layout, content), `priority` 1–5, `text` por idioma (en e pt-BR sempre; es/ru/zh-CN/ja/ko só nas linhas de modelo, o resto cai em en), `to` (a zona para onde leva uma saída ou zona opcional) e `verify: true` para o que ainda precisa ser conferido no lançamento. Escrito por nós; fontes em `crates/guide/data/README.md`.
- **Pílula:** um aviso de lugar mostra o título e os 3 primeiros highlights (não feitos primeiro, depois por prioridade), cada um numa linha com um glifo do tipo; os feitos aparecem riscados com ✓; "+N" abre todos. ✓ e ✕ como hoje. A página mede uma vez as duas alturas (curta e com todos); abrir pede a Rust a altura medida (`hud_guide_expand`, um movimento de janela dentro do limite de 20/s, sem nova medida), então não há laço nem flicker. Avisos que não são de lugar (nível, lembretes) seguem com duas linhas.
- **Feito pelo log:** saída e zona opcional ficam feitas quando o jogador entra nelas; a prova, quando a classe vira ascendência; todos os highlights de uma zona que a rota já passou ou que o jogador marcou com ✓. O jogador marca ou desmarca qualquer um na aba Guia (`active_guide_tick`, só em memória, como as zonas marcadas).
- **Aba Guia:** um cartão "Aqui: <zona ou mapa>" lista todos os highlights do lugar atual com caixas de marcar.
- **Harness:** teste dos dados (todo lugar tem highlights, sem texto vazio, ids únicos, tipos conhecidos, saídas e zonas opcionais apontam para zonas da rota) e testes da pílula seguindo a zona (volta ao hub, troca de zona enquanto o HUD desenha, caminhada longa por atos, mapas, cidades e esconderijo com o HUD às vezes ocupado).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `active-guide`: highlights por zona e mapa, pílula com lista e "+N", cartão do lugar na aba Guia, e a pílula sempre da zona atual.

## Impact

- `crates/guide/data/{campaign,maps}.json` (versão 2, `highlights`), `crates/guide/data/README.md`; `crates/guide/src/active/{data,mod,screen,queue,tests}.rs` (`Highlight`, `HighlightKind`, `HighlightView`, `PlaceView`, `Pump`); `src-tauri/src/active_guide.rs` (usa `Pump`, `active_guide_tick`), `src-tauri/src/hud.rs` (`hud_guide_expand`, alturas medidas), ACL (`permissions/overlay.toml`, `capabilities/hud.json`); `src/lib/{GuidePill,CampaignStep}.svelte`, `src/lib/activeGuide.ts`, catálogos dos 7 idiomas; preview `design/preview/mock/activeGuide.ts`.
- Inegociáveis: nada novo é lido do jogo nem enviado a ele; só o `Client.txt` que o app já lê; nada gravado em disco; nenhum texto ou arte da GGG (só nomes de área, chefe, NPC e item).
- Sem dependência nova.
