## 1. Domínio

- [x] 1.1 `PressPlace` e `press_place` (slot do equipamento só com calibração do mesmo tamanho; bolsa; fora; desconhecido), testes em cada slot, célula, fora, sem calibração, outra resolução e sem jogo
- [x] 1.2 `route_press` com o lugar do aperto, `Offer::NotEquipped`, `equipped_in` (slot de troca aceita a arma); testes
- [x] 1.3 `GearStore::save_pressed` (só personagem ativo, nunca cria personagem, classe conferida) e `set_price_of` (só no mesmo item); testes
- [x] 1.4 `hotkey::Action::GearValues` (padrão F10, alternativas F11 e F7), `icon_shows`; testes de padrão, arquivo antigo, colisão, troca e desligar

## 2. App

- [x] 2.1 `price_check` lê o lugar do aperto sempre; captura guiada, salvamento automático e "Usar como meu item atual" só com item equipado
- [x] 2.2 Preço do aperto vai para o item salvo; `CheckEvent::Parsed::gear` ("Salvo em", sem personagem)
- [x] 2.3 Tecla de valores: `show_gear_values` em `settings.json` (só a tecla muda), ícones do equipamento filtrados, aviso no mini HUD

## 3. UI e docs

- [x] 3.1 Nota na view do item, avisos da captura, erros de "Usar como meu item atual", remover slot capturado sem build, atalho em Configurações, 7 catálogos
- [x] 3.2 `CLAUDE.md`
