## ADDED Requirements

### Requirement: Falas de NPC e mensagens de sistema

O leitor SHALL reconhecer falas de NPC e chefe (`<Nome>: <texto>` sem prefixo de canal, nome com espaço ou vírgula, que nome de jogador não tem) e as demais mensagens de sistema (`: <texto>`). Cópia malformada de mensagem conhecida MUST NOT virar mensagem de sistema. Esses eventos MUST ser transitórios: comparados e descartados, nunca guardados, registrados ou enviados.

Código: `crates/log_watcher/src/parse.rs` (`Event::NpcLine`, `Event::SystemLine`)

#### Scenario: Chat local

- **WHEN** o log tem "Party_Pal: The Bloated Miller: oi"
- **THEN** nenhuma fala de NPC é reconhecida

#### Scenario: Fala de chefe

- **WHEN** o log tem "Draven, the Eternal Praetor: Kneel."
- **THEN** é reconhecida a fala de "Draven, the Eternal Praetor"
