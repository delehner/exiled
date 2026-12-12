## 1. Modelo

- [x] 1.1 `Profile`/`ProfileStore` com liga, build e arquivo morto; `profiles.json`
- [x] 1.2 Migração única de `gear.json`, `builds.json` e `build.json`
- [x] 1.3 `CharacterSource` e `sync_from_source`

## 2. Detecção e velocidade

- [x] 2.1 `ClientOpened`, troca imediata por subida de nível de conhecido, dica de personagem novo, sugestão pela zona
- [x] 2.2 Estado neutro no login; nenhum fallback para outro perfil
- [x] 2.3 Espera por evento com reserva de 200 ms e teste de tempo

## 3. Interface

- [x] 3.1 Pílula "Trocar personagem" sempre visível e seletor de um clique
- [x] 3.2 Hotkey `pick_character` (Shift+F3)
- [x] 3.3 Aba Build: vazio para personagem novo, "Copiar build de outro personagem" explícito
- [x] 3.4 Textos nos 7 catálogos

## 4. Harness

- [x] 4.1 Sequências de `Client.txt` + asserções do perfil (troca entre conhecidos, novo, relog, troca sem subir de nível, migração com build sem dono, EA vs 1.0)
- [x] 4.2 Teste de front-end: nunca mostra a build de outro perfil

## 5. Riqueza

- [x] 5.1 Valor do equipamento por personagem em cada registro e soma da liga (`league_gear`)
- [x] 5.2 Troca "Liga" / "Personagem" lembrada; estado neutro sem dados de outro perfil
- [x] 5.3 Testes: soma e valores por personagem (Rust), visão Personagem nunca mostra outro perfil (front-end)

## 6. Aba Personagem

- [x] 6.1 Aba Build renomeada para Personagem: cartão (nome, classe, nível, liga, origem), build, equipamento
- [x] 6.2 Bloco "Qual personagem você está jogando?" no estado neutro, focado, com a lista de um clique e Shift+F3
- [x] 6.3 Aviso nas abas Guia e Melhorias; monkey do estado neutro; teste de `activeSource`
