## ADDED Requirements

### Requirement: Highlights de cada zona e mapa

Os dados SHALL listar, para cada zona da campanha, mapa e área de conteúdo, todos os highlights relevantes (chefes, missões, recompensas permanentes, provas, waypoint, saída, zonas opcionais, NPCs, loot, mecânicas, perigos, layout, conteúdo), cada um com id único, tipo conhecido, prioridade de 1 a 5 e texto em en e pt-BR.

Código: `crates/guide/data/*.json`, `crates/guide/src/active/data.rs` (`Highlight`)

#### Scenario: Lugar sem highlights

- **WHEN** uma zona, mapa ou área de conteúdo dos dados fica sem highlights, com texto vazio, id repetido ou tipo desconhecido
- **THEN** o teste dos dados falha

### Requirement: Highlights escritos por nós e conferíveis

Os textos dos highlights MUST ser escritos por nós, sem texto nem arte da GGG, com as fontes no README dos dados. Fato ainda não conferido MUST ter `verify: true`. Um idioma sem tradução SHALL cair no texto em en.

Código: `crates/guide/data/README.md`, `src/lib/activeGuide.ts` (`highlightText`)

#### Scenario: Idioma sem tradução

- **WHEN** o overlay está em russo e o highlight só tem en e pt-BR
- **THEN** a pílula mostra o texto em en

### Requirement: Pílula com os highlights do lugar

O aviso de um lugar (zona, cidade, mapa, área de conteúdo) SHALL mostrar o título e os 3 primeiros highlights (não feitos primeiro, depois por prioridade), um por linha (sempre uma linha só, o texto inteiro na dica) com um glifo do tipo, os feitos riscados com ✓, e "+N" para abrir os demais.

Código: `src/lib/GuidePill.svelte`, `src/lib/activeGuide.ts` (`pillRows`), `src/lib/hud.ts` (`HIGHLIGHT_ICON`)

#### Scenario: Clearfell

- **WHEN** o jogador entra em Clearfell
- **THEN** a pílula mostra "Clearfell · WP" e, abaixo, "Mate Beira of the Rotten Pack: +10% de resistência a frio, permanente", o waypoint e a próxima zona, com "+1 mais"

### Requirement: Abrir a lista sem medir de novo

Abrir e fechar a lista MUST NOT medir a pílula de novo: a página mede uma vez as duas alturas com `hud_guide_fit`, e `hud_guide_expand` aplica a altura medida num movimento da janela, dentro do limite de 20 por segundo. A janela SHALL crescer antes de as linhas aparecerem e encolher depois de elas sumirem.

Código: `src/lib/GuidePill.svelte` (`toggle`), `src-tauri/src/hud.rs` (`hud_guide_fit`, `hud_guide_expand`)

#### Scenario: Abrir a lista

- **WHEN** o jogador clica em "+N"
- **THEN** a janela cresce para a altura já medida e todas as linhas aparecem, sem cortar nem piscar

#### Scenario: Fechar com o limite de movimentos esgotado

- **WHEN** o jogador fecha a lista e o limite de 20 movimentos por segundo recusa o encolhimento
- **THEN** o encolhimento é tentado de novo a cada segundo até a janela voltar à altura curta

### Requirement: Highlights feitos pelo log

Um highlight SHALL contar como feito só quando o jogador o marca ou quando uma linha do log ao vivo o conclui (change `guide-window`, requisito "Só clique ou linha ao vivo marcam"). Nada é deduzido da rota, das zonas visitadas, da classe nem do ✓ da zona.

Código: `crates/guide/src/active/mod.rs` (`highlights_of`, `tick_highlight`), `src-tauri/src/active_guide.rs` (`active_guide_tick`)

#### Scenario: Zona opcional visitada

- **WHEN** o jogador entra em Mud Burrow e volta a Clearfell
- **THEN** o highlight "Zona opcional a partir daqui: Mud Burrow" continua sem marca até o jogador marcá-lo

### Requirement: Marcas do jogador

Marcar ou desmarcar um highlight na aba Guia SHALL valer acima do que o log sugere e atualizar a pílula na tela sem medi-la de novo. As marcas duram enquanto o app roda e sobrevivem a um novo login e ao reinício do watcher.

Código: `crates/guide/src/active/mod.rs` (`tick_highlight`), `crates/guide/src/active/screen.rs` (`Pump::refresh_current`), `src-tauri/src/hud.rs` (`update_guide`)

#### Scenario: Desmarcar numa zona passada

- **WHEN** o jogador marcou "Mate Beira of the Rotten Pack" na aba Guia e depois o desmarca
- **THEN** o highlight volta a aparecer como não feito

### Requirement: Cartão do lugar na aba Guia

A aba Guia SHALL mostrar um cartão "Aqui: <lugar>" com todos os highlights da zona, mapa ou área de conteúdo atual, cada um com uma caixa de marcar que marca ou desmarca o highlight.

Código: `src/lib/CampaignStep.svelte`, `crates/guide/src/active/mod.rs` (`PlaceView`)

#### Scenario: Num mapa

- **WHEN** o jogador está em Crypt
- **THEN** a aba Guia mostra "Aqui: Crypt" com o chefe, o layout, a dica, os mods perigosos do waystone e o conteúdo, cada um com caixa de marcar

### Requirement: Pílula sempre da zona atual

Um aviso de lugar MUST NOT ficar na tela quando o jogador está em outra área. A zona em que o jogador está SHALL ter seu aviso mesmo quando a rota já passou dela (um hub ao qual se volta); só ✓ a encerra. O aviso de lugar SHALL ir para o início da fila, à frente dos lembretes.

Código: `crates/guide/src/active/mod.rs` (`relevant`), `crates/guide/src/active/queue.rs` (`push`), `crates/guide/src/active/tests.rs` (`the_pill_always_matches_the_current_zone`)

#### Scenario: Volta ao Cemetery (teste 20)

- **WHEN** o jogador vai de Hunting Grounds de volta a Cemetery of the Eternals
- **THEN** a pílula de Hunting Grounds fecha e a de Cemetery of the Eternals aparece, com os highlights que a rota já passou riscados

### Requirement: Conferência depois de desenhar

Depois que o HUD desenha um aviso (fora da trava), o shell SHALL conferir de novo, sob a trava, que ele ainda vale; se a zona mudou nesse meio tempo, a pílula MUST sumir na hora e a bomba roda de novo.

Código: `crates/guide/src/active/screen.rs` (`Pump::shown`), `src-tauri/src/active_guide.rs` (`pump`)

#### Scenario: Zona muda enquanto o HUD desenha

- **WHEN** a bomba escolheu o aviso de The Grelwood e o log mostra The Red Vale antes de o HUD confirmar
- **THEN** a pílula de The Grelwood é recusada e a de The Red Vale aparece

#### Scenario: Desenho atrasado de outra bomba

- **WHEN** uma bomba escolheu The Grelwood, outra mostrou The Red Vale, e o desenho da primeira chega depois
- **THEN** a pílula de The Grelwood é recusada e a de The Red Vale continua a atual e volta à tela
