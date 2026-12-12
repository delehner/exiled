## MODIFIED Requirements

### Requirement: Cópia só no clique, nada digitado no jogo

A string SHALL ir para o clipboard só quando o jogador clica em "Copy" (`copy_vendor_search`), uma escrita do texto do próprio exiled por clique. O exiled MUST NOT digitar, colar ou enviar a string ao jogo, ler a tela ou o clipboard para isso; o jogador cola na caixa de busca do vendedor. A única exceção é o atalho opcional da busca no vendedor (`vendor_hotkey`, desligado por padrão, ADR 0010): num aperto manual dele, com a opção ligada e o Path of Exile 2 em primeiro plano, o exiled SHALL salvar o texto do clipboard, escrever a busca da seção Vendor (último preset e termos escolhidos, ou "Upgrades for my build" com todos os termos), enviar Ctrl+F, Ctrl+A e Ctrl+V uma vez cada e devolver o clipboard anterior. Sem build ou sem termos ligados, MUST NOT enviar nada e SHALL mostrar um toast no mini HUD, sem abrir o overlay (change `mini-hud`). O aperto MUST NOT repetir, rodar por timer ou outro gatilho, enviar Enter, clique, movimento do cursor ou qualquer outra tecla, nem ler a tela.

Código: `src-tauri/src/vendor.rs` (`copy_vendor_search`, `set_vendor_selection`, `hotkey_text`), `src-tauri/src/vendor_hotkey.rs`, `src-tauri/src/hud.rs` (`toast`), `crates/hotkey/src/press.rs` (`run`, `chord`, `SEQUENCE`), `src/lib/VendorSearch.svelte`

#### Scenario: Copy

- **WHEN** o jogador clica em "Copy" no Upgrades view
- **THEN** o texto vai para o clipboard e nenhuma tecla é enviada ao jogo

#### Scenario: Atalho ligado com o jogo em primeiro plano

- **WHEN** a opção está ligada, o Path of Exile 2 está em primeiro plano, há um build e o jogador aperta F6 com "Good crafting bases" escolhido
- **THEN** o clipboard é salvo, recebe a busca desse preset, o jogo recebe Ctrl+F, Ctrl+A e Ctrl+V uma vez cada, nessa ordem, o clipboard anterior volta e o mini HUD mostra "Busca aplicada"

#### Scenario: Atalho sem o jogo em primeiro plano ou desligado

- **WHEN** a opção está desligada, ou o jogo não está em primeiro plano, e o atalho é apertado
- **THEN** nenhuma tecla é enviada, o clipboard não é lido nem escrito e nenhum toast aparece

#### Scenario: Sem build

- **WHEN** a opção está ligada, o jogo está em primeiro plano e não há build importado
- **THEN** nenhuma tecla é enviada, o clipboard não é tocado e o mini HUD mostra o toast pedindo um build e o overlay não abre

#### Scenario: Falha no envio

- **WHEN** o jogo bloqueia a entrada (roda como administrador) depois do Ctrl+F
- **THEN** o envio para, o clipboard anterior volta e o mini HUD mostra o toast de falha

#### Scenario: Jogo perde o foco no meio

- **WHEN** o jogo deixa de estar em primeiro plano depois do Ctrl+F
- **THEN** Ctrl+A e Ctrl+V não são enviados, o clipboard anterior volta e o mini HUD mostra "O jogo não está em foco"

#### Scenario: Aperto durante o price check ou repetição da tecla

- **WHEN** o atalho é apertado enquanto um price check roda, ou menos de 600 ms depois do fim de um aperto (repetição da tecla segurada)
- **THEN** nada é enviado nem tocado no clipboard (no primeiro caso o mini HUD mostra o toast de ocupado)

#### Scenario: Jogador copiou durante o aperto

- **WHEN** outro programa ou o jogador escreve no clipboard depois do texto do exiled
- **THEN** o clipboard anterior não é escrito por cima
