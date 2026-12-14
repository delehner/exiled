## ADDED Requirements

### Requirement: Padrões do 1.0.2 aplicados uma vez

O `settings.json` SHALL gravar `defaults_version` (versão atual: 1). Um arquivo sem o campo, ou abaixo da versão atual, SHALL ter "Ler o log do jogo", "Ver o preço automaticamente" e "Precificar raros pelo site de trade" ligados uma vez ao carregar. Ele SHALL ser regravado na hora com a versão atual. Nenhuma outra escolha do jogador MUST mudar; só a normalização que a carga já faz (atalhos, limites) é gravada junto. Depois disso, a escolha do jogador MUST valer.

Código: `src-tauri/src/settings.rs` (`DEFAULTS_VERSION`, `migrate_defaults`, `load`, testes)

#### Scenario: Atualização do 1.0.1

- **WHEN** o jogador atualiza do 1.0.1 com o log desligado, a tecla do inventário B e um atalho próprio
- **THEN** o log e a checagem de preço ficam ligados, e a tecla B e o atalho continuam iguais

#### Scenario: Desligar depois da atualização

- **WHEN** depois da atualização o jogador desliga o log e reinicia o app
- **THEN** o log continua desligado, também depois de reinstalar
