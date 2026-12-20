## ADDED Requirements

### Requirement: Padrões do 1.0.2 aplicados uma vez

Um `settings.json` sem `defaults_version`, ou abaixo da versão atual (1), SHALL ter "Ler o log do jogo", "Ver o preço automaticamente" e "Precificar raros pelo site de trade" ligados uma vez ao carregar. Ele SHALL ser regravado na hora com a versão atual. Nenhuma outra escolha do jogador MUST mudar. Depois disso, a escolha do jogador MUST valer.

Código: `src-tauri/src/settings.rs` (`migrate_defaults`)

#### Scenario: Atualização do 1.0.1

- **WHEN** o jogador atualiza do 1.0.1 com o log desligado, a tecla do inventário B e um atalho próprio
- **THEN** o log e a checagem de preço ficam ligados, e a tecla B e o atalho continuam iguais

#### Scenario: Desligar depois da atualização

- **WHEN** depois da atualização o jogador desliga o log e reinicia o app
- **THEN** o log continua desligado, também depois de reinstalar
