## ADDED Requirements

### Requirement: Reabrir o guia da zona atual

Depois de ✕ ou ✓, o jogador SHALL trazer de volta o guia do lugar atual sem sair e voltar: pelo atalho, pela bandeja (**Guia da zona**) ou pela aba Guia (**Mostrar no jogo**). Fechar MUST só esconder: o estado fica na memória. Uma zona nova SHALL continuar mostrando o guia sozinha. Nada vai ao jogo.

Código: `ActiveGuide::reopen`, `Pump::reopen`, `src-tauri/src/active_guide.rs` (`on_hotkey`, `reopen`)

#### Scenario: Fechou e quer de volta

- **WHEN** em Clearfell o jogador fecha o guia com ✕ e aperta F7
- **THEN** o guia de Clearfell volta com os highlights como estavam

#### Scenario: F7 com o guia na tela

- **WHEN** o guia está na tela e o jogador aperta F7
- **THEN** o guia some como no ✕, e outro F7 o traz de volta

#### Scenario: Zona nova

- **WHEN** depois de reabrir, o jogador entra em Mud Burrow
- **THEN** o guia de Mud Burrow aparece sozinho, como antes

#### Scenario: Esconderijo

- **WHEN** o jogador aperta F7 no esconderijo
- **THEN** o mini HUD diz "Sem guia de zona aqui"

### Requirement: Mover a janela do guia

**Mover** SHALL destravar a janela do guia para arrastá-la (e mudar a altura do painel vertical), sempre dentro da área do jogo. O lugar MUST ser salvo relativo à área do jogo, um por layout (`guide_window`). A janela MUST NOT tomar o foco do jogo; travada, não arrasta, e trava de novo ao sumir.

Código: `crates/domain/src/guide_window.rs`, `src-tauri/src/hud.rs` (`hud_guide_drag`)

#### Scenario: Lugar em outra resolução

- **WHEN** o jogador deixou a pílula no canto superior direito com o jogo em 1920×1080 e depois joga em 2560×1440 ou em janela deslocada
- **THEN** a pílula aparece no mesmo ponto relativo do jogo, inteira dentro dele

#### Scenario: Arrasto para fora

- **WHEN** o jogador arrasta a janela além da borda do jogo
- **THEN** ela para na borda

#### Scenario: Sem foco

- **WHEN** o jogador destrava, arrasta e solta a janela
- **THEN** o jogo continua com o foco e a janela não manda nada ao jogo

### Requirement: Layout vertical

Um botão da janela e Configurações SHALL alternar entre a pílula horizontal e um painel estreito e alto com todos os highlights do lugar, no mesmo visual do overlay. A escolha MUST ficar salva. A altura do painel SHALL ser a do conteúdo ou a escolhida pelo jogador, entre 120 px lógicos e a altura do jogo; o resto rola dentro do painel.

Código: `src/lib/GuidePill.svelte`, `src-tauri/src/hud.rs` (`hud_guide_layout`, `GuidePlace::fit`)

#### Scenario: Trocar para vertical

- **WHEN** o jogador clica no botão de layout com a pílula de Clearfell na tela
- **THEN** o painel vertical aparece no lugar salvo dele com todos os highlights de Clearfell, e o próximo guia também vem vertical

### Requirement: To-dos atualizados ao vivo

Cada leitura do log que muda um highlight do lugar atual MUST atualizar a pílula ou o painel na tela na hora (o mesmo, sem medir de novo) e a aba Guia, sem esperar uma troca de zona.

Código: `src-tauri/src/active_guide.rs` (`on_events`, `Pump::refresh_current`, `hud::update_guide`)

#### Scenario: Chefe na mesma zona

- **WHEN** o guia de The Riverbank está na tela e o log escreve a fala de morte de The Bloated Miller que os dados listam
- **THEN** o highlight do chefe aparece marcado na pílula sem o jogador sair da zona

### Requirement: To-dos concluídos pelo log

Um to-do SHALL ser concluído pelo log só quando feito (`done_when`): fala de morte do chefe, recompensa, nível ou, para o último chefe do ato, a entrada ao vivo no ato seguinte. Abertura e chat MUST NOT contar; a linha MUST NOT ser guardada. Padrão não conferido MUST ter `verify: true` (`docs/launch-day.md`).

Código: `crates/guide/src/active/data.rs` (`DoneWhen`), `crates/guide/src/active/mod.rs` (`ActiveGuide::complete`), `crates/guide/data/campaign.json`

#### Scenario: Fala de abertura do chefe

- **WHEN** o jogador entra na arena e The Bloated Miller diz a fala de abertura
- **THEN** o highlight do chefe continua desmarcado até a fala de morte

#### Scenario: Último chefe do ato

- **WHEN** o jogador, com personagem confirmado, entra ao vivo em Vastiri Outskirts
- **THEN** "Chefe: Count Geonor" de Ogham Manor fica marcado

#### Scenario: Chefe calado no log

