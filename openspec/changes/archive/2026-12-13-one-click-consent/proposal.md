## Why

No pacote 1.0.2, quase ninguém liga a telemetria: a pergunta da primeira execução era um cartão pequeno no fim da tela ("Ajudar a melhorar as chances de craft com dados anônimos?"), e ligar exigia abrir os termos e ligar cada tipo de dado à mão. O Denilson pediu (coordenador, 2026-12-13) uma tela de consentimento de um clique: um "Aceitar tudo" em destaque, que vale como consentimento LGPD/GDPR, sem caixa pré-marcada, sem nada enviado antes do clique, gravado com a versão dos termos e revogável por tipo em Ajustes › Privacidade. Pedida explicitamente por ele, conta como aprovada (ADR 0008 do handbook).

## What Changes

- **Tela de consentimento** (`src/lib/ConsentScreen.svelte`) sobre o conteúdo do overlay, na primeira execução (telemetria desligada e nunca respondida nesta máquina) e sempre que o estado for `needs_consent` (termos novos sobre um aceite antigo). Nunca com a telemetria ligada.
- Um primário, **"Aceitar tudo"** (`x-btn`, 52 px), que aceita de uma vez todos os tipos oferecidos (`offered_data_types`) na versão vigente (`accept_telemetry_terms`). Logo abaixo, dois botões secundários visíveis (`x-chip` com borda, texto do corpo, contraste de texto; sem dark pattern): **"Escolher"**, que abre na mesma tela um toggle por tipo, todos desligados, com **"Salvar escolhas"** (grava exatamente os tipos ligados, com a versão dos termos), e **"Agora não"**, que deixa tudo desligado (e, em `needs_consent`, limpa o aceite antigo com `turn_off_telemetry`).
- Antes do clique, o texto: dados pseudônimos (ID aleatório da instalação; Jogatina também um ID aleatório por personagem), nunca nomes, chat ou o que se digita, para o nosso servidor nos Estados Unidos, revogável em Ajustes › Privacidade; em "Escolher", cada tipo diz exatamente o que envia (B6 do QA 1.0.2; revisão jurídica da política do site).
- Depois do "Agora não", a telemetria continua ligável por tipo em Ajustes › Privacidade (testado em `crates/domain/src/telemetry.rs`).
- A versão dos termos fica em 2: a semântica do consentimento (tipos, o que é coletado) não muda. Links para os **Termos** e a **Política de privacidade** em `exiledoverlay.com` (comando `open_legal_page`, URL fixa no Rust: `/pt-br/...` para pt-BR, a página em inglês para os outros idiomas) e a versão dos termos.
- **Sai a pergunta antiga** do fim da tela (`TelemetryToggle` com `prompt`) e suas chaves `char.telemetry.*`; a resposta antiga (`exiled.telemetry.asked`) conta, ninguém é perguntado duas vezes.
- **Nada muda nas regras:** desligada até o clique, sem "instalar = aceitar", só enums e números, sem nomes nem chat, ID pseudônimo da instalação, revogável por tipo e exclusão em Ajustes › Privacidade. O log do jogo (ligado por padrão em outra change) é local e não passa por esta tela.

## Capabilities

### New Capabilities

(nenhuma)

### Modified Capabilities

- `usage-telemetry`: o aceite pode vir do "Aceitar tudo" (todos os tipos num clique explícito); termos novos mostram a tela de consentimento; requisito novo da tela de um clique.
- `overlay-shell`: a primeira execução mostra a tela de consentimento no lugar da pergunta no fim da tela.

## Impact

- `src/lib/ConsentScreen.svelte` (novo), `src/lib/consent.ts` e teste (novo), `src/App.svelte`, `src/lib/TelemetryToggle.svelte` (sai o `prompt`), `src/lib/i18n/locales/*` (chaves `consent.*`; saem `char.telemetry.*`), `src-tauri/src/telemetry.rs` (`open_legal_page`, `legal_url`, teste), `crates/domain/src/telemetry.rs` (testes), `src-tauri/src/lib.rs`, `src-tauri/permissions/overlay.toml`, `design/preview` (`telemetry=ask|changed`), `scripts/monkey.mjs`, `docs/telemetry.md`, `CHANGELOG.md`.
