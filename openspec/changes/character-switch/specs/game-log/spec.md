## ADDED Requirements

### Requirement: Troca de personagem esquece o anterior

A linha `Async connecting to <host>.login.pathofexile2.com:<porta>` (login ou volta à seleção de personagem) SHALL gerar o evento `CharacterSelect`, que MUST apagar personagem, classe, nível e zona do progresso e somar 1 a `switches`. Só uma subida de nível posterior SHALL voltar a informar o personagem. Chat MUST NOT gerar o evento.

Código: `crates/log_watcher/src/parse.rs` (`login_server`, `Event::CharacterSelect`), `crates/log_watcher/src/watch.rs` (`Progress::apply`, `switches`)

#### Scenario: Volta à seleção de personagem

- **WHEN** o log mostra `: Old (Mercenary) is now level 11` e depois a conexão ao servidor de login
- **THEN** o progresso fica sem personagem, classe e nível, e `switches` aumenta em 1

#### Scenario: Troca de zona

- **WHEN** o jogador só muda de zona (conexão ao servidor de instância)
- **THEN** o progresso não é apagado

#### Scenario: Novo personagem sobe de nível

- **WHEN** depois da seleção chega `: New (Witch Hunter) is now level 97`
- **THEN** o progresso fica com essa classe e esse nível
