## 1. Workflow

- [x] 1.1 `build` sem environment, só o instalador sem assinatura como artefato
- [x] 1.2 Job `sign` com o environment `release`: `npm ci --ignore-scripts` e só o signer
- [x] 1.3 `crafting-data-build` sem environment (`cargo run --locked`), `crafting-data` só baixa e sobe
- [x] 1.4 `tree-data` com `permissions: contents: read`, sem environment
- [x] 1.5 Comentário do cabeçalho e `docs/release.md` com o invariante

## 2. Verificação

- [x] 2.1 YAML válido; `openspec validate --all --strict`
- [ ] 2.2 Primeira tag `v*` depois do merge roda os sete jobs até o fim
