## ADDED Requirements

### Requirement: Compra instantânea e ida ao hideout pelo site oficial

Um anúncio com `hideout_token` no fetch SHALL ter a etiqueta "Compra instantânea" e "Ir ao hideout", que abre no navegador a busca no site oficial do trade, onde o jogador, logado, clica em "Travel to Hideout". O token MUST ser descartado na leitura. O overlay MUST NOT usar sessão ou credencial do jogador, nem fazer requisição além da busca e do fetch. "Copiar sussurro" SHALL continuar nos anúncios com sussurro.

Código: `crates/pricing/src/trade/listings.rs`, `src/lib/ListingsList.svelte`

#### Scenario: Anúncio de compra instantânea

- **WHEN** o fetch traz um anúncio com `hideout_token` e sem sussurro
- **THEN** a lista mostra a etiqueta "Compra instantânea" e "Ir ao hideout", sem "Copiar sussurro", e o token não aparece no que vai para a UI

#### Scenario: Ir ao hideout

- **WHEN** o jogador clica em "Ir ao hideout"
- **THEN** o navegador padrão abre a página da busca no site oficial do trade (o site não tem endereço que destaque um anúncio), e nenhuma requisição a mais é feita pelo overlay

#### Scenario: Viajar direto do overlay

- **WHEN** o jogador quer viajar ao hideout sem passar pelo site, ou filtrar o trade dentro do jogo
- **THEN** não há como ainda: viajar direto precisa do OAuth/API da GGG (planejado para depois da 1.0) e filtrar no jogo espera um recurso da GGG; o overlay nunca digita no jogo

#### Scenario: Anúncio só com sussurro

- **WHEN** o anúncio traz sussurro e não traz `hideout_token`
- **THEN** ele mostra só "Copiar sussurro", como antes
