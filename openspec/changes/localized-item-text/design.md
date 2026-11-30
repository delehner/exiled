## Context

O texto do item vem do cliente do jogo no idioma escolhido pelo jogador. A busca do trade é por id de stat (`explicit.stat_…`), igual em todos os sites, e os preços do poe2scout são por nome em inglês. A GGG publica, em cada site de trade localizado, as mesmas listas públicas de dados (`/api/trade2/data/stats|items|static|filters`) com os textos daquele idioma e os mesmos ids.

## Goals / Non-Goals

- Goals: price check de itens copiados nos clientes pt-BR, es, ru, ja e ko; mensagem clara para o cliente Tencent; dados do jogo fora do git; nada novo enviado ao jogo nem lido dele.
- Non-Goals: buscar no site de trade da Kakao ou da Tencent (pedem login); traduzir de volta os nomes do item para o idioma do jogador (o item aparece com os nomes em inglês onde o dicionário os conhece); extrair os textos dos arquivos do jogo.

## Decisions

- **Traduzir para o layout em inglês e reaproveitar o parser**, em vez de um parser por idioma: o resto do app (pricing, upgrades, crafting, agente) continua lendo um `Item` em inglês. Alternativa descartada: buscar por texto localizado no runtime (exigiria versões localizadas de toda a lógica de casamento do `pricing`, como "reduced" ↔ "increased").
- **Fonte: listas públicas do site oficial de trade de cada idioma**, geradas por `cargo xtask item-text` e publicadas como os dados de crafting (índice sem cache + arquivos endereçados por hash), para que uma mudança no dia do lançamento chegue sem nova versão do app (**App: Data**).
- **Sem dependência nova.** As palavras do cabeçalho vêm do `ClientStrings` dos arquivos do jogo (CDN de patch), exportado pelo mesmo `npx pathofexile-dat` que o repositório já usa para as essências (`--dat fetch`, só no xtask; nada novo no app nem no `Cargo.lock`). Sem as tabelas, os rótulos dos filtros do site de trade. Os marcadores do texto simples ("(implicit)"...) não estão nas tabelas: ficam em inglês, com leitura estrutural para o que não for reconhecido.
- **Detecção** pela palavra de raridade (do filtro `rarity` do site) no valor de uma linha do cabeçalho; sem ela (moedas e gemas), pela escrita (cirílico, hangul, kana, han, latino). Português e espanhol compartilham palavras ("Raro"): vence o dicionário que reconhece mais linhas.
- **Realm por idioma**: pt-BR, es, ru e ja usam o realm internacional (`br.`, `es.`, `ru.`, `jp.pathofexile.com`, mesmas ligas de `www`). Coreano: Kakao Games (`poe.kakaogames.com`), com os mesmos ids de liga do internacional; a busca segue no site internacional por id de stat. Chinês simplificado: Tencent (`poe.game.qq.com`), com ligas próprias; não suportado no 1.0.

## Risks / Trade-offs

- Palavras do cabeçalho real diferentes dos rótulos do trade → mitigado pela leitura estrutural (o cabeçalho é lido por posição; item level também pela forma `Chave: número` em seção de uma linha).
- Listas `items` com contagens diferentes entre idiomas (bases com o mesmo nome localizado aparecem uma vez) → pareamento por âncoras (bases dos únicos) e só em trechos de mesmo tamanho; nomes ambíguos são descartados (melhor sem preço do que preço errado).
- Números com vírgula decimal ou ordem de valores diferente entre idiomas → a linha só é traduzida quando a contagem de `#` bate; senão fica como está.
