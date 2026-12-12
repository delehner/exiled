## ADDED Requirements

### Requirement: Ícones só de URLs oficiais, em HTTPS

O app SHALL mostrar ícones só das URLs que as APIs oficiais devolvem (`item.icon` da trade, `IconUrl` do poe2scout) e só do host `web.poecdn.com`, em `https://`, sem credenciais e sem porta. Nenhuma imagem da GGG SHALL ser versionada nem incluída em mocks, e o app MUST NOT raspar a wiki nem o poedb.

Código: `crates/icons/src/lib.rs` (`validate_url`, `ALLOWED_HOSTS`), `crates/pricing/src/scout.rs` (`IconUrl`), `crates/pricing/src/trade/listings.rs` (`item.icon`), `src/lib/gameIcon.ts` (`allowed`)

#### Scenario: URL fora da lista

- **WHEN** o cache recebe `http://web.poecdn.com/a.png`, `https://web.poecdn.com.example.com/a.png` ou `https://web.poecdn.com:8443/a.png`
- **THEN** o pedido é recusado sem nenhuma requisição, e a view mostra o fallback

### Requirement: Cache em disco com limites

Cada imagem SHALL ser guardada sob o diretório de cache do app, com nome igual ao SHA-256 da URL. Uma imagem acima de 256 KB SHALL ser recusada, o cache SHALL ser mantido em até 32 MB removendo primeiro os arquivos mais antigos, e redirecionamentos MUST NOT ser seguidos. Só PNG, JPEG, WebP e GIF são aceitos (nunca SVG ou HTML).

Código: `crates/icons/src/lib.rs` (`MAX_ICON_BYTES`, `MAX_CACHE_BYTES`, `plan_eviction`, `image_mime`), `src-tauri/src/game_icons.rs`

#### Scenario: Imagem grande demais

- **WHEN** a resposta do CDN passa de 256 KB
- **THEN** nada é gravado e o comando devolve erro curto, sem a URL

#### Scenario: Cache cheio

- **WHEN** uma nova imagem faz o cache passar de 32 MB
- **THEN** os arquivos mais antigos são removidos até o cache caber no limite

### Requirement: Lista estática da trade só com a trade ligada

Com a configuração de trade ligada, o app SHALL ler uma vez por sessão a lista estática de itens do site de trade (`/api/trade2/data/static`, sem busca) para preencher os ícones que o poe2scout não tem. Com a trade desligada, o app MUST NOT contactar o site de trade para isso.

Código: `crates/pricing/src/trade/mod.rs` (`static_icon_map`, `icons_of_static`), `src-tauri/src/money.rs` (`get_currency_rates`, só com `trade_enabled`)

#### Scenario: Trade desligada

- **WHEN** a configuração de trade está desligada
- **THEN** nenhuma requisição vai ao site de trade, e os ícones vêm só do poe2scout

### Requirement: Carregamento sob demanda e sem bloquear a interface

Um ícone SHALL ser pedido só quando a view que o mostra está aberta, no máximo três ao mesmo tempo, e a interface MUST NOT esperar por ele. Uma falha (offline, não em cache, recusado) SHALL mostrar o fallback e ser pedida de novo só depois de 60 s.

Código: `src/lib/gameIcon.ts` (`iconSource`, `MAX_IN_FLIGHT`), `src/lib/GameIcon.svelte`

#### Scenario: Offline

- **WHEN** o jogador abre a Riqueza sem internet
- **THEN** as moedas aparecem com a abreviação ou o ícone em forma de glifo, e os valores continuam visíveis

### Requirement: Fallback e texto alternativo

Sem ícone, o app SHALL mostrar o glifo SVG existente ou a abreviação da moeda (`div`, `ex`, `c`). Um ícone que mostra algo com nome SHALL ter texto alternativo com esse nome; um ícone ao lado de um texto visível que já diz o nome SHALL ser decorativo (`alt` vazio).

Código: `src/lib/Money.svelte`, `src/lib/GameIcon.svelte`, `src/lib/CraftIcon.svelte`

#### Scenario: Valor com moeda sem ícone

- **WHEN** a moeda não tem URL de ícone
- **THEN** o valor mostra o número e a abreviação, com o nome completo no `title`

### Requirement: Valores com ícone da moeda

Todo valor em moeda (preço da checagem, Riqueza, Build cost, Upgrades, Craft, seletor de unidade) SHALL mostrar o número e o ícone da moeda no tamanho do texto, pelo mesmo `Money`. A conversão SHALL ser a de `moneyIn`, a mesma de `fmtIn`.

Código: `src/lib/Money.svelte`, `src/lib/money.svelte.ts` (`moneyIn`, `iconOf`), `src/lib/QuoteView.svelte`, `src/lib/WealthPanel.svelte`, `src/lib/BuildCostPanel.svelte`, `src/lib/UpgradesPanel.svelte`, `src/lib/CraftPanel.svelte`

#### Scenario: Preço da checagem

- **WHEN** a checagem mostra 3,5 divines
- **THEN** o valor aparece como "3,5" seguido do ícone de Divine Orb, com o nome "Divine Orb" como texto alternativo

### Requirement: Nós do diagrama de craft

No diagrama do Craft, um nó de moeda, essência ou omen SHALL mostrar o ícone da moeda quando ele existe; combinações de métodos e a base mantêm o glifo ou o nome.

Código: `src/lib/CraftFlow.svelte` (`nodeIcon`), `src/lib/CraftIcon.svelte`

#### Scenario: Nó de essência

- **WHEN** o plano usa "Perfect Essence of Haste" e o poe2scout tem o ícone
- **THEN** o nó mostra o ícone de 20 px; sem o ícone, o glifo de essência

### Requirement: Sem ícone para classe, ascensão e slots de build

O app SHALL NOT inventar ícone de classe, ascensão ou item de slot do build: nenhuma API recebida traz essas imagens. Essas telas mantêm os glifos SVG.

Código: `src/lib/BuildPanel.svelte` (sem alteração)

#### Scenario: Classe no build

- **WHEN** o build é importado
- **THEN** a classe e a ascensão aparecem em texto, como antes
