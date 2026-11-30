## ADDED Requirements

### Requirement: Instalador assinado em Authenticode

O release SHALL enviar o instalador sem assinatura à SignPath, com aprovação manual, e publicar só o instalador devolvido assinado em Authenticode. A assinatura minisign do updater MUST ser feita sobre ele, e o job que fala com a SignPath MUST NOT compilar código do projeto.

Código: `.github/workflows/release.yml` (`authenticode`, `sign`), `.signpath/artifact-configuration.xml`, `README.md` (Code signing policy), `docs/release.md`

#### Scenario: Release com aprovação

- **WHEN** uma tag `v*` dispara o release e o aprovador aprova o pedido na SignPath
- **THEN** o instalador publicado tem assinatura Authenticode válida e a assinatura minisign confere com ele

#### Scenario: Pedido recusado ou sem aprovação

- **WHEN** o pedido de assinatura é recusado ou expira
- **THEN** o release falha antes do job `sign` e nada é publicado
