## 1. Dados

- [x] 1.1 `Highlight`/`HighlightKind` em `data.rs`; `highlights` em zonas, mapas e áreas de conteúdo (versão 2 dos dois JSON)
- [x] 1.2 Highlights das 90 zonas, 71 mapas e 43 áreas de conteúdo, en e pt-BR; `verify: true` no que falta conferir; fontes em `data/README.md`
- [x] 1.3 Teste de validação dos dados (todo lugar com highlights, textos não vazios e ≤ 90, ids únicos, tipos conhecidos, `to` válido)

## 2. Núcleo

- [x] 2.1 `ActiveGuide::highlights_of` (feitos pelo log e marcados, ordem), `refresh`, `tick_highlight`, `ticked`/`set_ticked`, `PlaceView` em `view()`
- [x] 2.2 Zona atual sempre relevante (só ✓ encerra); aviso de lugar no início da fila
- [x] 2.3 `Pump` (decisão sob a trava, `shown` confere de novo depois do HUD desenhar)
- [x] 2.4 Testes: volta ao hub, troca de zona durante o desenho, caminhada longa com o HUD às vezes ocupado, feitos e marcas

## 3. App e interface

- [x] 3.1 `active_guide.rs` com `Pump`, `active_guide_tick`; `hud.rs` com `hud_guide_expand` e as alturas medidas; ACL
- [x] 3.2 `GuidePill.svelte`: título, 3 linhas com glifo, feitos riscados, "+N" sem flicker
- [x] 3.3 `CampaignStep.svelte`: cartão "Aqui" com todos os highlights e caixas de marcar; textos nos 7 idiomas
- [x] 3.4 Preview com os dados reais e screenshots (zona, mapa, aberto, aba Guia)

## 4. Fechamento

- [ ] 4.1 Conferir no lançamento os highlights com `verify: true` e tirar a marca