- **WHEN** o jogador mata The Rotten Druid, que não escreve nada no `Client.txt` do 1.0
- **THEN** o to-do fica para o clique do jogador

#### Scenario: Chat com o nome do chefe

- **WHEN** um jogador escreve no chat local "The Bloated Miller is easy"
- **THEN** nada é marcado

#### Scenario: Linha em outra zona

- **WHEN** o log tem uma fala de The Bloated Miller enquanto o jogador está em Clearfell
- **THEN** nada de The Riverbank é marcado

### Requirement: Marcar e desmarcar com um clique

Cada highlight SHALL ser marcado ou desmarcado com um clique na linha da pílula, do painel ou da aba Guia; a escolha do jogador MUST vencer o log.

Código: `src/lib/GuidePill.svelte` (`tick`), `src/lib/CampaignStep.svelte`, `src-tauri/src/active_guide.rs` (`active_guide_tick`)

#### Scenario: Desmarcar o que o log marcou

- **WHEN** o log marcou o chefe e o jogador clica na linha
- **THEN** o chefe fica desmarcado e continua assim

### Requirement: Marcas por personagem

As marcas do jogador e as conclusões do log MUST ficar salvas por personagem (`guide-marks.json` na pasta de configuração, só ids de highlight), atrás da interface `MarkStore` com um id de personagem, e voltar quando o mesmo personagem joga de novo ou o app reinicia; outro personagem começa das marcas dele.

Código: `crates/guide/src/active/mod.rs` (`HighlightMarks`, `MarkStore`), `src-tauri/src/active_guide.rs` (`MarksFile`, `character_id`, `sync_character`)

#### Scenario: App reiniciado

- **WHEN** o jogador marcou highlights de The Riverbank, fecha e abre o exiled e volta a The Riverbank com o mesmo personagem
- **THEN** os mesmos highlights aparecem marcados

### Requirement: Só clique ou linha ao vivo marcam

Um to-do MUST ser marcado só por um clique ou por uma linha do log que chega ao vivo, depois de o jogador entrar no lugar nesta sessão, com um personagem ativo confirmado. O histórico lido no início MUST NOT marcar nada; sem personagem confirmado nada é marcado nem salvo; nada é deduzido da rota, das zonas visitadas nem do ✓ da zona.

Código: `crates/guide/src/active/mod.rs` (`highlight_done`, `complete`, `set_owner_known`), `src-tauri/src/active_guide.rs` (`sync_character`)

#### Scenario: Histórico cheio de chefes mortos

- **WHEN** o exiled abre com um `Client.txt` de runs antigas cheio de falas de morte de chefes e o jogador entra numa zona
- **THEN** nenhum to-do da zona aparece marcado

#### Scenario: Zona que a rota já passou

- **WHEN** a rota passou de The Riverbank sem o jogador marcar nada e ele volta lá
- **THEN** todos os to-dos de The Riverbank aparecem sem marca

#### Scenario: Linha antes de entrar ao vivo

- **WHEN** o lugar atual veio do histórico e a fala de morte chega antes de o jogador entrar de novo na zona
- **THEN** nada é marcado

#### Scenario: Sem personagem confirmado

- **WHEN** nenhum personagem está ativo (estado neutro) e a fala de morte chega ou o jogador clica numa linha
- **THEN** nada é marcado nem salvo

#### Scenario: ✓ da zona de outro personagem

- **WHEN** o personagem A marcou Clearfell com ✓ e o personagem B entra em Clearfell
- **THEN** B vê o guia de Clearfell com tudo sem marca, e o ✓ de A volta quando A joga

### Requirement: Aba Guia e janela do jogo com as mesmas marcas

Na aba Guia o jogador SHALL marcar e desmarcar qualquer to-do e o ✓ de qualquer zona do ato. A aba e a janela do jogo MUST usar as mesmas marcas do personagem confirmado, cada mudança vista na outra na hora. Sem personagem, a aba mostra o seletor e não grava.

Código: `click`, `apply_click`, `src/lib/CampaignStep.svelte`

#### Scenario: Marcar na aba, ver no jogo

- **WHEN** o guia de Clearfell está na tela do jogo e o jogador marca um to-do de Clearfell na aba Guia
- **THEN** a pílula no jogo mostra o to-do marcado na hora, e ele continua marcado ao reabrir o exiled

#### Scenario: Marcar no jogo, ver na aba

- **WHEN** o jogador marca uma linha da pílula no jogo
- **THEN** a aba Guia mostra o mesmo to-do marcado

#### Scenario: Outra zona

- **WHEN** o jogador está em Clearfell e marca o ✓ de The Grelwood e um to-do de The Riverbank na aba
- **THEN** os dois ficam marcados para o personagem

#### Scenario: Sem personagem na aba

- **WHEN** nenhum personagem está confirmado e o jogador abre a aba Guia
- **THEN** a aba mostra o estado, o botão do seletor de personagem e as caixas desabilitadas
