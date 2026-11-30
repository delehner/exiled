## 1. Infra

- [x] 1.1 `src/lib/i18n/`: tipos, `t`, plurais, `formatNumber`, `formatDate`, `Rich.svelte`, pseudo-idioma
- [x] 1.2 `ui_language` nas configurações e seletor **Language**; `lang` no `<html>`
- [x] 1.3 Códigos no Rust: `domain::Text`, `pricing::ErrorCode`, notas e vereditos do `upgrades`

## 2. Textos

- [x] 2.1 Todos os componentes com `t()`
- [x] 2.2 Bandeja traduzida (`set_tray_labels`)
- [x] 2.3 Catálogos pt-BR, es, ru, zh-CN, ja e ko (assistidos por máquina)
- [x] 2.4 Textos do Rust como códigos: erros de importação de build, parada do custo da build, guia da build, crafting (nomes, passos, notas, motivos, notas do alvo) e guias das melhorias

## 3. Visual

- [x] 3.1 Fontes por idioma em `src/theme.css`
- [x] 3.2 `?locale=` e pseudo-idioma na pré-visualização; nada cortado a 480 px

## 4. Verificação

- [x] 4.1 `npm test` (chaves, placeholders, plurais, textos vazios), `npm run check`, `npm run build`
- [x] 4.2 Testes do Rust (`TrayLabels`, configurações) e clippy do Windows
