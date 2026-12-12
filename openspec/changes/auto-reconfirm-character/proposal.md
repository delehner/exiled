## Why

Pedido do Denilson (pedido explícito, conta como aprovado pelo ADR 0008 do handbook). Depois de um login (voltar à seleção, abrir o cliente) o app fica sem personagem confirmado até uma subida de nível, uma morte ou a escolha no seletor (requisito "Estado neutro sem perfil confirmado"). Nesse intervalo o guia aparece sem marcas e o clique não grava; em nível alto a subida de nível pode demorar muito. A decisão dele: **depois de um login, confirmar de novo sozinho o personagem anterior quando a primeira zona é a última zona conhecida dele; quando não der para reconhecer, abrir uma pergunta no jogo para o jogador escolher à mão.**

Risco aceito por ele: dois personagens na mesma cidade. Para não chutar, quando mais de um personagem conhecido tem aquela última zona, o app pergunta.

## What Changes

- **Reconfirmação pela zona:** a primeira zona de verdade depois de um login (com a linha `Generating level N area` antes) é comparada com a última zona (e o nível de área dela) do personagem que estava confirmado ou escolhido antes do login. Se só ele bate, ele volta a ser o ativo, com a origem nova "reconhecido pela zona" (`Source::Zone`). Não reconfirma quando: não havia personagem antes; ele não está no rol da liga; a zona ou o nível de área não batem; outro personagem conhecido tem a mesma última zona (ambíguo); a primeira área tem nível 1 (dica de personagem novo).
- **Pergunta no jogo:** quando a primeira zona não reconhece ninguém, o mini HUD mostra uma janela compacta "Qual personagem?" com os personagens conhecidos da liga (emblema, nome, classe, nível; o mais recente primeiro; o que a zona aponta marcado), "Outro / novo personagem" (abre o overlay no seletor) e ✕. Não é focável (o jogo continua em primeiro plano), espera o selo do F2, os ícones do inventário e a calibração, e some ao escolher, ao dispensar, num login novo ou quando o log prova o personagem. Escolher confirma o personagem como o seletor faz, e o guia volta (caminho de `guide-survives-restart`). A faixa do personagem no overlay diz que a pergunta está aberta no jogo.
- **Correção pelo log:** a reconfirmação pela zona é provisória. Uma subida de nível ou morte de outro personagem conhecido troca na hora (como hoje); um nome desconhecido que sobe de nível é perguntado ("É você?") em vez de tratado como membro do grupo. Subida de nível do próprio personagem promove a origem para "subida de nível".
- **Marcas do guia não vazam:** as marcas do guia (✓ de zona, to-dos marcados, concluídos pelo log) feitas enquanto o personagem está só reconhecido pela zona são anotadas; se o log ou o jogador mostram outro personagem no mesmo login, essas marcas saem do personagem errado (volta ao que tinha) e vão para o certo.
- A escolha no seletor do overlay (`pick_log_character`) passa a avisar o guia na hora (antes só a escolha da aba antiga avisava).

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `character-profiles`: reconfirmação pela zona depois do login e pergunta no jogo.
- `mini-hud`: a janela "Qual personagem?".
- `active-guide`: marcas feitas sob reconfirmação pela zona seguem o personagem certo.

## Impact

- `crates/log_watcher/src/identity.rs` (`Identity`, `Source::Zone`, `asking`), `crates/log_watcher/src/watch.rs` (`Progress::ask`); testes em `identity.rs` e `crates/log_watcher/tests/identity.rs`.
- `crates/guide/src/active/mod.rs` (`HighlightMarks::since`, `MarksDelta`), `src-tauri/src/active_guide.rs` (`sync_character`, marcas provisórias).
- `src-tauri/src/character_prompt.rs` (novo: quando mostrar), `src-tauri/src/hud.rs` (`View::Pick`, `hud_pick_fit`), `src-tauri/src/lib.rs` (`hud_pick_character`, `hud_pick_dismiss`), `src-tauri/src/game_log.rs`, permissões e `capabilities/hud.json`.
- `src/lib/hud/PickPrompt.svelte` (novo), `src/Hud.svelte`, `src/lib/shell/CharacterStrip.svelte`, `src/lib/logCharacter.ts` (`activeSource`), i18n, preview (`?view=hud&hud=pick`) e monkey.
- Privacidade: a janela lista só personagens do próprio jogador (perfis salvos); nenhum nome de outro jogador nem chat é guardado ou registrado no log do app.
- Fica como está (risco aceito, documentado): enquanto o personagem errado está reconhecido pela zona, um F2 num slot equipado salva o item nele e a última zona dele é atualizada; isso não volta atrás na correção. Depois de reiniciar o app no meio de uma reconfirmação, a anotação das marcas recomeça.
