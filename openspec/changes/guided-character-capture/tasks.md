## 1. Domínio e build

- [x] 1.1 `domain::capture`: slots do percurso, validação de classe por slot, sessão (pular, voltar, refazer, confirmar item que não serve), armazenamento por personagem, `route_press`
- [x] 1.2 `Build::with_equipment` e `Build::from_character` (equipamento capturado sobre a build ou sozinho)
- [x] 1.3 `Deserialize` nos tipos do item (`item_parser`) para guardar itens em `gear.json`

## 2. App

- [x] 2.1 `gear.rs`: `gear.json`, comandos de captura, personagem ativo, evento `capture-state`, rota da hotkey em `price_check`
- [x] 2.2 `builds.rs`: equipamento do personagem ativo sobre a build, preço por equipamento
- [x] 2.3 Ativar o personagem que o log nomeia (`game_log::report`)

## 3. Interface

- [x] 3.1 `CapturePanel` na view Build, progresso no `SlotGrid`, idade por slot e "capturar este slot de novo"
- [x] 3.2 Etapa da árvore de passivas: reaproveita a importação do PoB
- [x] 3.3 Textos nos 7 catálogos de i18n; prévias pt-BR em `~/.cache/exiled-shots/capture/`

## 4. Pesquisa

- [x] 4.1 Decisões de campanha no `Client.txt`: sem linha de escolha ou recompensa; nada construído (ver `design.md`)

## 5. Testes

- [x] 5.1 Rota: a hotkey em captura vai ao slot, lê uma única vez; sem captura vai à view do item
- [x] 5.2 Validação de classe por slot; persistência por personagem; compatibilidade (arquivo antigo, build sem equipamento)

## 6. Revisão (guided-capture-fixes)

- [x] 6.1 Privacidade: classe e nível do log só ao provedor com o `ProgressPermit`
- [x] 6.2 Captura esquecida cancelada (overlay escondido, view, ociosa); aviso fora da view Build
- [x] 6.3 Salvamento serializado e temp único; leitura limitada e validada
- [x] 6.4 `active()` sem build composta velha; `follow_log` só quando o personagem do log muda
- [x] 6.5 Pular mantém o slot; "Slot vazio" e "Restaurar do PoB"; avisos de aperto descartado e percurso não salvo
