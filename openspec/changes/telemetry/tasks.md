## 1. Consentimento e UI

- [ ] 1.1 Toggle visível no overlay, desligado por padrão, que abre o termo
- [ ] 1.2 Aceite grava `TelemetryConsent` (versão do termo, tipos de dado, id de instalação aleatório) nos settings
- [ ] 1.3 Desligar para o envio na hora; botão para pedir exclusão dos dados da instalação

## 2. Coleta e envio

- [ ] 2.1 Observação de mods a partir de cada price check (base, ilvl, raridade, ids/tiers dos mods)
- [ ] 2.2 Observação de craft por diff entre checks do mesmo item; ambíguos descartados ou ponderados
- [ ] 2.3 Envio em lote com retry, fora da thread da UI, só com `TelemetryConsent::allows`

## 3. Backend (repositório exiled-site)

- [ ] 3.1 Backend serverless com validação (resultado possível, limite por instalação), sem guardar IP
- [ ] 3.2 Agregação com correção de viés e publicação de `weights.json` por liga
- [ ] 3.3 Custo recorrente estimado no PR de infraestrutura (merge pelo Denilson)

## 4. Pesos no motor

- [ ] 4.1 `WeightSource` em `crates/crafting`: uniforme → posterior local → agregado do servidor
- [ ] 4.2 Toda estimativa mostra a `WeightsOrigin`

## 5. Textos e verificação

- [ ] 5.1 Textos de privacidade do app e do site
- [ ] 5.2 fmt/clippy/test, `npm run check && npm run build`, CI verde
