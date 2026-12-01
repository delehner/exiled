## 1. Log

- [x] 1.1 Eventos `PassiveAllocated` e `PassiveUnallocated` (com o horário da linha), teste de chat e de linhas malformadas
- [x] 1.2 `spawn_with_events` com a marca de backfill; fixture sintética e teste de ponta a ponta

## 2. Árvore ao vivo

- [x] 2.1 `build::live_tree`: mudanças em ordem sobre a importação, divergência, espera pelo personagem, descarte no fim da sessão, posição no log (histórico não reaplicado), reset na reimportação
- [x] 2.2 `guide::live::Classifier`: árvore do personagem x atlas pelos dados da árvore
- [x] 2.3 `LiveStore`: `passives.json` com escrita atômica, nome temporário único e gravações em série

## 3. App

- [x] 3.1 `passives.rs`: liga o log à árvore ao vivo, evento `live-tree`, comando `get_live_tree`
- [x] 3.2 `Builds::active` com a árvore ao vivo; `active_for_provider` só com o opt-in
- [x] 3.3 `CharacterProgress.passive_changes` só pelo `ProgressPermit`

## 4. Interface

- [x] 4.1 Seção da árvore na aba Build (`TreeLive.svelte`), "Reimportar do PoB", aviso de divergência e de alterações não atribuídas
- [x] 4.2 Textos nos 7 catálogos de i18n (e o texto do compartilhamento com a IA e o da leitura do log)
- [x] 4.3 Documentação (`docs/install.md`, README, `CLAUDE.md`)
