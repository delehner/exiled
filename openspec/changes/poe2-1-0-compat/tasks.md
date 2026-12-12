## 1. Classes

- [x] 1.1 `base_class` com Duelist, Shadow, Spirit Walker e Martial Artist; hífen e caixa ignorados; parser aceita hífen na classe
- [x] 1.2 Classe desconhecida vai para a pergunta (`surely_same_base_class` em `level_up`)
- [x] 1.3 `CharacterClass` com as classes novas (resto `other`); `CLASS_SUGGESTIONS`
- [x] 1.4 Fixtures e testes: Duelist, classe desconhecida, Master-at-Arms

## 2. Liga

- [x] 2.1 `default_league`: atual do poe2scout, senão a mais nova do trade, senão HC, senão Standard; nunca `None` com liga listada
- [x] 2.2 Testes: duas ligas atuais, só Standard e Hardcore, liga escolhida sempre usada; textos de Settings e docs

## 3. Escudos

- [x] 3.1 Tower Shields, Crest Shields e Targes em trade, captura, slots, filtro e build cost
- [x] 3.2 Fixtures sintéticas de item e testes (parse e categoria)
- [x] 3.3 Filtro só com classes do `ItemClasses` do cliente 1.0.0.2.3 (`POE2_ITEM_CLASSES`): sem `Shields`; `Tower Shields`, `Crest Shields` e `Targes` no lugar; `Shields` de captura antiga vira as três; testes

## 4. Guia

- [x] 4.1 Interlúdios `legacy` fora do carregamento; `free_acts: [4]`; sem `kingsmarch:reward`
- [x] 4.2 Rótulo sempre "Ato N"; zona fora do guia com linha neutra; `acts.rs` com `G[1-6]`
- [x] 4.3 Destaque "uma tentativa só" nos mapas que podem falhar; Sacred Reservoir e Sealed Vault
- [x] 4.4 Testes
- [x] 4.5 Zonas dos Atos 5 e 6 do 1.0 em `campaign.json` (poe2db.tw, `verify: true`)

## 5. Verificação

- [x] 5.1 fmt/clippy/test, clippy do app para Windows, `npm run check && npm run build && npm test`, `npm run monkey`, `openspec validate --all --strict`
- [ ] 5.2 Checklist do `docs/launch-day.md` no jogo ao vivo (Denilson)
