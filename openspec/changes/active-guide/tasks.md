## 1. Núcleo

- [x] 1.1 `guide::active::data`: `campaign.json` (atos 1–4 e interlúdios, rota, objetivos, recompensas, provas) e `maps.json` (mapas, áreas de conteúdo), carregados com fallback vazio, com testes de validade (links da rota, dicas em en e pt-BR, ≤ 90 caracteres)
- [x] 1.2 `guide::active::ActiveGuide`: zona, cidade, nível, lembretes (prova, recompensa, zona pulada, waypoint, parado na cidade), mapas e conteúdo; backfill sem avisos; intervalo; login zera o personagem
- [x] 1.3 `guide::active::Queue`: um visível, até 3 esperando, lugar novo substitui o antigo, descarte depois de 30 s
- [x] 1.3a Revisão: intervalo marcado só quando o aviso aparece (`ActiveGuide::shown`); `Queue::peek` mantém o aviso recusado no início da fila
- [x] 1.4 Testes do mapeamento evento → aviso com linhas sintéticas do `Client.txt` (sem nomes reais nem chat real)

## 2. App

- [x] 2.1 `active_guide.rs`: eventos do `game_log`, tick de 10 s, fila e bomba para o HUD, reinício com o watcher, limpeza ao fechar o jogo, `get_active_guide` e evento `active-guide`
- [x] 2.2 `hud.rs`: `View::Guide` no topo central do jogo, clicável só com "Ver no guia", `hud_open_guide`, `hud_guide_fit`; ACL da janela `hud`
- [x] 2.2a Revisão: `hud::guide` recusa (checagem e troca da vista sob a mesma trava) com selo, ícones ou calibração; a thread do tick dorme num condvar fora do jogo (`set_in_game`, acordada pelo `lifecycle`)
- [x] 2.3 `settings.rs`: `active_guide` (ligado por padrão, categorias, intervalo 30–900 s), com testes

## 3. Interface

- [x] 3.1 `GuidePill.svelte` (pílula com o olho, 1–2 linhas, "Ver no guia", fade) e textos em `activeGuide.ts`
- [x] 3.2 `CampaignStep.svelte` na aba Guia (zona atual destacada, objetivos marcados pelo log)
- [x] 3.3 Configurações "Guia ativo" e categorias; textos nos 7 idiomas
- [x] 3.4 Estados no preview (`?view=hud&hud=guide-*`) e capturas

## 4. Verificação

- [x] 4.1 fmt, clippy do workspace e do app para Windows, `cargo test --workspace --exclude exiled`, `npm run check && npm run build && npm test`, `openspec validate --all --strict`
- [x] 4.1a Correção (teste no jogo, piscar e travadas): pílula medida na largura inteira e janela dimensionada uma vez por aviso, mostrada só depois; movimentos idênticos ignorados; limite de 20 movimentos/s com aviso no log; pílula a 20% da altura, abaixo do nome da zona
- [x] 4.1b Aviso persistente (pedido do Denilson): sem sumir por tempo; ✓ Feito e ✕ Dispensar na pílula e na lista "Avisos abertos" da aba Guia; fecha sozinho quando o log mostra a etapa feita; zona nova substitui; volta depois do selo do F2 e no próximo início do jogo
- [x] 4.1c Mesmo padrão para todos os avisos (o da pílula de mapa): olho, duas linhas e ✓ ✕; o texto abre a aba Guia
- [ ] 4.2 Conferir no Windows com o jogo 1.0: linhas de zona e nível, nomes das áreas do 1.0, posição da pílula, "Ver no guia", nenhum foco roubado
