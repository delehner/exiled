## Why

O Denilson pediu (2026-12-01), para o escopo completo do 1.0: "o guia pode ser mais interativo também, ele pode ir lendo o log e triggando na tela sempre que alguma ação é necessária ou enviando lembretes de coisas que devem ser feitas". Depois, no mesmo dia, ampliou: "seria legal pensar nesses mesmos alertas para o mapping, pois no endgame existem diversos mapas com dinâmicas específicas para eles". Pedida explicitamente por ele e aprovada para o 1.0, esta change conta como aprovada (ADR 0008 do handbook).

Hoje o guia só mostra a build (passivas, gemas, equipamento) quando o jogador abre o overlay. O log do jogo (`Client.txt`), que o app já lê com a opção ligada, diz em que zona o jogador entrou e quando subiu de nível: dá para avisar na hora, no mini HUD, sem abrir nada.

## What Changes

- **Guia ativo** (`guide::active`, puro e testado com linhas sintéticas do log): a cada evento do log decide se há um aviso curto:
  - **Entrada em zona da campanha:** o passo da zona (primeiro objetivo: chefe, NPC, item de missão ou recompensa; se tem waypoint; a próxima zona). Na cidade, a próxima zona da rota.
  - **Subida de nível:** "Nível N: 1 ponto de passiva para alocar" e as gemas que a build importada adiciona nesse nível.
  - **Lembretes:** prova de ascensão disponível (depois da zona que a libera, enquanto a classe do log ainda é a base); recompensa à espera ao voltar à cidade; zona opcional pulada ao seguir em frente; "pegou o waypoint?" ao sair de uma zona a que se volta depois (o log não registra waypoints, então é uma pergunta); parado na cidade (2 min), o que falta (recompensa, prova, pontos de passiva ganhos e não gastos pelo log).
  - **Mapas do endgame:** ao entrar num mapa conhecido, 1–2 linhas: layout, chefe (e o chefe da campanha com os mesmos golpes) e uma dica; ao entrar numa área de conteúdo (Breach, Delirium, Expedition, Ritual, Abyss, provas, cidadelas, chefes-mor, torre), uma linha com o objetivo ou o risco da mecânica.
  - Área desconhecida: nada. Linhas da leitura inicial (backfill) só atualizam o estado. Um intervalo configurável (padrão 90 s) impede que o mesmo aviso volte; os lembretes de cidade parada respeitam pelo menos 2 min.
- **Dados escritos por nós:** `crates/guide/data/campaign.json` (rota dos atos 1–4 e interlúdios, objetivos e recompensas conferidos na wiki da comunidade e na lista de áreas do RePoE) e `crates/guide/data/maps.json` (71 mapas e 43 áreas de conteúdo). Só os nomes de área vêm do jogo (para casar com o log); o resto é texto nosso, curto. Dicas em en e pt-BR à mão, es/ru/zh-CN/ja/ko assistidas por máquina. Mapas que não deu para conferir ficam de fora. Nenhuma arte nem texto do jogo.
- **Mini HUD:** o aviso é uma pílula com o olho do exiled (o mesmo formato do selo do F2), uma linha (duas para mapas), no topo central da janela do jogo, sem roubar o foco; "Ver no guia" abre o overlay na aba Guia. Some sozinha (6 s; mapas 9 s). Fila: um visível, até 3 esperando; um aviso sobre o lugar novo substitui os de lugares antigos; nunca cobre o selo do F2, os ícones do inventário nem a calibração (espera e é descartado depois de 30 s). Só com o jogo rodando (`lifecycle`).
- **Configurações:** "Guia ativo" (ligado por padrão) com Zona, Nível, Lembretes e Mapas (ligados) e "Não repetir por" (30–900 s), nos 7 idiomas; precisa de "Ler o log do jogo" ligado (desligado por padrão).
- **Aba Guia:** a etapa da campanha no topo: o ato, a zona atual destacada e os objetivos de cada zona marcados pelo log (uma zona conta como feita quando o jogador passou dela).

## Capabilities

### New Capabilities

- `active-guide`: os avisos do guia ativo no mini HUD, os dados da campanha e dos mapas, a configuração e a etapa da campanha na aba Guia.

## Impact

- `crates/guide/src/active/` (novo: `mod.rs`, `data.rs`, `queue.rs`, `tests.rs`), `crates/guide/data/campaign.json` e `maps.json` (novos), `crates/guide/Cargo.toml` (`log_watcher` só como dev-dependency, para os testes com linhas do log).
- `src-tauri/src/active_guide.rs` (novo), `hud.rs` (`View::Guide`, `guide`, `hud_open_guide`, `hud_guide_fit`), `game_log.rs`, `lifecycle.rs`, `settings.rs` (`active_guide`), `guide.rs` (`cached_steps`), `inventory.rs` (`game::client_rect` visível no crate), `lib.rs`, `permissions/overlay.toml`, `capabilities/hud.json`.
- `src/lib/activeGuide.ts`, `GuidePill.svelte`, `CampaignStep.svelte` (novos), `src/Hud.svelte`, `src/lib/hud.ts`, `GuidePanel.svelte`, `SettingsPanel.svelte`, `App.svelte`, `types.ts`, 7 catálogos; `design/preview` (`?view=hud&hud=guide-*`, `?view=guide`).
- Política: nada novo é lido além do `Client.txt` já lido com a opção ligada; nenhuma linha do log é gravada, registrada no log do app ou enviada; o nome do personagem é descartado na conversão do evento; chat não gera evento (o parser já recusa); nenhuma entrada é enviada ao jogo; o HUD nunca toma o foco. Sem dependência externa nova.
- Teste no jogo pendente: wording real das linhas de zona no 1.0, nomes das áreas do 1.0 (atos e mapas novos não estão nos dados), posição da pílula sobre a interface do jogo.
