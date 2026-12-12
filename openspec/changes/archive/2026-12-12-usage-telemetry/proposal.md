## Why

Decisão do Denilson (2026-11-30): "gostaria de trackear tudo o que o usuario faz, quando ele marca que as telemetrias estao habilitadas... quero que o overlay seja um companion de verdade". Ele escolheu (a) coletar o uso do app **e** a jogatina lida do `Client.txt` (nível, zonas, tempo por ato, mortes), sem nomes e sem chat, e (b) entregar na 1.0 (lançamento em 2026-12-11). Change pedida explicitamente por ele, conta como aprovada (ADR 0008 do handbook).

A regra inegociável do `CLAUDE.md` dizia "Never sent: ... `Client.txt` data, character". Ela muda por decisão dele: a jogatina pode ser enviada **só** sob um consentimento novo e separado. Conta, nomes de personagem, chat, texto de item, texto da área de transferência e nomes de jogadores continuam proibidos, sob qualquer consentimento.

## What Changes

- Termos versão 2 com um toggle por tipo de dado, todos desligados por padrão: "Craft" (o que já existia), "Uso do app" e "Jogatina (do Client.txt)". Tipo de dado novo = termo novo = novo aceite: quem aceitou a versão 1 é perguntado de novo e nada novo é enviado antes disso.
- O termo diz o que é coletado, para quê, onde fica, por quanto tempo, como desligar e como pedir exclusão. Mostra o ID pseudônimo da instalação com o botão "Copiar ID" e o pedido de exclusão; o aviso de privacidade fica visível ao lado dos toggles. Textos nos 7 idiomas.
- Eventos tipados (`domain::telemetry::events::TelemetryEvent`), com allowlist estrita: só enums e números, nenhum campo de texto livre. Uso: início e fim do app, tela aberta e tempo na tela, hotkey usada, ações do hub de item, craft planejado, build importada (só o tipo de origem), passos da captura de equipamento, filtro gerado e salvo, configuração alterada (nome e valor enum ou bool, nunca caminho), código de erro, uso do assistente (só a contagem de turnos). Jogatina: subida de nível (nível e classe), zona (nível da área e ato), tempo por ato, mortes, passivas por id de nó, duração da sessão; o personagem é só um UUID aleatório guardado localmente, nunca o nome.
- Fila em lote com limite, amostragem dos eventos frequentes (com peso), nada guardado antes do consentimento do tipo, eventos descartados ao desligar. Tela local "Ver dados enviados" mostra os últimos itens enfileirados, como saem.
- Backend (repositório `exiled-site`): `POST /v1/events` com a mesma allowlist validada no servidor, armazenamento em S3 por uso com expiração de 13 meses, e a exclusão por id de instalação passa a apagar também os eventos.
- `CLAUDE.md`, `docs/telemetry.md` e o texto de privacidade do site atualizados.

## Capabilities

### New Capabilities

- `usage-telemetry`: consentimento por tipo, eventos de uso e de jogatina, fila, auditoria local e exclusão.

### Modified Capabilities

(nenhuma spec em `openspec/specs/`: a capability `telemetry` ainda está na change `telemetry`, não arquivada; os requisitos dela de consentimento e exclusão continuam valendo e são estendidos aqui)

## Impact

- `crates/domain/src/telemetry.rs` e `telemetry/events.rs` (consentimento por tipo, `TERMS_VERSION = 2`, enum de eventos), `crates/telemetry` (`events.rs`, `gameplay.rs`, `usage.rs`, cliente `POST /v1/events`), `src-tauri/src/telemetry.rs` (comandos, ganchos de início, fim, hotkey e log), `src/lib/telemetry.ts`, `TelemetryToggle.svelte`, `TelemetryTerms.svelte`, os 7 catálogos de idioma e pontos de chamada finos nas telas.
- Repositório `exiled-site`: `api/validate.js`, `api/index.js`, rota no API Gateway e regra de expiração no bucket de dados (PR draft separado; sem recurso novo de custo fixo).
- Passivas entram pelos eventos ao vivo do parser (change `passive-tree-from-log`, só o número do nó do PoB, `passives::node_number`). Morte: o parser passa a reportar `: <nome> has been slain.` (visto no `Client.txt` real) e só a do personagem em jogo conta. O ato vem da exportação RePoE `world_areas` (`crates/telemetry/src/acts.rs`).
