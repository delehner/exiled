## Decisões

- **Sem biblioteca de i18n.** O volume (cerca de 520 chaves, 7 idiomas) cabe num módulo pequeno: catálogos como objetos TypeScript (`MessageKey` derivado do inglês, cada idioma tipado como `Catalog`, então chave faltando é erro de compilação), plurais por `Intl.PluralRules` e números e datas por `Intl`. Uma dependência nova seria gatilho do conselho sem ganho real.
- **Rust manda código, a UI traduz.** O backend não sabe o idioma da UI; vereditos, notas do vendedor e erros do pricing vão como `{ code, params }` junto do texto em inglês (logs, testes, versões antigas). Sem código conhecido, a UI mostra o inglês.
- **Bandeja.** O menu é montado no Rust; a UI envia os rótulos traduzidos ao iniciar e a cada troca de idioma. Rótulo vazio, longo demais ou sem `{keys}` cai no inglês.
- **Fontes.** Nada é baixado nem embutido para CJK: o Windows suportado já tem as fontes de interface de cada escrita. A Cinzel embutida (subconjunto latim básico) não tem acentos; misturar glifos letra a letra fica pior que trocar a fonte do título inteiro.
- **Idioma padrão.** `ui_language` vazio segue `navigator.language` (pt-* → pt-BR, es-* → es, zh-* → zh-CN); idioma sem catálogo cai no inglês.
