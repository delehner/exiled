## 1. Detecção

- [x] 1.1 `Identity`: reconfirmação pela zona (`Source::Zone`), pergunta (`asking`) quando não reconhece, ambíguo/sem anterior/sem zona/nível 1 não reconfirmam; nome desconhecido sob `Zone` é perguntado; testes (bate, não bate, ambíguo, sem anterior, subida de nível corrige)
- [x] 1.2 `Progress::ask`; o rol semeia o personagem anterior quando o watcher recomeça (`Identity::with_previous`)

## 2. Guia

- [x] 2.1 `HighlightMarks::since`/`MarksDelta::apply`; `active_guide.rs` anota as marcas feitas sob `Zone` e as move para o personagem certo na correção; testes
- [x] 2.2 `pick_log_character` avisa o guia (`on_character_picked`)

## 3. Pergunta no jogo

- [x] 3.1 `character_prompt.rs` + `hud::pick` (`View::Pick`, `hud_pick_fit`), comandos `hud_pick_character`/`hud_pick_dismiss`, permissões
- [x] 3.2 `PickPrompt.svelte` no HUD, faixa do personagem, i18n, preview `hud=pick`, monkey, teste do modelo

## 4. Fechamento

- [ ] 4.1 No jogo: relogar no mesmo lugar (reconfirma), relogar com outro personagem (pergunta), dois personagens na mesma cidade (pergunta)
