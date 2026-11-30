## Why

Decisão do Denilson (2026-11-30, issue #68, corpo reescrito que substitui o texto anterior e os comentários): telemetria opcional, sempre desligada por padrão, com termo aceito pelo jogador, para melhorar as chances de crafting; sem ela, o jogador usa só dados locais. O consentimento já está modelado em `crates/domain/src/telemetry.rs` (ADR 0009; `docs/architecture.md`, seção 9); esta change entrega a coleta, o envio, o backend e o aprendizado local. Pedida explicitamente por ele, conta como aprovada (ADR 0008 do handbook).

## What Changes

- Toggle visível no overlay, desligado por padrão, que abre o termo (o que é coletado, para quê, onde fica, como desligar e pedir exclusão); sem aceite, nada é enviado.
- Coleta automática a partir do price check que o jogador já faz: observação de mods de cada item checado e observação de craft quando checks seguidos do mesmo item têm diff compatível com uma currency. Sem "modo craft".
- Envio em lote, com retry, sem bloquear o overlay, só de campos parseados; backend serverless (infra no `exiled-site`) valida, agrega e publica `weights.json` por liga, que o app baixa.
- Sem telemetria: aprendizado local (`WeightSource`: uniforme → posterior local → agregado do servidor só com consentimento).
- Versão do termo nos settings, novo tipo de dado = nova versão e novo aceite, desligar para na hora, botão de exclusão; textos de privacidade do app e do site.

## Capabilities

### New Capabilities

- `telemetry`: consentimento na UI, coleta, envio, exclusão, aprendizado local e uso dos agregados.

### Modified Capabilities

(nenhuma; as regras de consentimento já na `main` são consumidas sem mudança)

## Impact

- Issue #68; branch `agent/68-telemetry` (PR draft); backend em PR draft separado no `exiled-site` (mesma branch).
- Novo crate `crates/telemetry` (registros, detecção de craft, contagens locais, fila, cliente HTTP, formato `weights.json` do `crates/crafting` do #70); `src-tauri/src/telemetry.rs`, `src-tauri/src/settings.rs` (campo `telemetry`), `src-tauri/src/lib.rs`, `crates/pricing` (`Pricer::current_league`), UI do toggle e do termo. Sem mudança de tipo do `domain` (o `domain.ts` não muda).
- Ligação com o motor (integração 1.0): `Engine::infer` explica os crafts detectados quando há dados reais da liga, e os pesos aprendidos (locais, ou do servidor com consentimento) entram no `EnginePlanner` por `crafting::TemplateWeights`.
- Infraestrutura nova no repositório `exiled-site` com custo recorrente: o merge desse PR é pendência do Denilson (ADR 0009 do handbook).
