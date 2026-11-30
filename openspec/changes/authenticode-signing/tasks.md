## 1. Código

- [x] 1.1 Job `authenticode` no `release.yml`; `sign` depende dele
- [x] 1.2 `.signpath/artifact-configuration.xml`
- [x] 1.3 README (Code signing policy) e `docs/release.md`

## 2. Fora do código (Denilson)

- [ ] 2.1 Repositório público com licença OSI e inscrição na SignPath Foundation aprovada
- [ ] 2.2 Projeto `exiled`, política `release-signing` e configuração `installer` na SignPath; `SIGNPATH_API_TOKEN` no environment `release`; trocar `<SIGNPATH_ORGANIZATION_ID>` no workflow

## 3. Verificação

- [x] 3.1 YAML válido; `openspec validate --all --strict`
- [ ] 3.2 Primeira tag `v*` depois da aprovação roda os jobs até o fim e o instalador publicado mostra a assinatura Authenticode
