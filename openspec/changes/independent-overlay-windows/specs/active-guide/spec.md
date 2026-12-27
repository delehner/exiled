## MODIFIED Requirements

### Requirement: Pílula no mini HUD

O aviso SHALL aparecer como uma pílula centrada a 20% da altura do jogo (abaixo do nome da zona), numa janela própria do mini HUD (`hud-guide`), não focável, só com o jogo rodando. Todo tipo SHALL ter o mesmo layout, altura, fontes, cores e largura máxima: o olho, um título claro e um detalhe esmaecido, e ✓ "Feito" e ✕ "Dispensar" à direita. Clicar no texto abre a aba Guia e a pílula some até o overlay fechar. A janela SHALL cobrir só a pílula.

Código: `src-tauri/src/hud.rs` (`guide`, `Surface::Guide`, `hud_open_guide`, `hud_guide_fit`), `src/lib/GuidePill.svelte`

#### Scenario: Nome da zona na tela

- **WHEN** o jogador entra em Clearfell e o jogo mostra o nome da zona no topo
- **THEN** a pílula aparece abaixo do nome, sem cobri-lo

#### Scenario: Mesmo padrão

- **WHEN** aparecem um aviso de zona, um de nível e um de mapa
- **THEN** os três têm a mesma altura e o mesmo layout, por exemplo "The Grelwood · WP" sobre "Derrote The Brambleghast → The Red Vale" e "Nível 12" sobre "1 ponto de passiva para alocar · gemas: Lightning Arrow"

#### Scenario: Ver no guia

- **WHEN** o jogador clica no texto da pílula (dica "Abrir na aba Guia")
- **THEN** o overlay abre na aba Guia, a pílula some (volta quando o overlay fecha) e o jogo continua em primeiro plano

### Requirement: Substituição e avisos abertos

Um aviso de lugar novo SHALL substituir o aviso na tela; o substituído MUST continuar na lista "Avisos abertos" da aba Guia (com ✓ e ✕) enquanto for relevante. Lembretes SHALL esperar atrás do aviso na tela. O selo do F2, um toast, os ícones do inventário e a calibração têm janelas próprias e MUST NOT cobrir, esconder nem substituir o aviso; o overlay aberto o esconde até fechar.

Código: `crates/guide/src/active/screen.rs` (`step`), `src-tauri/src/hud.rs` (`Surface`), `src/lib/CampaignStep.svelte`

#### Scenario: Zona nova com aviso na tela

- **WHEN** o lembrete de pontos está na tela e o jogador entra em The Red Vale
- **THEN** o aviso de The Red Vale toma o lugar e o lembrete segue na lista da aba Guia

#### Scenario: Selo do F2 junto

- **WHEN** o jogador aperta F2 com um aviso na tela
- **THEN** o selo aparece perto do cursor e o aviso continua na tela

### Requirement: Fila de avisos

Só um aviso SHALL ficar visível; até 3 esperam, e um aviso sobre o lugar novo substitui os de lugares antigos. O aviso SHALL aparecer na hora mesmo com o selo do F2, um toast, os ícones do inventário ou a calibração na tela (cada um na sua janela). Ele SHALL esperar enquanto o jogo não está na tela, o overlay está aberto (ficaria por cima dele) ou a pergunta "Qual personagem?" espera resposta (as marcas seriam do personagem errado): fica no início da fila e é tentado de novo; um aviso de lugar é descartado depois de 30 s, um lembrete espera enquanto for relevante.

Código: `crates/guide/src/active/queue.rs`, `src-tauri/src/active_guide.rs` (`pump`)

#### Scenario: Selo do F2 aberto

- **WHEN** um aviso chega enquanto o selo do F2 está visível
- **THEN** o aviso aparece na hora e o selo segue até o tempo dele

#### Scenario: Ícones do inventário abertos

- **WHEN** um aviso de mapa chega, ou o jogador pede o guia da zona, enquanto os ícones de preço do inventário estão na tela
- **THEN** a janela do guia aparece e os ícones continuam

#### Scenario: O jogo fecha

- **WHEN** o Path of Exile 2 fecha com um aviso na tela e outros na fila
- **THEN** a pílula some, a fila é esvaziada, e no próximo início o aviso volta se ainda for relevante
