## ADDED Requirements

### Requirement: Atos 5 e 6 no lugar dos interlúdios

As zonas dos interlúdios (`legacy`) MUST NOT ser carregadas; só o Ato 4 SHALL ser livre; o ato SHALL ser sempre "Ato N". Uma zona fora dos dados MUST NOT gerar aviso nem manter o passo anterior; a aba Guia SHALL dizer que a zona ainda não está no guia.

Código: `crates/guide/data/campaign.json`, `crates/guide/src/active/data.rs`, `src/lib/activeGuide.ts`, `src/lib/CampaignStep.svelte`

#### Scenario: Zona do Ato 5 fora dos dados

- **WHEN** o jogador sai de Isle of Kin e entra numa zona do Ato 5 que o guia não tem
- **THEN** nenhum aviso aparece, o passo de Isle of Kin deixa de valer e a aba Guia diz que a zona ainda não está no guia

#### Scenario: Zona antiga de interlúdio

- **WHEN** o log escreve "The Khari Bazaar"
- **THEN** o guia não mostra nada

### Requirement: Zonas dos Atos 5 e 6 nos dados

As zonas dos Atos 5 e 6 do 1.0 SHALL estar em `campaign.json` (rota, waypoints e chefes de fontes públicas, `verify: true` até a conferência no jogo) e SHALL mostrar o passo da zona como nos Atos 1 a 4.

Código: `crates/guide/data/campaign.json`, `crates/guide/src/active/tests.rs`

#### Scenario: Zona do Ato 5 nos dados

- **WHEN** o log escreve `: You have entered Oriath Harbour.`
- **THEN** a pílula mostra o passo de Oriath Harbour (Ato 5)

### Requirement: Mapas que podem falhar

Jade Isles, Derelict Mansion, Patriarch Halls, Matriarch Halls, Sacred Reservoir e Sealed Vault SHALL ter o destaque de prioridade 1 "Uma tentativa só: morrer encerra o mapa" (en, pt-BR e as demais línguas do modelo), com `verify: true` até a conferência no jogo.

Código: `crates/guide/data/maps.json`

#### Scenario: Entrar em Derelict Mansion

- **WHEN** o jogador entra em Derelict Mansion
- **THEN** o primeiro destaque do mapa diz que morrer encerra o mapa
