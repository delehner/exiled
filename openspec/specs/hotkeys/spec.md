# hotkeys Specification

## Purpose

Atalhos globais configuráveis do overlay (price check, que a UI chama de **Selecionar item** porque o atalho seleciona o item e abre a visão do item, mostrar/esconder overlay e click-through): interpretação e forma canônica do texto do atalho, recusas por segurança e função, avisos de teclas de jogo, padrões F2/F3/F4, migração dos padrões antigos e registro individual de cada atalho no sistema (ADRs 0007 e 0008).

## Requirements

### Requirement: Padrões F2, F3 e F4

Os atalhos padrão SHALL ser F2 (price check), F3 (mostrar/esconder overlay) e F4 (click-through), distintos e sem nenhum aviso de tecla de jogo. Um teste MUST manter os padrões válidos, distintos e sem avisos (ADR 0008, decisão 1).

Código: `crates/hotkey/src/lib.rs` (`Action::default_keys`, `Hotkeys::default`, teste `defaults_are_valid_distinct_and_without_warnings`)

#### Scenario: Instalação nova

- **WHEN** não existe `settings.json`
- **THEN** os atalhos ativos são F2, F3 e F4 e `Hotkeys::default().check()` não tem problemas

### Requirement: Forma canônica do atalho

O texto do atalho SHALL ser interpretado sem diferenciar maiúsculas, aceitando espaços em volta de `+` e os códigos W3C do navegador (`Ctrl+KeyY`, `Alt+Digit1`), e SHALL ser gravado na forma canônica: modificadores na ordem Ctrl, Alt, Shift e depois a tecla, que é a forma que o `tauri-plugin-global-shortcut` interpreta.

Código: `crates/hotkey/src/shortcut.rs` (`Shortcut::from_str`, `Display`), `src-tauri/src/hotkeys.rs` (teste `canonical_keys_parse_in_the_plugin`)

#### Scenario: Texto do navegador

- **WHEN** a UI envia `alt + keys` para o price check
- **THEN** o atalho salvo é `Alt+S`

### Requirement: Recusas só por segurança e função

A verificação SHALL recusar (erro): tecla sem Ctrl ou Alt exceto F1–F12, tecla Windows, Enter/Esc/Backspace, F13+ e teclas desconhecidas, qualquer Ctrl+C, C no price check, Ctrl+V/X/A/Z/F, Alt+F4, Alt+Tab, Alt+Space, Ctrl+Alt+Delete e o mesmo atalho em duas ações. Nenhuma outra combinação MUST ser recusada (ADR 0008, decisão 3).

Código: `crates/hotkey/src/shortcut.rs` (`ParseError`, `Shortcut::rejection`), `crates/hotkey/src/lib.rs` (`Hotkeys::check_edited`)

#### Scenario: Atalho que cola

- **WHEN** o jogador tenta salvar Ctrl+V como price check
- **THEN** o salvamento é recusado com a mensagem `price check hotkey: Ctrl+V pastes (chat, stash search); pick another`

#### Scenario: Letra sem modificador

- **WHEN** o jogador grava só a tecla `K`
- **THEN** a verificação devolve erro pedindo Ctrl ou Alt, porque a tecla dispararia no chat

#### Scenario: Duplicado

- **WHEN** o jogador grava para o click-through o mesmo atalho do price check
- **THEN** o atalho recém-gravado (`edited`) recebe o erro de duplicado e o outro fica como estava

### Requirement: Teclas de jogo só avisam

