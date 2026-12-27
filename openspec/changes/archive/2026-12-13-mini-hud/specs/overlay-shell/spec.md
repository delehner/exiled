## MODIFIED Requirements

### Requirement: Painel de configurações

O painel SHALL oferecer: trade, faixa ±%, liga, log do jogo, os atalhos, "Copy the item for me", "Vendor search hotkey" (desligada por padrão, com a tecla e a nota do que envia), "F2 abre" e "Ícones no inventário". Uma falha ao salvar MUST restaurar os valores anteriores e mostrar o erro.

Código: `src/lib/SettingsPanel.svelte`, `src-tauri/src/hud.rs` (`toast`), `src-tauri/src/lib.rs` (`set_settings`)

#### Scenario: Salvamento recusado

- **WHEN** o backend recusa a gravação
- **THEN** o painel volta aos valores anteriores e mostra `Could not save settings: <motivo>`

#### Scenario: Ligar o atalho do vendedor

- **WHEN** o jogador marca "Vendor search hotkey"
- **THEN** `vendor_hotkey` é salvo como verdadeiro e os atalhos são registrados de novo, com F6

#### Scenario: Toast do aperto

- **WHEN** o jogador aperta F6 e a busca é enviada, ou não há build, ou não há termos ligados, ou o envio falha
- **THEN** o mini HUD mostra por 2–3 s, perto do cursor e sem tirar o foco do jogo, o toast que diz qual desses casos foi, e o overlay não abre
