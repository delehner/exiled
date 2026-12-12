## ADDED Requirements

### Requirement: Classes do 1.0

O app SHALL reconhecer as classes do 1.0: Duelist (Knight, Master at Arms), Shadow (Assassin, Infiltrator), Spirit Walker (Huntress) e Martial Artist (Monk), ignorando caixa, hífens e espaços repetidos. A subida de nível SHALL aceitar hífen dentro de uma palavra da classe. Na telemetria, classe desconhecida SHALL virar `other`.

Código: `crates/log_watcher/src/identity.rs` (`base_class`), `parse.rs`, `crates/domain/src/telemetry/events.rs`, `src/lib/classes.ts`

#### Scenario: Duelist salvo

- **WHEN** o personagem salvo "Blade_Duel" (Duelist) sobe de nível com `: Blade_Duel (Duelist) is now level 16`
- **THEN** o app o reconhece como o jogador, sem perguntar

#### Scenario: Ascensão com hífen

- **WHEN** chega `: Hyph_Duel (Master-at-Arms) is now level 40` e "Hyph_Duel" está salvo como Duelist
- **THEN** a linha é uma subida de nível e o app reconhece o jogador

### Requirement: Classe desconhecida vai para a pergunta

Uma subida de nível de um nome salvo com uma classe que o app não conhece MUST NOT ser aceita como o jogador: SHALL ir para a pergunta "É você?".

Código: `crates/log_watcher/src/identity.rs` (`surely_same_base_class`, `level_up`)

#### Scenario: Classe desconhecida

- **WHEN** chega `: Old_Monk (Brand New Class) is now level 20` e "Old_Monk" está salvo como Monk
- **THEN** o app pergunta "É você?" em vez de aceitar o nome