Um atalho cuja tecla principal é de movimento (WASD, setas, Space), do bloco da mão esquerda (Q E R T F G Z X C V B, 1–5, Tab, \`), um binding padrão do Path of Exile 2, ou que usa Ctrl+Alt (AltGr), SHALL ser salvo com um aviso dizendo o conflito; o jogador MUST poder escolhê-lo mesmo assim (ADR 0008, decisão 2).

Código: `crates/hotkey/src/shortcut.rs` (`Shortcut::warning`, `is_movement`, `LEFT_CLUSTER`, `gameplay_use`)

#### Scenario: Ctrl+D escolhido pelo jogador

- **WHEN** o jogador grava Ctrl+D como price check
- **THEN** o atalho é salvo e a verificação devolve um aviso de que D é tecla de movimento

### Requirement: Atalho desligado e campos ausentes

Em `settings.json`, cada atalho SHALL ser um texto ou `null`; `null` (ou texto vazio) MUST desligar a ação, e um campo ausente SHALL receber o padrão. Arquivos de antes dos atalhos configuráveis (sem o campo `hotkeys`) SHALL receber os padrões.

Código: `crates/hotkey/src/lib.rs` (`Hotkeys`, `#[serde(default)]`, teste `serialized_shape_missing_fields_and_null`), `src-tauri/src/settings.rs`

#### Scenario: Click-through desligado

- **WHEN** o arquivo tem `{"price_check":"Alt+S","click_through":null}`
- **THEN** o price check é Alt+S, o show/hide fica no padrão F3 e o click-through fica sem atalho

### Requirement: Migração dos padrões antigos

`settings.json` SHALL guardar `hotkey_defaults_version` (atual 2; ausente = 1). Ao carregar, atalho ainda no padrão do ADR 0007 (Ctrl+D, Ctrl+Shift+D, Ctrl+Shift+Y) MUST passar ao novo, salvo se outro atalho já o usa; os mudados pelo jogador ficam. Salvar pela UI grava a versão atual.

Código: `crates/hotkey/src/lib.rs` (`Hotkeys::migrate_defaults`), `src-tauri/src/settings.rs` (`Settings::loaded`)

#### Scenario: Atualização com padrões antigos

- **WHEN** o arquivo sem versão tem price check Ctrl+D, show/hide Alt+Y e click-through Ctrl+Shift+Y
- **THEN** ao carregar ficam F2, Alt+Y e F4, com `hotkey_defaults_version` 2

#### Scenario: Escolhido de novo depois da atualização

- **WHEN** o arquivo tem price check Ctrl+D e `hotkey_defaults_version` 2
- **THEN** o price check continua Ctrl+D

### Requirement: Arquivo editado à mão é saneado

Ao carregar `settings.json`, um atalho com erro de verificação SHALL voltar ao padrão quando o padrão está livre, ou ficar desligado quando outro atalho já o usa; cada troca MUST ser registrada no log como aviso. Pela UI, um atalho com erro SHALL recusar o salvamento inteiro com a mensagem do erro.

Código: `crates/hotkey/src/lib.rs` (`Hotkeys::sanitized`), `src-tauri/src/settings.rs` (`Settings::loaded`, `Settings::validated_from_ui`)

#### Scenario: Atalho inválido no arquivo

- **WHEN** o arquivo tem price check `Ctrl+V` e os outros nos padrões
- **THEN** o price check carregado é F2 e o log tem um aviso `settings: price check hotkey "Ctrl+V" not usable (...); using F2`

### Requirement: Registro individual e atalho ocupado

Cada atalho válido SHALL ser registrado sozinho; um que falhe (em geral, ocupado por outro app) MUST NOT impedir os outros nem o app. A falha SHALL ir para o log, para o tray (item desativado e tooltip) e para o overlay (`get_hotkey_issues` e evento `hotkey-issues`).

Código: `src-tauri/src/hotkeys.rs` (`Registry::apply`, `tooltip`), `src-tauri/src/lib.rs` (`apply_hotkeys`, `tray_menu`), `src/App.svelte`

#### Scenario: F2 ocupado por outro app

- **WHEN** outro app já registrou F2 e o exiled inicia
- **THEN** F3 e F4 funcionam, o log tem `could not register F2 (price check)`, o tray tem o item desativado `F2 unavailable (used by another app)` e o tooltip `exiled - F2 unavailable`
- **AND** o overlay mostra o aviso, que o jogador pode dispensar na sessão

### Requirement: Registro refeito ao salvar e pausado durante a gravação

Os atalhos SHALL ser registrados de novo quando o jogador salva atalhos diferentes. Enquanto um campo de atalho grava uma combinação, todos os atalhos do exiled MUST ficar desregistrados (`pause_hotkeys`) e SHALL voltar (`resume_hotkeys`) ao fim, ao cancelar (Esc, perda de foco) ou ao fechar as configurações.

Código: `src-tauri/src/lib.rs` (`set_settings`, `pause_hotkeys`, `resume_hotkeys`), `src-tauri/src/hotkeys.rs` (`Registry::pause`, `Registry::resume`), `src/lib/HotkeyField.svelte`

#### Scenario: Gravar o atalho atual

- **WHEN** o jogador clica no campo do price check e pressiona F2, o atalho atual
- **THEN** F2 é gravado no campo em vez de disparar um price check, e depois do salvamento os atalhos voltam a ser registrados

### Requirement: Gravação na UI

O campo de atalho SHALL gravar a combinação pressionada (letras e dígitos pelo que a tecla digita, demais teclas pelo código físico), MUST pedir ao backend a verificação (`check_hotkeys`) antes de salvar, mostrar o erro sem salvar ou o aviso depois de salvar, e oferecer desligar (×) e "Reset to defaults".

Código: `src/lib/HotkeyField.svelte` (`finish`, `keyName`), `src/lib/SettingsPanel.svelte`, `src-tauri/src/lib.rs` (`check_hotkeys`)

#### Scenario: Teclado AZERTY

- **WHEN** um jogador com teclado AZERTY pressiona Alt e a tecla onde está impresso A
- **THEN** o campo envia `Alt+A` ao backend

### Requirement: Tecla de valores do equipamento

Um atalho global (`hotkeys.gear_values`, padrão F10, configurável) SHALL alternar os ícones de valor sobre os slots do equipamento e mostrar "Valores: on/off" no mini HUD. O estado SHALL ficar em `settings.json` (`show_gear_values`, ligado por padrão). MUST NOT enviar nada ao jogo. Com F10 ocupado, SHALL usar F11 ou F7.

Código: `crates/hotkey/src/lib.rs` (`Action::GearValues`), `src-tauri/src/inventory.rs` (`on_gear_values_hotkey`)

#### Scenario: Esconder e mostrar os valores

- **WHEN** com o inventário aberto e ícones nos slots equipados, o jogador aperta F10
- **THEN** o mini HUD diz "Valores: off", os ícones do equipamento somem (os da bolsa ficam) e o estado fica salvo; outro F10 diz "Valores: on" e os traz de volta

#### Scenario: Estado mantido ao reiniciar

- **WHEN** o jogador escondeu os valores e reinicia o exiled
- **THEN** os valores continuam escondidos

#### Scenario: F10 já ocupado

- **WHEN** um `settings.json` antigo já usa F10 em outro atalho
- **THEN** a tecla de valores fica com F11 e o log registra a troca
