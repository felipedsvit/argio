# Roadmap de componentes

Controle do que já existe e do que falta do [catálogo](componentes.md). O catálogo diz **quais** componentes o ArgIO quer ter; este arquivo diz **em que situação** cada um está. O que entra na primeira versão continua definido pelo [PRD](PRD.md#escopo-da-primeira-versão): este roadmap não cria requisito nem promete prazo.

Os símbolos da fonte CC, da bateria, dos polos avulsos, do resistor, do fim de curso, dos detectores, do emissor, da sirene e da cigarra são desenho próprio, sem referência normativa; os demais seguem a numeração anterior da UNE-EN 60617. Nenhum foi conferido com a base oficial atual da IEC 60617; o painel de propriedades mostra a situação de cada um.

Nas linhas `Implementado` e `Parcial`, chave e terminais são os do código ([definitions.rs](../crates/argio-catalog/src/definitions.rs)). Nas demais, chave, terminais e propriedades são **propostas**: o catálogo só traz nomes. A numeração de terminais segue a prática IEC e precisa ser confirmada antes de implementar cada tipo.

## Visão geral

**79 componentes e 208 variações** acompanhados, nas categorias 1 a 11 e 19. As ferramentas de desenho ficam fora.

Situação das variações: **158** `Implementado`, **32** `Parcial`, **0** `Proposto`, **0** `A definir`, **18** `Adiado`. O programa tem **209 tipos**, com de zero a dez terminais. Além deles, fios e junções.

A [ADR-037](ADR.md#adr-037--comando-sinalização-e-sensores-complementares) acrescentou 32 tipos da biblioteca visual, que não entram nas contagens e tabelas abaixo: `source.dc.pair`, `source.ac.earth`, `supply.transformer.iii`, `button.emergency.nc`, `switch.selector.2`, `switch.selector.3`, `switch.limit.lever.no`, `coil.impulse`, `relay.complete`, `lamp.indicator`, `lamp.flashing`, `signal.bell`, `signal.horn`, os quatro `power.rectifier.*`, `power.controller.ac` e `.dc`, os seis `detector.reflex.*`, os seis `detector.proximity.*` e `detector.photo.barrier.no`.

**Adiadas** — As categorias 12 a 18 não são acompanhadas por enquanto: 12 Lógica, 13 Ladder, 14 GRAFCET, 15 Entrada/Saída e 16 Atuadores pneumáticos (39 componentes e 55 variações no catálogo), e 17 e 18, Símbolos 2D e 3D, que são formas de representar.

Por enquanto, só o que é **elétrico**; os sensores continuam. Diodo, retificador, fontes de alimentação, partida eletrônica, variadores e a bobina de eletroválvula entraram com a [ADR-035](ADR.md#adr-035--conversores-partida-eletrônica-e-diodo). Nas categorias acompanhadas, ficam `Adiado`: os blocos de comando separados e os controladores de motor de passo (categoria 6); todos os relés eletrônicos (categoria 11); e o intertravamento, que é mecânico (C04-09). Continuam contados na tabela.

| # | Categoria | Componentes | Variações | Implementado | Parcial | Adiado |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Alimentações | 7 | 19 | 19 | 0 | 0 |
| 2 | Fusíveis, Seccionadoras | 3 | 15 | 15 | 0 | 0 |
| 3 | Disjuntores | 5 | 15 | 15 | 0 | 0 |
| 4 | Contatores, Interruptores | 3 | 9 | 8 | 0 | 1 |
| 5 | Motores | 12 | 12 | 12 | 0 | 0 |
| 6 | Potência | 8 | 14 | 7 | 1 | 6 |
| 7 | Contatos | 4 | 16 | 16 | 0 | 0 |
| 8 | Acionamentos | 5 | 20 | 20 | 0 | 0 |
| 9 | Detectores | 7 | 39 | 8 | 31 | 0 |
| 10 | Bobinas, Sinalizações | 8 | 10 | 10 | 0 | 0 |
| 11 | Relés eletrônicos | 11 | 11 | 0 | 0 | 11 |
| 19 | Cabos e Conexões | 6 | 28 | 28 | 0 | 0 |
| | **Total** | **79** | **208** | **158** | **32** | **18** |

### Regra de contagem e pontos a confirmar

- **Componente** é um nome do catálogo. **Variação** é cada combinação que se pode escolher (polos, NA/NF, entradas, cor).
- **Detectores** — O catálogo lista "NA/NF, 2 fios, 3 fios NPN/PNP" sem dizer como se combinam. Termostato, vacuostato e pressostato foram contados como NA e NF; magnético, capacitivo, indutivo e o receptor da barreira, nas seis combinações originais. A issue 18 acrescenta duas saídas complementares por família.
- **Dispositivo diferencial** — A lista termina em reticências. Foram contados IN e IIIN.
- **Possíveis duplicados** — Contato auxiliar (categorias 7 e 8), controlador de motor de passo (6 e 11), e bobina de contator/relé com a monoestável. Estão contados como o catálogo lista. A bobina de contator/relé usa o mesmo tipo da monoestável, `coil.relay`.

### Situações

| Situação | Significa |
| --- | --- |
| `Implementado` | Existe, simula e tem testes. |
| `Parcial` | Existe sem uma característica da variação, como a cor. |
| `Proposto` | Propriedades propostas aqui; falta implementar. |
| `A definir` | Falta decidir terminais ou comportamento antes de implementar. |
| `Adiado` | Eletrônico, mecânico ou só pneumático. Não entra nas ondas por enquanto. |

## Propriedades

### O que o código guarda hoje

| Propriedade | Onde | Simulação | Esquema |
| --- | --- | --- | --- |
| Chave do tipo | `Component::kind` | escolhe o papel | escolhe o símbolo |
| Papel elétrico | catálogo | decide o comportamento | prefixo do rótulo (G, C, S, K, H) |
| Nomes dos terminais | catálogo | ligações | pontos de fio |
| Posição dos terminais | catálogo | não | por tipo: polos a 2 unidades um do outro, com os de cima em y = −2 e os de baixo em y = 2 |
| Repouso (NA ou NF) | catálogo | sim | desenho do contato |
| Bobina vinculada | `Component::coil` | sim | referência pelo rótulo |
| Cor | `Component::color` | não | preenchimento da carga acesa e sigla sob o rótulo |
| Tipo de condutor | `Wire::conductor` | não | cor do traço e sigla sobre o fio |
| Rótulo, posição, rotação | `Component` | não | sim |

Não há parâmetro elétrico (tensão, corrente). `params`, no [formato v19](formato/aio-v19.schema.json), tem a cor e, na bobina temporizadora, os atrasos `on_ms` e `off_ms`; o fio tem o tipo de condutor. Os dois só marcam o desenho.

### Perfis

O que vale para toda uma família. As tabelas por categoria trazem só o que muda em cada variação.

| Perfil | Simulação | Esquema |
| --- | --- | --- |
| FONTE | quais condutores alimenta, CC ou CA | nomes dos polos ou fases, tensão no rótulo |
| PROTEÇÃO e MANOBRA | estado (fechado, aberto, disparado) e quem o muda | número de polos, numeração dos terminais, ligação mecânica |
| CONTATO | repouso (NA, NF), bobina vinculada, atraso | símbolo, numeração, referência cruzada com a bobina |
| ACIONAMENTO | repouso, se retém ou volta, quem aciona | tipo de atuador desenhado |
| DETECTOR | grandeza detectada (indicada pela pessoa na simulação), NA/NF, 2 ou 3 fios, NPN/PNP | símbolo do princípio, cores dos fios |
| BOBINA e SINALIZAÇÃO | energizada ou não; contatos que comanda | prefixo, cor, referência cruzada dos contatos |
| RELÉ ELETRÔNICO | entradas, saídas, tempo ou contagem | bloco com terminais nomeados |
| MOTOR | alimentação exigida, sentido, velocidade | terminais da placa, forma de ligação |
| POTÊNCIA | carga ou conversão no caminho | valor nominal no rótulo |
| LIGAÇÃO | quais pontos são o mesmo nó | traçado, cor, identificação |

### Bloqueios

O que o programa precisa ganhar antes de cada variação. Uma linha pode ter mais de um.

| Código | O que falta |
| --- | --- |
| `—` | Nada no motor. Falta definição, símbolo, traduções e versão do formato. |
| `T` | Mais de dois terminais. O catálogo lista os terminais de cada tipo com a posição de cada um, e os caminhos acionados juntos. |
| `P` | Papel elétrico novo (comportamento que o motor não tem). |
| `TEMPO` | Tempo na simulação. |
| `AC` | Corrente alternada, fases e mais de uma fonte ou condutor. |
| `C` | Lógica sequencial, contagem ou programa. |
| `M` | Movimento: sentido, velocidade ou posição. |
| `COR` | Parâmetro de componente ou de fio (cor, tipo de condutor). Feito na versão 8 do formato. |
| `BN` | Só ligação ou desenho; precisa de nós com vários terminais ou de vias. |

## Ondas de implementação

Ordem sugerida, do que exige menos ao que exige mais. Cada família nova precisa antes de um circuito de referência e de resultados esperados (PRD).

| Onda | Conteúdo | Resolve |
| ---: | --- | --- |
| 1 | Bateria, sirene, cigarra e resistor (feito). O motor aceita uma carga por caminho: o resistor em série com outra carga encerra a simulação | `—` |
| 2 | Papéis novos (feito): interruptor, cogumelo, proteções com disparo, fim de curso, detectores de 2 fios, emissor fotoelétrico e polos avulsos | `P` |
| 3 | Mais de dois terminais (feito, menos o que está abaixo): polos de dispositivos de manobra e proteção, NA+NF, comutado, polos de contator, bornes e detectores de 3 fios. O contator é uma bobina e polos vinculados pelo rótulo. Relé térmico, cabos multipolares e conectores entraram na versão 9. Os limitadores de sobretensão dependem de PE, e a bobina biestável depende da memória da sessão | `T` |
| 4 | Parâmetros (feito): cor do sinalizador e tipo de condutor do fio. O motor não usa nenhum dos dois | `COR` |
| 5 | Tempo: contatos temporizados (feito) | `TEMPO` |
| 6 | Contagem: contador de pulsos (feito) | `C` |
| 7 | Corrente alternada: fontes, tomada, PE, curtos e limitadores de sobretensão (feito); motores monofásico, trifásico e estrela-triângulo (feito); transformador, autotransformador e resistor trifásico (feito); motores de corrente contínua e freio (feito); motores de duas velocidades, Dahlander, rotor bobinado e trifásico como monofásico (feito); motores de passo, sem controlador (feito) | `AC, M` |

## Componentes por categoria

Cada ID é estável: não renumerar. Variação nova entra no fim da tabela da categoria.

### 1. Alimentações

Perfil: FONTE.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C01-01 | Alimentação | L | `source.ac.l` | L | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-02 | Alimentação | N | `source.ac.n` | N | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-03 | Alimentação | PE | `source.ac.pe` | PE | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-04 | Alimentação | L+N | `source.ac.ln` | L, N | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-05 | Alimentação | L+N+PE | `source.ac.lnpe` | L, N, PE | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-06 | Alimentação | L1+L2+L3 | `source.ac.3l` | L1, L2, L3 | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-07 | Alimentação | L1+L2+L3+PE | `source.ac.3lpe` | L1, L2, L3, PE | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-08 | Alimentação | L1+L2+L3+N | `source.ac.3ln` | L1, L2, L3, N | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-09 | Alimentação | L1+L2+L3+N+PE | `source.ac.3lnpe` | L1, L2, L3, N, PE | condutores nomeados pelos terminais; os de mesmo nome, de qualquer fonte, são o mesmo ponto; alimenta uma carga entre dois condutores vivos; terminais sem fio não impedem a simulação; não se mistura com fonte de corrente contínua | terminais em fileira embaixo; prefixo G | — | Implementado |
| C01-10 | Alimentação | + | `source.dc.plus` | + | polo positivo; todos os `+` são o mesmo ponto; não se mistura com fonte de dois polos | 1 terminal, em baixo; prefixo G | P | Implementado |
| C01-11 | Alimentação | − | `source.dc.minus` | - | polo de retorno; todos os `−` são o mesmo ponto; não se mistura com fonte de dois polos | 1 terminal, em baixo; prefixo G | P | Implementado |
| C01-12 | Alimentação | +− | `source.dc2` | +, - | fonte ideal; exatamente uma por circuito, sem polos avulsos | prefixo G | — | Implementado |
| C01-13 | Transformador | Transformador | `supply.transformer` | A1, A2, B1, B2 | isolação: o secundário é uma fonte à parte, alimentada enquanto o primário estiver; a relação fica no rótulo e não entra na simulação | relação no rótulo | AC, T | Implementado |
| C01-14 | Diodo | Diodo | `power.diode` | A, K | conduz num só sentido | orientação do símbolo importa | P | Implementado |
| C01-15 | Retificador | Retificador | `supply.rectifier` | L, N, +, − | saída CC com entrada CA | símbolo de ponte | AC, T | Implementado |
| C01-16 | Fonte de alimentação | I | `supply.psu.1ph` | L, N, +, − | saída CC se houver L e N | tensão de saída no rótulo | AC, T | Implementado |
| C01-17 | Fonte de alimentação | III | `supply.psu.3ph` | L1, L2, L3, +, − | saída CC se houver as três fases | tensão de saída no rótulo | AC, T | Implementado |
| C01-18 | Bateria | Bateria | `source.battery` | +, - | fonte ideal, como `source.dc2`; exatamente uma fonte por circuito, sem polos avulsos | duas células; prefixo G | — | Implementado |
| C01-19 | Tomada | Tomada | `supply.socket` | L, N, PE | repassa cada condutor, sem ligar os terminais entre si | símbolo de tomada; prefixo X | — | Implementado |

### 2. Fusíveis, Seccionadoras

Perfil: PROTEÇÃO e MANOBRA.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C02-01 | Fusível | I | `protection.fuse.i` | 1, 2 | fechado até atuar; atuado, fica aberto até ser acionado de novo | 1 polo(s) | P | Implementado |
| C02-02 | Fusível | II | `protection.fuse.ii` | 1, 2, 3, 4 | fechado até atuar (atuação simulada pela pessoa) | 2 polo(s) | — | Implementado |
| C02-03 | Fusível | III | `protection.fuse.iii` | 1, 2, 3, 4, 5, 6 | fechado até atuar (atuação simulada pela pessoa) | 3 polo(s) | — | Implementado |
| C02-04 | Fusível | IN | `protection.fuse.in` | 1, 2, N1, N2 | fechado até atuar (atuação simulada pela pessoa) | 2 polo(s) | — | Implementado |
| C02-05 | Fusível | IIIN | `protection.fuse.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | fechado até atuar (atuação simulada pela pessoa) | 4 polo(s) | — | Implementado |
| C02-06 | Seccionadora | I | `switch.disconnector.i` | 1, 2 | aberta em repouso; fechada depois de acionada, e mantida | 1 polo(s) | P | Implementado |
| C02-07 | Seccionadora | II | `switch.disconnector.ii` | 1, 2, 3, 4 | aberta ou fechada, mantida | 2 polo(s) | — | Implementado |
| C02-08 | Seccionadora | III | `switch.disconnector.iii` | 1, 2, 3, 4, 5, 6 | aberta ou fechada, mantida | 3 polo(s) | — | Implementado |
| C02-09 | Seccionadora | IN | `switch.disconnector.in` | 1, 2, N1, N2 | aberta ou fechada, mantida | 2 polo(s) | — | Implementado |
| C02-10 | Seccionadora | IIIN | `switch.disconnector.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | aberta ou fechada, mantida | 4 polo(s) | — | Implementado |
| C02-11 | Fusível seccionável | I | `protection.fuse_disconnector.i` | 1, 2 | aberta em repouso; manobra mantida; a pessoa indica a atuação do fusível com Shift, ou por `:tripped` no CLI e `tripped` no MCP, e o rearme a deixa aberta | 1 polo(s) | P | Implementado |
| C02-12 | Fusível seccionável | II | `protection.fuse_disconnector.ii` | 1, 2, 3, 4 | manobra mantida e atuação do fusível | 2 polo(s) | — | Implementado |
| C02-13 | Fusível seccionável | III | `protection.fuse_disconnector.iii` | 1, 2, 3, 4, 5, 6 | manobra mantida e atuação do fusível | 3 polo(s) | — | Implementado |
| C02-14 | Fusível seccionável | IN | `protection.fuse_disconnector.in` | 1, 2, N1, N2 | manobra mantida e atuação do fusível | 2 polo(s) | — | Implementado |
| C02-15 | Fusível seccionável | IIIN | `protection.fuse_disconnector.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | manobra mantida e atuação do fusível | 4 polo(s) | — | Implementado |

### 3. Disjuntores

Perfil: PROTEÇÃO e MANOBRA.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C03-01 | Disjuntor termomagnético | I | `protection.mcb.i` | 1, 2 | desligado em repouso; ligado depois de acionado; a pessoa o dispara com Shift, por `:tripped` no CLI ou `tripped` no MCP, e o rearme o deixa desligado | 1 polo(s); curva e corrente no rótulo | P | Implementado |
| C03-02 | Disjuntor termomagnético | II | `protection.mcb.ii` | 1, 2, 3, 4 | ligado, desligado ou disparado | 2 polo(s); curva e corrente no rótulo | — | Implementado |
| C03-03 | Disjuntor termomagnético | III | `protection.mcb.iii` | 1, 2, 3, 4, 5, 6 | ligado, desligado ou disparado | 3 polo(s); curva e corrente no rótulo | — | Implementado |
| C03-04 | Disjuntor termomagnético | IN | `protection.mcb.in` | 1, 2, N1, N2 | ligado, desligado ou disparado | 2 polo(s); curva e corrente no rótulo | — | Implementado |
| C03-05 | Disjuntor termomagnético | IIIN | `protection.mcb.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | ligado, desligado ou disparado | 4 polo(s); curva e corrente no rótulo | — | Implementado |
| C03-06 | Dispositivo diferencial residual | IN | `protection.rcd.in` | 1, 2, N1, N2 | disparo simulado pela pessoa | sensibilidade no rótulo | — | Implementado |
| C03-07 | Dispositivo diferencial residual | IIIN | `protection.rcd.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | disparo simulado pela pessoa | sensibilidade no rótulo | — | Implementado |
| C03-08 | Relé térmico | Relé térmico | `protection.overload` | 1, 2, 3, 4, 5, 6, 95, 96, 97, 98 | disparo abre 1–2, 3–4, 5–6 e 95–96 e fecha 97–98 | elemento térmico e contatos auxiliares | — | Implementado |
| C03-09 | Disjuntor-motor | I | `protection.motor_breaker.i` | 1, 2 | desligado em repouso; ligado depois de acionado; a pessoa o dispara com Shift, por `:tripped` no CLI ou `tripped` no MCP, e o rearme o deixa desligado | faixa de ajuste no rótulo | P | Implementado |
| C03-10 | Disjuntor-motor | II | `protection.motor_breaker.ii` | 1, 2, 3, 4 | ligado, desligado ou disparado | faixa de ajuste no rótulo | — | Implementado |
| C03-11 | Disjuntor-motor | III | `protection.motor_breaker.iii` | 1, 2, 3, 4, 5, 6 | ligado, desligado ou disparado | faixa de ajuste no rótulo | — | Implementado |
| C03-12 | Disjuntor-motor | IN | `protection.motor_breaker.in` | 1, 2, N1, N2 | ligado, desligado ou disparado | faixa de ajuste no rótulo | — | Implementado |
| C03-13 | Disjuntor-motor | IIIN | `protection.motor_breaker.iiin` | 1, 2, 3, 4, 5, 6, N1, N2 | ligado, desligado ou disparado | faixa de ajuste no rótulo | — | Implementado |
| C03-14 | Limitador de sobretensão | IN | `protection.spd.in` | 1, N, PE | não conduz em condição normal; com a sobretensão indicada (Shift ou `tripped`), leva cada condutor ao PE e a simulação termina em curto com a terra; o acionamento normal desfaz a indicação | ligação ao PE; prefixo F | — | Implementado |
| C03-15 | Limitador de sobretensão | IIIN | `protection.spd.iiin` | 1, 3, 5, N, PE | não conduz em condição normal; com a sobretensão indicada (Shift ou `tripped`), leva cada condutor ao PE e a simulação termina em curto com a terra; o acionamento normal desfaz a indicação | ligação ao PE; prefixo F | — | Implementado |

### 4. Contatores, Interruptores

Perfil: MANOBRA.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C04-01 | Contator | I | `contactor.i` | 1, 2 | a bobina vinculada fecha 1 polo(s) juntos | só os polos; a bobina é `coil.relay`, e o vínculo é pelo rótulo | — | Implementado |
| C04-02 | Contator | II | `contactor.ii` | 1, 2, 3, 4 | a bobina vinculada fecha 2 polo(s) juntos | só os polos; a bobina é `coil.relay`, e o vínculo é pelo rótulo | — | Implementado |
| C04-03 | Contator | III | `contactor.iii` | 1, 2, 3, 4, 5, 6 | a bobina vinculada fecha 3 polo(s) juntos | só os polos; a bobina é `coil.relay`, e o vínculo é pelo rótulo | — | Implementado |
| C04-04 | Contator | IIII | `contactor.iiii` | 1, 2, 3, 4, 5, 6, 7, 8 | a bobina vinculada fecha 4 polo(s) juntos | só os polos; a bobina é `coil.relay`, e o vínculo é pelo rótulo | — | Implementado |
| C04-05 | Interruptor | I | `switch.manual.i` | 1, 2 | posição mantida pela pessoa | 1 polo(s) acoplado(s) | P | Implementado |
| C04-06 | Interruptor | II | `switch.manual.ii` | 1, 2, 3, 4 | posição mantida pela pessoa | 2 polo(s) acoplado(s) | — | Implementado |
| C04-07 | Interruptor | III | `switch.manual.iii` | 1, 2, 3, 4, 5, 6 | posição mantida pela pessoa | 3 polo(s) acoplado(s) | — | Implementado |
| C04-08 | Interruptor | IIII | `switch.manual.iiii` | 1, 2, 3, 4, 5, 6, 7, 8 | posição mantida pela pessoa | 4 polo(s) acoplado(s) | — | Implementado |
| C04-09 | Intertravamento | Intertravamento | `contactor.interlock` | — | impede duas bobinas atuarem juntas | linha tracejada entre dois contatores | P | Adiado |

### 5. Motores

Perfil: MOTOR.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C05-01 | Motor monofásico | Motor monofásico | `motor.ac.1ph` | U1, U2, PE | gira com L e N | M 1~ | T, AC, M | Implementado |
| C05-02 | Motor trifásico | Motor trifásico | `motor.ac.3ph` | U1, V1, W1, PE | gira com três fases; sentido pela ordem | M 3~ | T, AC, M | Implementado |
| C05-03 | Trifásico estrela-triângulo | Trifásico estrela-triângulo | `motor.ac.3ph.star_delta` | U1, V1, W1, U2, V2, W2, PE | estrela ou triângulo conforme as ligações | M 3~ com seis terminais | T, AC, M | Implementado |
| C05-04 | Trifásico como monofásico | Trifásico como monofásico | `motor.ac.3ph.as_1ph` | U1, V1, W1, PE | gira com L, N e capacitor | M 3~ com capacitor | T, AC, M | Implementado |
| C05-05 | Dahlander | Dahlander | `motor.ac.dahlander` | 1U, 1V, 1W, 2U, 2V, 2W, PE | uma de duas velocidades | M 3~ de polos comutáveis | T, AC, M | Implementado |
| C05-06 | Duas velocidades | Duas velocidades | `motor.ac.two_speed` | 1U, 1V, 1W, 2U, 2V, 2W, PE | enrolamentos separados | dois enrolamentos | T, AC, M | Implementado |
| C05-07 | Rotor bobinado | Rotor bobinado | `motor.ac.wound_rotor` | U1, V1, W1, K, L, M, PE | depende do circuito do rotor | M 3~ com anéis | T, AC, M | Implementado |
| C05-08 | CC de ímã permanente | CC de ímã permanente | `motor.dc.pm` | A1, A2 | gira; sentido pela polaridade | M CC | P, M | Implementado |
| C05-09 | CC de excitação independente | CC de excitação independente | `motor.dc.separate` | A1, A2, F1, F2 | exige armadura e campo | M CC com campo | T, M | Implementado |
| C05-10 | De passo unipolar | De passo unipolar | `motor.stepper.unipolar` | A1, A2, AC, B1, B2, BC | cada metade de bobina energizada dá um sentido ao campo; o rotor segue o campo | bobinas com derivação central | T, C, M | Implementado |
| C05-11 | De passo bipolar | De passo bipolar | `motor.stepper.bipolar` | A+, A-, B+, B- | a polaridade de cada bobina dá o sentido do campo; o rotor segue o campo | duas bobinas | T, C, M | Implementado |
| C05-12 | Freio | Freio | `motor.brake` | B1, B2 | liberado quando alimentado | acoplado ao motor | M | Implementado |

### 6. Potência

Perfil: POTÊNCIA.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C06-01 | Resistor | I | `power.resistor.i` | 1, 2 | carga: com corrente quando sozinho entre os polos; em série com outra carga, encerra a simulação | valor no rótulo; prefixo R | — | Parcial |
| C06-02 | Resistor | III | `power.resistor.iii` | U1, U2, V1, V2, W1, W2 | três cargas; em estrela, o ponto comum pode flutuar | três elementos | T, AC | Implementado |
| C06-03 | Autotransformador | III | `power.autotransformer.iii` | L1, L2, L3, T1, T2, T3, 0 | cada entrada segue para a saída de mesmo número; a redução não é simulada e o ponto zero é opcional | derivações | T, AC | Implementado |
| C06-04 | Soft starter | Partida eletrônica | `power.soft_starter` | L1, L2, L3, T1, T2, T3, A1, A2 | conduz enquanto comandado; a rampa não é simulada | bloco com entradas e saídas | T, AC, C | Implementado |
| C06-05 | Controle de partida eletrônica CA | Controle | `control.soft_starter` | a definir | ordens de partida e parada | bloco de comando | T, C | Adiado |
| C06-06 | Controle de inversor eletrônico CA | Controle | `control.inverter` | a definir | ordens de marcha, sentido e velocidade | bloco de comando | T, C | Adiado |
| C06-07 | Variador de velocidade | CA II | `power.drive.ac.ii` | L, N, U, V, W, FWD, REV, COM | velocidade e sentido comandados | entrada monofásica | T, AC, C, M | Implementado |
| C06-08 | Variador de velocidade | CA III | `power.drive.ac.iii` | L1, L2, L3, U, V, W, FWD, REV, COM | velocidade e sentido comandados | entrada trifásica | T, AC, C, M | Implementado |
| C06-09 | Variador de velocidade | CC II | `power.drive.dc.ii` | L, N, A1, A2, FWD, REV, COM | velocidade e sentido comandados | entrada monofásica | T, AC, C, M | Implementado |
| C06-10 | Variador de velocidade | CC III | `power.drive.dc.iii` | L1, L2, L3, A1, A2, FWD, REV, COM | velocidade e sentido comandados | entrada trifásica | T, AC, C, M | Implementado |
| C06-11 | Controle de variador | CA | `control.drive.ac` | a definir | referência de velocidade | bloco de comando | T, C | Adiado |
| C06-12 | Controle de variador | CC | `control.drive.dc` | a definir | referência de velocidade | bloco de comando | T, C | Adiado |
| C06-13 | Controlador de motor de passo | CLK/DIR | `power.stepper_driver.clk_dir` | CLK, DIR, fases | um passo por pulso, sentido por DIR | bloco | T, C | Adiado |
| C06-14 | Controlador de motor de passo | 2 CLK | `power.stepper_driver.dual_clk` | CW, CCW, fases | um passo por pulso em cada sentido | bloco | T, C | Adiado |

### 7. Contatos

Perfil: CONTATO.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C07-01 | Contato | NA | `contact.aux.no` | 1, 2 | aberto em repouso | vínculo com bobina; prefixo C | — | Implementado |
| C07-02 | Contato | NF | `contact.aux.nc` | 1, 2 | fechado em repouso | vínculo com bobina; prefixo C | — | Implementado |
| C07-03 | Contato | NA+NF | `contact.aux.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha | vínculo com bobina; prefixo C | — | Implementado |
| C07-04 | Contato | COM | `contact.aux.co` | 11, 12, 14 | comum passa de 12 para 14 | vínculo com bobina; prefixo C | — | Implementado |
| C07-05 | Temporizado na energização | NA | `contact.timed_on.no` | 1, 2 | aberto em repouso; atrasa ao energizar | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-06 | Temporizado na energização | NF | `contact.timed_on.nc` | 1, 2 | fechado em repouso; atrasa ao energizar | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-07 | Temporizado na energização | NA+NF | `contact.timed_on.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; atrasa ao energizar | símbolo de retardo; tempo na bobina | T | Implementado |
| C07-08 | Temporizado na energização | COM | `contact.timed_on.co` | 11, 12, 14 | comum passa de 12 para 14; atrasa ao energizar | símbolo de retardo; tempo na bobina | T | Implementado |
| C07-09 | Temporizado na desenergização | NA | `contact.timed_off.no` | 1, 2 | aberto em repouso; atrasa ao desenergizar | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-10 | Temporizado na desenergização | NF | `contact.timed_off.nc` | 1, 2 | fechado em repouso; atrasa ao desenergizar | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-11 | Temporizado na desenergização | NA+NF | `contact.timed_off.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; atrasa ao desenergizar | símbolo de retardo; tempo na bobina | T | Implementado |
| C07-12 | Temporizado na desenergização | COM | `contact.timed_off.co` | 11, 12, 14 | comum passa de 12 para 14; atrasa ao desenergizar | símbolo de retardo; tempo na bobina | T | Implementado |
| C07-13 | Temporizado na energização e desenergização | NA | `contact.timed_on_off.no` | 1, 2 | aberto em repouso; atrasa nos dois sentidos | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-14 | Temporizado na energização e desenergização | NF | `contact.timed_on_off.nc` | 1, 2 | fechado em repouso; atrasa nos dois sentidos | símbolo de retardo; tempo na bobina | — | Implementado |
| C07-15 | Temporizado na energização e desenergização | NA+NF | `contact.timed_on_off.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; atrasa nos dois sentidos | símbolo de retardo; tempo na bobina | T | Implementado |
| C07-16 | Temporizado na energização e desenergização | COM | `contact.timed_on_off.co` | 11, 12, 14 | comum passa de 12 para 14; atrasa nos dois sentidos | símbolo de retardo; tempo na bobina | T | Implementado |

### 8. Acionamentos

Perfil: ACIONAMENTO.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C08-01 | Auxiliar | NA | `contact.aux.no` | 1, 2 | aberto em repouso; segue a bobina | mesmo tipo de C07-01 | — | Implementado |
| C08-02 | Auxiliar | NF | `contact.aux.nc` | 1, 2 | fechado em repouso; segue a bobina | mesmo tipo de C07-02 | — | Implementado |
| C08-03 | Auxiliar | NA+NF | `contact.aux.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; segue a bobina | mesmo tipo de C07-03 | — | Implementado |
| C08-04 | Auxiliar | COM | `contact.aux.co` | 11, 12, 14 | comum passa de 12 para 14; segue a bobina | mesmo tipo de C07-04 | — | Implementado |
| C08-05 | Botão pulsador | NA | `button.momentary.no` | 1, 2 | aberto em repouso; muda só enquanto pressionado | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-06 | Botão pulsador | NF | `button.momentary.nc` | 1, 2 | fechado em repouso; muda só enquanto pressionado | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-07 | Botão pulsador | NA+NF | `button.momentary.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; muda só enquanto pressionado | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-08 | Botão pulsador | COM | `button.momentary.co` | 11, 12, 14 | comum passa de 12 para 14; muda só enquanto pressionado | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-09 | Botão cogumelo | NA | `button.mushroom.no` | 1, 2 | aberto em repouso; retém até destravar | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-10 | Botão cogumelo | NF | `button.mushroom.nc` | 1, 2 | fechado em repouso; retém até destravar | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-11 | Botão cogumelo | NA+NF | `button.mushroom.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; retém até destravar | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-12 | Botão cogumelo | COM | `button.mushroom.co` | 11, 12, 14 | comum passa de 12 para 14; retém até destravar | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-13 | Interruptor | NA | `switch.maintained.no` | 1, 2 | aberto em repouso; mantém a última posição | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-14 | Interruptor | NF | `switch.maintained.nc` | 1, 2 | fechado em repouso; mantém a última posição | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-15 | Interruptor | NA+NF | `switch.maintained.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; mantém a última posição | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-16 | Interruptor | COM | `switch.maintained.co` | 11, 12, 14 | comum passa de 12 para 14; mantém a última posição | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-17 | Chave fim de curso | NA | `switch.limit.no` | 1, 2 | aberto em repouso; acionada por movimento (ou pela pessoa) | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-18 | Chave fim de curso | NF | `switch.limit.nc` | 1, 2 | fechado em repouso; acionada por movimento (ou pela pessoa) | atuador próprio no símbolo; prefixo S | P | Implementado |
| C08-19 | Chave fim de curso | NA+NF | `switch.limit.no_nc` | 13, 14, 21, 22 | um par abre quando o outro fecha; acionada por movimento (ou pela pessoa) | atuador próprio no símbolo; prefixo S | — | Implementado |
| C08-20 | Chave fim de curso | COM | `switch.limit.co` | 11, 12, 14 | comum passa de 12 para 14; acionada por movimento (ou pela pessoa) | atuador próprio no símbolo; prefixo S | — | Implementado |

### 9. Detectores

Perfil: DETECTOR.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C09-01 | Termostato | NA | `detector.thermostat.no` | 1, 2 | muda quando a temperatura passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-02 | Termostato | NF | `detector.thermostat.nc` | 1, 2 | muda quando a temperatura passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-03 | Vacuostato | NA | `detector.vacuum.no` | 1, 2 | muda quando o vácuo passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-04 | Vacuostato | NF | `detector.vacuum.nc` | 1, 2 | muda quando o vácuo passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-05 | Pressostato | NA | `detector.pressure.no` | 1, 2 | muda quando a pressão passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-06 | Pressostato | NF | `detector.pressure.nc` | 1, 2 | muda quando a pressão passa do ajuste (indicado pela pessoa) | símbolo com grandeza e ajuste | P | Parcial |
| C09-07 | Detector magnético | 2 fios NA | `detector.magnetic.2w.no` | 1, 2 | detecta ímã; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-08 | Detector magnético | 2 fios NF | `detector.magnetic.2w.nc` | 1, 2 | detecta ímã; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-09 | Detector magnético | 3 fios NPN NA | `detector.magnetic.npn.no` | BN, BK, BU | detecta ímã; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-10 | Detector magnético | 3 fios NPN NF | `detector.magnetic.npn.nc` | BN, BK, BU | detecta ímã; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-11 | Detector magnético | 3 fios PNP NA | `detector.magnetic.pnp.no` | BN, BK, BU | detecta ímã; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-12 | Detector magnético | 3 fios PNP NF | `detector.magnetic.pnp.nc` | BN, BK, BU | detecta ímã; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-13 | Detector capacitivo | 2 fios NA | `detector.capacitive.2w.no` | 1, 2 | detecta material; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-14 | Detector capacitivo | 2 fios NF | `detector.capacitive.2w.nc` | 1, 2 | detecta material; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-15 | Detector capacitivo | 3 fios NPN NA | `detector.capacitive.npn.no` | BN, BK, BU | detecta material; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-16 | Detector capacitivo | 3 fios NPN NF | `detector.capacitive.npn.nc` | BN, BK, BU | detecta material; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-17 | Detector capacitivo | 3 fios PNP NA | `detector.capacitive.pnp.no` | BN, BK, BU | detecta material; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-18 | Detector capacitivo | 3 fios PNP NF | `detector.capacitive.pnp.nc` | BN, BK, BU | detecta material; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-19 | Detector indutivo | 2 fios NA | `detector.inductive.2w.no` | 1, 2 | detecta metal; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-20 | Detector indutivo | 2 fios NF | `detector.inductive.2w.nc` | 1, 2 | detecta metal; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-21 | Detector indutivo | 3 fios NPN NA | `detector.inductive.npn.no` | BN, BK, BU | detecta metal; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-22 | Detector indutivo | 3 fios NPN NF | `detector.inductive.npn.nc` | BN, BK, BU | detecta metal; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-23 | Detector indutivo | 3 fios PNP NA | `detector.inductive.pnp.no` | BN, BK, BU | detecta metal; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-24 | Detector indutivo | 3 fios PNP NF | `detector.inductive.pnp.nc` | BN, BK, BU | detecta metal; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-25 | Barreira fotoelétrica | Emissor | `detector.photo.emitter` | BN, BU | carga: alimentado, emite; o feixe não comanda o receptor, em que a pessoa indica a detecção | par com o receptor não simulado; prefixo B | P | Parcial |
| C09-26 | Barreira fotoelétrica | Receptor 2 fios NA | `detector.photo.2w.no` | 1, 2 | detecta interrupção do feixe; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-27 | Barreira fotoelétrica | Receptor 2 fios NF | `detector.photo.2w.nc` | 1, 2 | detecta interrupção do feixe; em série com a carga | símbolo com princípio de detecção | P | Implementado |
| C09-28 | Barreira fotoelétrica | Receptor 3 fios NPN NA | `detector.photo.npn.no` | BN, BK, BU | detecta interrupção do feixe; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-29 | Barreira fotoelétrica | Receptor 3 fios NPN NF | `detector.photo.npn.nc` | BN, BK, BU | detecta interrupção do feixe; saída comuta o negativo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-30 | Barreira fotoelétrica | Receptor 3 fios PNP NA | `detector.photo.pnp.no` | BN, BK, BU | detecta interrupção do feixe; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-31 | Barreira fotoelétrica | Receptor 3 fios PNP NF | `detector.photo.pnp.nc` | BN, BK, BU | detecta interrupção do feixe; saída comuta o positivo; a alimentação do detector não é simulada | símbolo com princípio de detecção; cores dos fios | — | Parcial |
| C09-32 | Detector magnético | 4 fios NPN NA+NF | `detector.magnetic.npn.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o negativo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-33 | Detector magnético | 4 fios PNP NA+NF | `detector.magnetic.pnp.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o positivo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-34 | Detector capacitivo | 4 fios NPN NA+NF | `detector.capacitive.npn.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o negativo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-35 | Detector capacitivo | 4 fios PNP NA+NF | `detector.capacitive.pnp.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o positivo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-36 | Detector indutivo | 4 fios NPN NA+NF | `detector.inductive.npn.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o negativo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-37 | Detector indutivo | 4 fios PNP NA+NF | `detector.inductive.pnp.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o positivo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-38 | Receptor fotoelétrico | 4 fios NPN NA+NF | `detector.photo.npn.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o negativo; alimentação simbólica | símbolo com duas saídas | — | Parcial |
| C09-39 | Receptor fotoelétrico | 4 fios PNP NA+NF | `detector.photo.pnp.no_nc` | BN, BK, WH, BU | duas saídas complementares comutam o positivo; alimentação simbólica | símbolo com duas saídas | — | Parcial |

### 10. Bobinas, Sinalizações

Perfil: BOBINA e SINALIZAÇÃO.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C10-01 | Bobina de contator/relé | Contator/relé | `coil.relay` | A1, A2 | mesmo comportamento da monoestável | mesmo tipo de C10-02 | — | Implementado |
| C10-02 | Bobina | Monoestável | `coil.relay` | A1, A2 | energizada enquanto alimentada; comanda vários contatos | prefixo K | — | Implementado |
| C10-03 | Bobina | Biestável | `coil.latching` | A1, A2, B1, B2 | guarda o estado; define e apaga | símbolo de retenção | T, P | Implementado |
| C10-04 | Bobina | Eletroválvula | `coil.solenoid` | A1, A2 | atua a válvula pneumática vinculada | prefixo Y; a válvula comandada não faz parte do esquema | P | Implementado |
| C10-05 | Sinalizador | vermelho | `lamp.pilot` com `color` = `red` | X1, X2 | acesa quando alimentada (igual nas três) | preenchimento aceso na cor, com a sigla `RD` sob o rótulo | — | Implementado |
| C10-06 | Sinalizador | verde | `lamp.pilot` com `color` = `green` | X1, X2 | acesa quando alimentada (igual nas três) | preenchimento aceso na cor, com a sigla `GN` sob o rótulo | — | Implementado |
| C10-07 | Sinalizador | âmbar | `lamp.pilot` com `color` = `amber` | X1, X2 | acesa quando alimentada (igual nas três) | preenchimento aceso na cor, com a sigla `AM` sob o rótulo | — | Implementado |
| C10-08 | Sirene | Sirene | `signal.siren` | X1, X2 | toca quando alimentada | buzina; prefixo H | — | Implementado |
| C10-09 | Cigarra | Cigarra | `signal.buzzer` | X1, X2 | toca quando alimentada | meia-lua; prefixo H | — | Implementado |
| C10-10 | Contador de pulsos | Contador | `signal.pulse_counter` | A1, A2, R1, R2 | soma um a cada energização; R1-R2 zera | mostra o valor | C, P | Implementado |

### 11. Relés eletrônicos

Perfil: RELÉ ELETRÔNICO.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C11-01 | Relé de 1 canal | Relé de 1 canal | `relay.channel1` | A1, A2, IN, 11, 12, 14 | saída segue a entrada | bloco com terminais nomeados | T, P | Adiado |
| C11-02 | Temporizador na energização | Temporizador na energização | `relay.timer_on` | A1, A2, 15, 16, 18 | atua após o tempo | bloco com terminais nomeados | T, TEMPO | Adiado |
| C11-03 | Temporizador na desenergização | Temporizador na desenergização | `relay.timer_off` | A1, A2, B1, 15, 16, 18 | solta após o tempo | bloco com terminais nomeados | T, TEMPO | Adiado |
| C11-04 | Temporizador intermitente | Temporizador intermitente | `relay.flasher` | A1, A2, 15, 16, 18 | alterna enquanto alimentado | bloco com terminais nomeados | T, TEMPO | Adiado |
| C11-05 | Pulso na energização | Pulso na energização | `relay.pulse_on` | A1, A2, 15, 16, 18 | um pulso ao energizar | bloco com terminais nomeados | T, TEMPO | Adiado |
| C11-06 | Gerador de pulsos | Gerador de pulsos | `relay.pulse_generator` | A1, A2, 15, 16, 18 | pulsos com tempos ligado e desligado | bloco com terminais nomeados | T, TEMPO | Adiado |
| C11-07 | Programador horário | Programador horário | `relay.time_switch` | A1, A2, 15, 16, 18 | saída por horário simulado | bloco com terminais nomeados | T, TEMPO, C | Adiado |
| C11-08 | Contador crescente-decrescente | Contador crescente-decrescente | `relay.up_down_counter` | A1, A2, U, D, R, 15, 16, 18 | conta e atua no valor ajustado | bloco com terminais nomeados | T, C | Adiado |
| C11-09 | Divisor binário | Divisor binário | `relay.binary_divider` | A1, A2, IN, OUT | troca a saída a cada pulso | bloco com terminais nomeados | T, C | Adiado |
| C11-10 | Decodificador de 7 segmentos | Decodificador de 7 segmentos | `relay.seven_segment_decoder` | BCD (4), a–g | converte BCD em segmentos | bloco com terminais nomeados | T, C | Adiado |
| C11-11 | Controlador de motor de passo | Controlador de motor de passo | `relay.stepper_controller` | a definir | gera a sequência de fases | bloco com terminais nomeados | T, C, M | Adiado |

### 19. Cabos e Conexões

Perfil: LIGAÇÃO.

| ID | Componente | Variação | Chave | Terminais | Simulação | Esquema | Bloqueio | Situação |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| C19-01 | Cabo | Fase | `conductor` = `phase` | duas extremidades | une os pontos; o tipo não muda a simulação | traço na cor do tipo, com a sigla `L` sobre o fio | — | Implementado |
| C19-02 | Cabo | Neutro | `conductor` = `neutral` | duas extremidades | une os pontos; o tipo não muda a simulação | traço na cor do tipo, com a sigla `N` sobre o fio | — | Implementado |
| C19-03 | Cabo | PE | `conductor` = `earth` | duas extremidades | une os pontos; o tipo não muda a simulação | traço na cor do tipo, com a sigla `PE` sobre o fio | — | Implementado |
| C19-04 | Cabo | + | `conductor` = `plus` | duas extremidades | une os pontos; o tipo não muda a simulação | traço na cor do tipo, com a sigla `+` sobre o fio | — | Implementado |
| C19-05 | Cabo | − | `conductor` = `minus` | duas extremidades | une os pontos; o tipo não muda a simulação | traço na cor do tipo, com a sigla `-` sobre o fio | — | Implementado |
| C19-06 | Conexão | Junção | junction (não é tipo) | — | une os fios que chegam | ponto cheio; cruzamento sem junção não liga | — | Implementado |
| C19-07 | Cabo multipolar | Cabo multipolar | `cable.multicore.2` a `.5` | A1/B1 a A5/B5 | cada via é independente | marca de cabo em cada via | — | Implementado |
| C19-08 | Cabo multipolar | Entrada de cabo multipolar | `cable.multicore.entry.2` a `.5` | A1/B1 a A5/B5 | cada via é independente | derivação do cabo | — | Implementado |
| C19-09 | Conector | Entrada | `connector.in.2` a `.5` | A1/B1 a A5/B5 | liga terminais de mesmo número | base de conector | — | Implementado |
| C19-10 | Conector | Saída | `connector.out.2` a `.5` | A1/B1 a A5/B5 | liga terminais de mesmo número | pino de conector | — | Implementado |
| C19-11 | Borne redondo | 2 conexões | `terminal_block.round.2` | 1, 2 | todas as conexões no mesmo nó | número do borne; prefixo X | — | Implementado |
| C19-12 | Borne redondo | 3 conexões | `terminal_block.round.3` | 1, 2, 3 | todas as conexões no mesmo nó | número do borne; prefixo X | — | Implementado |
| C19-13 | Borne redondo | 4 conexões | `terminal_block.round.4` | 1, 2, 3, 4 | todas as conexões no mesmo nó | número do borne; prefixo X | — | Implementado |
| C19-14 | Borne quadrado | pequeno | `terminal_block.square.small` | 1, 2 | une os dois lados | o tamanho é só desenho; número do borne | — | Implementado |
| C19-15 | Borne quadrado | médio | `terminal_block.square.medium` | 1, 2 | une os dois lados | o tamanho é só desenho; número do borne | — | Implementado |
| C19-16 | Borne quadrado | grande | `terminal_block.square.large` | 1, 2 | une os dois lados | o tamanho é só desenho; número do borne | — | Implementado |

## Como manter

Ao implementar um tipo, na mesma mudança:

1. Confirmar terminais e comportamento, e registrar o circuito de referência. Requisito novo entra no PRD com cenário.
2. Definição em `argio-catalog`, com papel novo no motor se for o caso.
3. Símbolo em `argio-desktop/src/symbol.rs` e nome nos três arquivos de `src/i18n/`.
4. Nova versão do formato `.aio`: tipo novo muda o que o arquivo aceita. Atualizar leitor e alvo de `fuzz/`.
5. Testes do comportamento e do cenário.
6. Aqui: situação, chave e terminais da linha, e as contagens da visão geral.

Ao acrescentar um nome em [componentes.md](componentes.md), acrescentar a linha aqui.
