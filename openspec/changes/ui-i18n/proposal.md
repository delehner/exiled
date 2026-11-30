## Why

O Denilson decidiu (2026-11-30) que o exiled 1.0 suporta 7 idiomas: inglês, português (Brasil), espanhol, russo, chinês simplificado, japonês e coreano. Hoje todo texto do overlay é inglês fixo no código. Pedida explicitamente por ele, esta change conta como aprovada (ADR 0008 do handbook). A leitura de itens de clientes em outros idiomas é a change `localized-item-text`.

## What Changes

- i18n próprio, sem dependência nova: `src/lib/i18n/` com catálogos tipados (`locales/<code>.ts`, um por idioma, todos com todas as chaves do inglês), `t(key, params)` com placeholders `{name}` e plurais por `Intl.PluralRules`, `formatNumber`/`formatDate` por `Intl`, `Rich.svelte` para mensagens com marcação.
- **Language** nas configurações (`ui_language`, padrão: idioma do sistema, com inglês como reserva). Muda na hora, sem reiniciar; `lang` do `<html>` segue o idioma.
- Mensagens que vêm do Rust viram código + parâmetros (`domain::Text`, `pricing::ErrorCode`) e a UI traduz (`rust.<code>`, `error.<code>`); o texto em inglês continua no Rust para logs e testes.
- Menu e dica da bandeja traduzidos: a UI manda os rótulos (`set_tray_labels`), com o inglês como padrão e reserva.
- Fontes: cirílico e CJK com as fontes de interface do Windows (Microsoft YaHei UI, Yu Gothic UI / Meiryo UI, Malgun Gothic); a Cinzel embutida só cobre latim básico, então os títulos usam a serifa da interface nesses idiomas e em pt-BR e es.
- Catálogos marcados como tradução assistida por máquina, com revisão de nativos bem-vinda; termos do jogo seguem o cliente localizado.
- Teste (`npm test`): todo idioma tem todas as chaves, os mesmos placeholders, as formas de plural do idioma e nenhum texto vazio. Pré-visualização com `?locale=` e pseudo-idioma para achar texto cortado a 480 px.

## Impact

- `src/lib/i18n/` (novo), todos os componentes em `src/`, `src/theme.css`, `src/main.ts`, `design/preview/`; `package.json` (`npm test`).
- `src-tauri/src/settings.rs` (`ui_language`), `src-tauri/src/hotkeys.rs` (`TrayLabels`), `src-tauri/src/lib.rs` (`set_tray_labels`, códigos nos eventos de erro).
- `crates/domain` (`Text`), `crates/upgrades` (notas e vereditos com código), `crates/pricing` (`ErrorCode`).
- Fica em inglês por enquanto (vem do Rust como texto pronto): nomes, passos e notas das estratégias de crafting, passos do guia, erros de importação de build e motivos de parada do custo da build.
