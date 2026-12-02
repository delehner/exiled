## 1. Detecção

- [x] 1.1 `log_watcher::Identity`: regras de subida de nível, membro do grupo, classe base, última zona, morte, pergunta e escolha à mão
- [x] 1.2 Evento `OtherPlayer` (entrou ou saiu da área) só com a marca `player_tag`, nunca o nome
- [x] 1.3 `Progress` com `source` e `confirm`; `Identity::apply_to` dá o que o overlay mostra

## 2. App

- [x] 2.1 `game_log.rs` alimenta a detecção com cada evento e filtra as subidas de nível de outros jogadores
- [x] 2.2 `GearStore::remember` cria ou atualiza o registro (classe, nível, última zona) sem tirar lugar de quem tem gear
- [x] 2.3 Comandos `pick_log_character` e `answer_log_character`; permissões
- [x] 2.4 Linha de status com nome, palpite marcado, pergunta "é você?", conhecidos e seletor com nome; escolher funciona depois de esquecer (confirmação na hora, change `inputs-monkey-hideout`)
- [x] 2.5 Textos nos 7 catálogos de i18n

## 3. Harness

- [x] 3.1 Fixtures `identity_*.txt` e `tests/identity.rs` (login, subida de nível, membro do grupo, troca, relogin, outro idioma)
- [x] 3.2 `tests/character_flow.rs`: linha → personagem → registro → payload da linha de status (fixture JSON compartilhada)
- [x] 3.3 `src/lib/logCharacter.test.mjs` no `npm test`: linha de status e salvar depois de um esquecer confirmado e de um cancelado
- [x] 3.4 `rust.yml` roda também quando muda `src/lib/fixtures/`

## 4. Revisão

- [x] 4.1 Subidas de nível do candidato retidas (classe e nível, no máximo 16) e repassadas no "sim"
- [x] 4.2 `pick_class`: escolha mantém a classe base do registro salvo, com teste
