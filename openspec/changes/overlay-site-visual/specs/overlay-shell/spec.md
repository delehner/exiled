## ADDED Requirements

### Requirement: Visual do site no overlay

O overlay e o mini HUD SHALL seguir o visual do site (exiled-site, `site/src/style.css`): Cinzel dourado nos títulos, cantos quase retos, chips como a `.tag`, seções com filete e losango, botões como a `.btn`, cartões com moldura dupla. Só por tokens de `src/theme.css` e CSS de `src/lib/ui/`, sem mudar comportamento, `aria-*`, test ids nem os tamanhos do HUD que o `hud.rs` usa.

Código: `src/theme.css`, `src/lib/ui/`, `src/Hud.svelte`, `src/lib/GuidePill.svelte`

#### Scenario: Chip neutro

- **WHEN** um chip neutro aparece (por exemplo, o tipo do item)
- **THEN** ele é retangular, em Cinzel caixa alta, com borda tracejada em tom de pedra, como a `.tag` do site

#### Scenario: Chip com glifo

- **WHEN** a Privacidade mostra "envia dados" (▲) e "somente local" (●)
- **THEN** o glifo é pequeno e leve, na cor do tom, sem selo redondo preenchido

#### Scenario: Tamanho do selo do HUD

- **WHEN** o selo do item aparece no HUD com o novo visual
- **THEN** a altura, o padding e o line-height são os mesmos de antes, e o ajuste da janela (`hud_fit`) continua igual

### Requirement: Desfazer ações destrutivas

Remover a build, apagar registro da Riqueza, limpar a memória do inventário e esquecer o personagem SHALL ficar pendentes por cerca de 6 s, com um aviso e "Desfazer". Pendente, a ação MUST NOT ser executada: o item some da vista e "Desfazer" o devolve. Ao expirar, roda o mesmo comando de antes.

Código: `src/lib/undoQueue.ts`, `src/lib/undo.svelte.ts`, `src/lib/ui/UndoToast.svelte`, `src-tauri/src/lib.rs`

#### Scenario: Pausa no aviso

- **WHEN** o jogador passa o mouse ou o foco do teclado no aviso
- **THEN** a contagem pausa até o mouse ou o foco sair

#### Scenario: Desfazer a remoção da build

- **WHEN** o jogador remove a build e clica em "Desfazer" antes de o aviso expirar
- **THEN** a build volta a aparecer e o `clear_build` nunca foi chamado

#### Scenario: Aviso expira

- **WHEN** o jogador apaga um registro da Riqueza e deixa o aviso expirar
- **THEN** o `delete_wealth_snapshot` é chamado uma vez e o registro não volta

#### Scenario: Outra ação destrutiva

- **WHEN** há um registro pendente e o jogador apaga outro
- **THEN** o primeiro é apagado na hora e o aviso passa a ser do segundo

#### Scenario: Chave da API sem desfazer

- **WHEN** o jogador remove a chave da API
- **THEN** ela é removida na hora, sem aviso de desfazer, por ser um dado sensível

#### Scenario: Sair pelo tray com uma ação pendente

- **WHEN** o jogador escolhe Sair no tray com uma ação pendente
- **THEN** o app pede ao overlay que conclua a ação e espera até 500 ms pela resposta antes de fechar

#### Scenario: Fechamento sem aviso

- **WHEN** o app trava ou é encerrado à força com uma ação pendente
- **THEN** a ação não é executada e o dado continua lá
