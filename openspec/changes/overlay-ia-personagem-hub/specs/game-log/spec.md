## MODIFIED Requirements

### Requirement: Status no overlay

O app SHALL enviar `log-status` (`off`, `not_found` ou `watching`) a cada mudança e responder `get_log_status`. A faixa do personagem SHALL mostrar nível, classe e zona (nível de área na dica) do perfil ativo; sem ele, o personagem do log SHALL aparecer na escolha da aba Personagem. Relatórios de um leitor já parado MUST ser ignorados.

Código: `src-tauri/src/game_log.rs` (`LogStatus`, `report`, `generation`), `src-tauri/src/lib.rs` (`get_log_status`), `src/lib/shell/CharacterStrip.svelte`

#### Scenario: Linha do overlay

- **WHEN** o perfil ativo é um Monk nível 12 e o log informou a área "Clearfell" de nível 3
- **THEN** a faixa mostra o emblema com 12, o chip "Monk" e a zona "Clearfell" com "(area level 3)" na dica
