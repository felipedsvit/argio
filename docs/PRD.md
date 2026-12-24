# ArgIO — Requisitos do produto

**Estado** — Proposta para a primeira versão desktop · 16 de dezembro de 2026

**Documentos relacionados** — [Análise inicial](ANALISE_ARGIO.md) · [Catálogo de componentes](componentes.md) · [Modelo de domínio](DDD.md) · [Decisões de arquitetura](ADR.md)

## Objetivo

O ArgIO deve permitir que uma pessoa desenhe um esquema de comando elétrico, acione seus botões e observe a resposta de relés e lâmpadas. Ela deve conseguir salvar o esquema, abri-lo em outro sistema operacional e repetir o mesmo experimento.

Duas características orientam o produto desde a primeira versão: ele é operável por assistentes de IA, por um servidor MCP próprio, e pela linha de comando. As duas usam o mesmo núcleo da janela e produzem os mesmos resultados.

O público inicial proposto inclui estudantes, instrutores e técnicos de automação. Ao acionar um botão, essas pessoas precisam identificar quais dispositivos mudaram de estado. Se o circuito não puder ser simulado, precisam localizar a causa no desenho e saber como corrigi-la.

## Experiência de referência

O primeiro exercício usa uma fonte de dois polos, um botão momentâneo S1, a bobina do relé K1, um contato auxiliar K1.1 e uma lâmpada H1.

1. Criar um projeto e desenhar dois ramos entre os polos da fonte. No primeiro, colocar S1 em série com a bobina K1. No segundo, colocar K1.1 em série com H1.
2. Escolher o tipo normalmente aberto para S1 e K1.1. Associar o contato K1.1 à bobina K1 pelo painel de propriedades.
3. Iniciar a simulação. A bobina começa desenergizada, o contato aberto e a lâmpada apagada.
4. Manter S1 pressionado. A bobina energiza, o contato fecha e a lâmpada acende. Soltar S1 devolve os três elementos ao estado inicial.
5. Parar, salvar e reabrir o projeto. Repetir a sequência e obter os mesmos resultados.

## Escopo da primeira versão

O [catálogo](componentes.md) reúne 19 categorias. O recorte abaixo cobre o exercício de referência e um circuito de selo, no qual o relé continua energizado após soltar o botão de partida.

| Categoria do catálogo | Elementos com simulação proposta | Comportamento observável |
| --- | --- | --- |
| 1 · Alimentações | Uma fonte ideal com polos `+` e `−`, como fonte CC ou bateria, ou polos avulsos `+` e `−` | Define a alimentação e o retorno dos ramos. Os polos avulsos de mesmo sinal são o mesmo ponto da fonte. |
| 7 · Contatos | Auxiliares normalmente abertos (NA) e normalmente fechados (NF) | Mudam de posição conforme a bobina associada. |
| 8 · Acionamentos | Botões momentâneos, interruptores, botões cogumelo, fusíveis, seccionadoras e disjuntores de um polo, fins de curso e detectores de dois fios | O botão muda de posição enquanto pressionado e volta ao repouso quando solto. Os demais ficam na posição até serem acionados de novo. O fusível atua uma vez e só volta ao ser acionado de novo. A pessoa pode disparar o disjuntor e o fusível seccionável, que ficam abertos até serem rearmados. Fim de curso e detector ficam na posição indicada pela pessoa, que representa o movimento ou o que é detectado. |
| 10 · Bobinas e sinalizações | Bobina de relé monoestável, lâmpada piloto, sirene e cigarra | Indicam se cada carga está alimentada. Uma bobina pode comandar vários contatos. |
| 6 · Resistores e 9 · Detectores | Resistor e emissor da barreira fotoelétrica | Também são cargas e indicam se estão alimentados. O emissor não comanda o receptor: a pessoa indica a detecção nele. |
| 19 · Cabos e conexões | Fios e junções explícitas | Formam caminhos e derivações. Um cruzamento sem junção mantém os fios independentes. |

A simulação inicial representa estados lógicos de comando. O modelo admite ramos em paralelo com uma carga por caminho e contatos em série ou em paralelo. Não calcula tensão, corrente, potência ou tempo de atuação.

O editor verifica a estrutura e o estado de repouso antes de iniciar. Um curto ou uma ligação em série que só apareça após um acionamento encerra a simulação no momento em que surgir, com o trecho destacado. O aplicativo não testa antecipadamente todas as combinações de estados.

Bobinas são atualizadas simultaneamente. Um circuito real que se resolveria por corrida entre relés, como um intertravamento cruzado acionado pelo mesmo botão, é informado como sem estado estável.

### Regras de montagem

- **Fonte** — A simulação exige exatamente uma fonte: uma de dois polos, ou polos avulsos com ao menos um `+` e um `−`. Com nenhuma, com polos de um só sinal, com mais de uma fonte de dois polos ou com as duas formas juntas, o esquema pode ser salvo, mas não executado.
- **Terminais obrigatórios** — Os dois polos da fonte, o terminal de cada polo avulso e os dois terminais de cada contato, botão, bobina, lâmpada, sirene, cigarra, resistor e emissor precisam de pelo menos um fio. Uma ponta de fio solta em uma junção gera aviso e não impede a execução.
- **Rótulos** — São únicos no projeto. O editor recusa uma renomeação repetida. Um arquivo com rótulos repetidos pode ser aberto, mas precisa de correção antes da simulação.
- **Tamanho** — Um projeto comporta até 5.000 componentes, 10.000 junções, 20.000 fios, 256 pontos por fio e 100.000 pontos de fio no total. Uma edição que ultrapasse um limite é recusada com explicação.
- **Vínculo de contato** — Um contato ainda sem bobina pode ser salvo e reaberto para edição. Se o arquivo informar um vínculo, ele deve apontar para uma bobina existente. Um vínculo inválido impede a abertura e preserva o projeto atual.

Temporizadores, motores, proteções, eletrônica de potência, lógica programável, Ladder, GRAFCET, CLPs, pneumática, 3D e ferramentas avançadas de desenho ficam para versões futuras. Cada nova família precisará de um circuito de referência e de resultados esperados.

## Requisitos funcionais

| ID | O usuário deve conseguir | Critério de aceite |
| --- | --- | --- |
| RF-01 | Criar, abrir, salvar e salvar como, em arquivos `.aio` | Reabrir preserva os componentes, parâmetros, rótulos, posições, orientações, fios, junções e associações. É possível salvar um esquema ainda incompleto. |
| RF-02 | Montar o esquema em uma área 2D com grade, zoom e deslocamento | Inserir, selecionar, mover, girar e remover símbolos. Os fios acompanham os terminais ao mover ou girar um símbolo. |
| RF-03 | Traçar fios com encaixe nos terminais e criar derivações | Uma junção visível une os fios. Inserir uma junção em um cruzamento divide os dois fios e os une em uma única operação reversível. Mover um segmento sobre outro fio não cria ligação acidental. |
| RF-04 | Configurar componentes e associar contatos a uma bobina | Renomear K1 preserva os vínculos. Remover a bobina deixa os contatos afetados identificados para correção. O painel de propriedades diz de onde vem o desenho do símbolo e se ele já foi conferido com a IEC 60617. Um sinalizador tem cor (vermelho, verde ou âmbar) e um fio tem tipo de condutor (fase, neutro, terra de proteção, positivo ou negativo), escolhidos no painel, na linha de comando e no MCP. A cor e o tipo aparecem também por uma sigla, e a simulação trata as três cores do sinalizador da mesma forma. |
| RF-05 | Desfazer e refazer edições | Desfazer uma remoção restaura o componente, os fios e os vínculos em uma única operação. Um arraste completo ocupa uma etapa no histórico. |
| RF-06 | Verificar o esquema antes de simular | O aplicativo indica a causa e o local de cada erro. Terminais obrigatórios soltos, vínculos ausentes, elementos elétricos sem modelo, fonte ausente ou repetida e rótulos repetidos impedem a execução. |
| RF-07 | Iniciar, interagir e parar | Durante a execução, os botões respondem ao usuário e a edição estrutural fica bloqueada. Shift+clique trava um botão pressionado até um novo clique, o que permite manter vários acionados. Em um disjuntor ou fusível seccionável, Shift+clique o dispara: ele abre e fica disparado até ser acionado de novo, o que o rearma ainda aberto. A linha de comando e o MCP também disparam, em cada evento. Perder o foco da janela ou soltar o ponteiro fora dela libera todos os botões não travados em um único evento. Parar descarta os estados simulados e libera a edição. |
| RF-08 | Interpretar os resultados | O desenho distingue contatos abertos e fechados, bobinas energizadas, lâmpadas acesas, sirenes e cigarras tocando, resistores com corrente, emissores alimentados e proteções disparadas por forma ou texto, além da cor. Em um componente com vários caminhos, como um contator, cada polo mostra o seu. A simulação informa quando não encontra um estado estável. |
| RF-09 | Usar o editor somente com o teclado | Todas as operações de RF-01 a RF-08 têm caminho por teclado, com foco sempre visível. |
| RF-10 | Recuperar trabalho após encerramento inesperado | Ao reiniciar, o aplicativo oferece a cópia de recuperação, inclusive de um projeto nunca salvo. |
| RF-11 | Escolher o idioma da interface pelo teclado ou pelo mouse | A troca é imediata, funciona sem internet e vale nas próximas sessões. O usuário pode voltar a seguir o idioma do sistema. |
| RF-12 | Consultar, verificar, simular e editar projetos pela linha de comando, sem abrir a janela | A saída existe em texto e em JSON. O código de saída distingue sucesso, problema no circuito e falha de uso ou de arquivo. |
| RF-13 | Autorizar um assistente de IA a montar, verificar, simular e salvar esquemas por MCP | O assistente parte de um projeto vazio e chega a um circuito que funciona, corrigindo-o pelos diagnósticos. Só alcança a pasta autorizada, e só grava com permissão. |
| RF-14 | Organizar o desenho automaticamente | Os componentes escolhidos vão para lugares livres, e os fios são retraçados com trechos retos, sem passar sobre símbolos nem sobre fios de outra rede. As ligações não mudam, e o que não foi escolhido fica no lugar. |
| RF-15 | Manter o desenho legível em toda edição | Os fios só têm trechos horizontais e verticais. Nenhum passa sobre um componente nem parece ligado a outra rede. Vale para o mouse, a linha de comando e o assistente. Um componente não pode ser colocado sobre outro. |
| RF-16 | Autorizar um assistente de IA a trabalhar no projeto aberto na janela | Com a permissão da pessoa, cada mudança aparece na hora e entra no mesmo histórico. O assistente não sobrescreve nem interrompe o que ela está fazendo, e pode ser desconectado a qualquer momento. |
| RF-17 | Consultar informações do ArgIO | Ajuda mostra a versão instalada, o sistema, a arquitetura, o formato de distribuição e as licenças no dispositivo. |
| RF-18 | Consultar atualizações estáveis | Verificar manualmente ou, com consentimento, a cada sete dias. Mostrar data do último sucesso, versão, tamanho e novidades. A edição continua disponível sem rede. |
| RF-19 | Instalar uma atualização aprovada | Baixar a pedido, validar origem, compatibilidade e integridade, confirmar e resolver as alterações pendentes antes de entregar ao sistema. |
| RF-20 | Simular o disparo e o rearme do relé térmico | O disparo manual abre os três polos principais e 95–96, fecha 97–98 e persiste até o rearme. Os estados e os comandos estão disponíveis na janela, no CLI e no MCP. |
| RF-21 | Usar cabos multipolares e conectores com vias independentes | Cada via conduz entre seus próprios terminais. O catálogo e a descrição expõem os pares, e a organização automática preserva os fios e as vias. |
| RF-22 | Simular contatos temporizados pelo tempo da bobina | Um contato temporizado muda depois do atraso que a bobina define, para energizar, desenergizar ou os dois, e o tempo só passa quando a pessoa ou o assistente pede. O mesmo pedido dá o mesmo resultado na janela, no CLI e no MCP. |
| RF-23 | Contar pulsos | O contador soma um a cada energização da entrada de contagem, nunca por mantê-la energizada, e zera pela entrada de zerar, que vence a contagem. Cada simulação começa em zero, e o valor aparece no desenho, nas ferramentas e no leitor de tela. |
| RF-24 | Guardar o estado numa bobina biestável | A bobina liga por um par de terminais, desliga por outro e guarda o estado entre os dois. Se os dois pares forem energizados juntos, vence o desligamento, e os contatos vinculados seguem a bobina. |
| RF-25 | Alimentar o esquema por corrente alternada simbólica | Fontes com condutores nomeados (`L`, `N`, `PE`, `L1`, `L2`, `L3`) alimentam uma carga ligada entre dois condutores vivos distintos, sem forma de onda. Condutores de mesmo nome são o mesmo ponto, e um condutor sem fio não impede a simulação. |
| RF-26 | Diagnosticar o condutor de proteção e os curtos de corrente alternada | O PE nunca alimenta uma carga, e uma carga ligada a ele é avisada. Dois condutores vivos juntos são curto, e um condutor ligado ao PE é curto com a terra, cada um com a causa. Fontes de corrente contínua e alternada no mesmo esquema são recusadas. |
| RF-27 | Usar tomada e limitador de sobretensão | A tomada repassa os condutores. O limitador de sobretensão não conduz em condição normal e, quando a pessoa indica a sobretensão, leva os condutores ao PE e encerra a simulação como curto com a terra. |
| RF-28 | Girar um motor pela ordem das fases | Um motor trifásico alimentado gira à direita ou à esquerda conforme a ordem dos condutores em `U1`, `V1` e `W1`: a ordem e suas rotações cíclicas (`L1`, `L2`, `L3`) giram para um lado, e a ordem trocada, para o outro. O motor monofásico gira entre dois condutores vivos. O de seis terminais gira em estrela ou em triângulo conforme as ligações. O estado aparece no desenho, nas ferramentas e no leitor de tela. |
| RF-29 | Avisar o motor alimentado que não gira como devia | Falta de fase, fases repetidas e enrolamentos que nem a estrela nem o triângulo fecham deixam o motor parado, e um motor sem o PE ligado à terra da alimentação gira com aviso. Cada caso tem o defeito citado, e as duas contatoras de reversão fechadas juntas encerram a simulação como curto entre fases. |
| RF-30 | Alimentar um circuito pelo secundário de um transformador | O secundário é uma fonte à parte, isolada da que alimenta o primário, e só existe enquanto o primário estiver alimentado. Uma carga só é alimentada entre dois condutores do mesmo sistema. Dois transformadores em cascata funcionam, e ligar o secundário à alimentação ou ao PE é curto. |
| RF-31 | Usar o autotransformador e o resistor trifásico | O autotransformador repassa cada entrada à saída de mesmo número e aceita o ponto zero sem fio. O resistor trifásico conduz por elemento, em triângulo, em estrela ou entre fase e neutro, e a estrela com o ponto comum flutuando não é série. |
| RF-32 | Girar um motor de corrente contínua pela polaridade | O motor de ímã permanente gira à direita com `A1` no positivo e à esquerda no negativo. O de excitação independente só gira com a armadura e o campo alimentados, e inverter só um dos dois inverte o sentido. Armadura sem campo deixa o motor parado com o defeito apontado. Um motor de corrente contínua não se mistura com corrente alternada. |
| RF-33 | Liberar o freio de motor | O freio é uma carga que, alimentada, está liberado, e sem alimentação está freado. O estado aparece no desenho, nas ferramentas e no leitor de tela. |
| RF-34 | Escolher a velocidade de um motor de duas velocidades | Em um motor de enrolamentos separados, a baixa velocidade vem de `1U`, `1V`, `1W` e a alta de `2U`, `2V`, `2W`, com o sentido pela ordem das fases. Os dois enrolamentos alimentados juntos deixam o motor parado com defeito. No Dahlander, a alta exige o outro enrolamento ligado entre si. A velocidade aparece no relatório, no desenho e no leitor de tela. |
| RF-35 | Fechar o rotor de um motor de rotor bobinado | O motor gira com o estator alimentado e o rotor fechado, em velocidade alta com o rotor em curto e baixa com ele fechado por resistores. Rotor aberto deixa o motor parado com defeito, e um terminal do rotor em condutor vivo é defeito dos enrolamentos. |
| RF-36 | Ligar um trifásico como monofásico | O motor trifásico ligado a dois condutores, com `W1` em um deles, gira com o capacitor interno, e `W1` em um ou outro condutor escolhe o sentido. `W1` em outro lugar deixa o motor parado com defeito. |
| RF-37 | Mover um motor de passo bipolar pelas bobinas | O motor de passo bipolar tem duas bobinas, e a polaridade em cada uma dá o sentido do campo. A cada estado estável, o rotor acompanha a direção do campo pelo caminho mais curto, e a posição, em meios-passos, aparece no relatório, no desenho e no leitor de tela. Um campo que inverte de uma vez não move o rotor. |
| RF-38 | Mover um motor de passo unipolar pelas metades das bobinas | No unipolar, cada metade energizada dá um sentido ao campo da sua bobina, e as duas metades juntas se anulam. O resto segue o bipolar. |
| RF-39 | Manter o motor de passo como carga de corrente contínua | Os motores de passo não se misturam com corrente alternada, e uma bobina em série com outra carga é carga em série. |
| RF-40 | Numerar os terminais de um componente | Cada terminal pode mostrar um número de 1 a 8 caracteres escolhido pela pessoa, editável no painel de propriedades e nas ferramentas, e visível no esquema. O número só muda o que é mostrado: fios, ferramentas e simulação seguem o nome do catálogo. |
| RF-41 | Trocar um componente por uma variação do mesmo tipo | O painel de propriedades e as ferramentas trocam um contato, botão, sensor ou dispositivo multipolar por uma variação dele, como NA por NF, NPN por PNP ou 1 por 3 polos, mantendo posição, rótulo, vínculo com a bobina e os fios dos terminais que existem nos dois tipos. O fio de um terminal que some é desligado, na mesma etapa, e desfazer o devolve. |
| RF-42 | Esconder o desenho por camada | A janela esconde e mostra, por camada, os fios de cada tipo de condutor e os componentes de cada cor, sem mudar o projeto nem a simulação. O que está escondido não responde ao mouse, segue alcançável pelo teclado e é anunciado como oculto, e a barra de estado diz quantas camadas estão escondidas. |
| RF-43 | Detector com saídas complementares | Detectores NPN e PNP de quatro fios comutam as saídas NA e NF juntas. |
| RF-44 | Faixa de componentes e linha de comando | Os menus dão acesso às ações. A primeira aba da faixa é a de opções (RF-51), e as cinco seguintes dão acesso a todos os tipos do catálogo, em grupos. A janela agrupa propriedades, aceita edições pela linha de comando e mostra coordenadas e grade. |
| RF-45 | Abas de projeto | Editar, salvar, recuperar e simular projetos independentes na mesma janela. |
| RF-46 | Valores de exibição | Guardar e editar valores e observações do esquema sem alterar o comportamento elétrico. |
| RF-47 | Símbolos alinhados aos fios | Cada terminal fica na ponta de um traço do símbolo, na grade. O detector de três fios tem o positivo em cima, o negativo embaixo e a saída à direita. Projetos anteriores abrem com as mesmas ligações. |
| RF-48 | Biblioteca, painéis e escala | Procurar um tipo pelo nome, sem acentos, e inseri-lo com um clique, arrastando ou pelo teclado. Abrir e fechar o painel lateral e a linha de comando, que flutua centrada no pé do desenho. O desenho vai até a barra de estado. O painel lateral tem as propriedades, a biblioteca e o histórico, com as pendências, as respostas e as recusas. Ampliar, reduzir e enquadrar o desenho pela barra de estado. |
| RF-49 | Conversores, diodo e eletroválvula | Retificador, fontes de alimentação mono e trifásica, partida eletrônica e variadores CA e CC alimentam o que vem depois deles enquanto a entrada e o comando existirem. O variador inverte o sentido pelo comando. O diodo conduz em um só sentido, em corrente contínua. |
| RF-50 | Imprimir e exportar PDF | Gravar o desenho inteiro em uma folha A4 ou A3 deitada, em vetores, com moldura, nome do projeto e versão, e entregá-la ao leitor de PDF do sistema para imprimir. |
| RF-51 | Aba de opções | Uma aba da faixa reúne o que se faz com o desenho: selecionar, mover de um ponto a outro, girar, remover, desfazer, refazer, ampliar, reduzir, voltar a 100%, enquadrar, ampliar uma área ou a seleção, mover a vista, simular, avançar o tempo, organizar, exibir, exportar e imprimir. O que não vale no momento fica desabilitado. |
| RF-52 | Comando, sinalização e sensores complementares | Alimentação + −, terra e transformador trifásico; parada de emergência, seletor de 2 e de 3 posições e fim de curso de alavanca; relé de impulsos, relé com contato, indicador, lâmpada intermitente, campainha, buzina, blocos retificadores e controladores CA e CC; fotoelétrico reflex, barreira em um componente e sensor de proximidade. |
| RF-53 | Giro dos motores na tela | Na simulação, um motor girando mostra um anel de setas que roda no sentido dele, horário ou anti-horário, e inverte junto. O motor estrela-triângulo mostra `Y` ou `Δ` no símbolo, conforme a ligação. |
| RF-54 | Faixa no padrão clássico | Cada grupo da faixa tem de um a três botões grandes, colunas de três miniaturas com o nome resumido ao lado e um menu com os demais. Quando a largura não basta, os grupos encolhem da direita para a esquerda, até virar um só botão. Nenhum item deixa de ser alcançável, e a miniatura mantém o nome inteiro na dica e no leitor de tela. |
| RF-55 | Carimbo e zonas da folha | A folha impressa tem moldura com zonas, de `A` a `H` na horizontal e de `1` a `6` na vertical, e um carimbo embaixo com título, cliente, número do desenho, projetista, responsável técnico, quem aprovou, data, revisão, escala, formato e folha. A pessoa preenche os campos na janela, e eles são gravados no projeto. |

## Linha de comando e assistentes de IA

A [ADR-014](ADR.md#adr-014--linha-de-comando-e-servidor-mcp) define os comandos, as ferramentas e os limites de acesso, e a [ADR-015](ADR.md#adr-015--assistente-no-projeto-aberto-na-janela), o uso do projeto aberto na janela. As regras abaixo valem para todas as formas de uso.

- **Mesmas regras** — Uma edição recusada na janela também é recusada aqui, pelo mesmo motivo. Um arquivo alterado por outro programa não é sobrescrito sem confirmação.
- **Referência por rótulo** — Componentes podem ser indicados pelo rótulo, como `K1`, ou pelo identificador. Um rótulo repetido é recusado com a lista de candidatos.
- **Diagnóstico que permite corrigir** — Cada problema traz um código estável, os elementos envolvidos e seus rótulos. O código não muda com o idioma.
- **Evento completo** — Um acionamento informa todos os botões pressionados naquele momento. Soltar dois botões juntos é diferente de soltá-los em sequência, como mostra o CA-17.
- **Edição em lote** — Um conjunto de operações é aplicado por inteiro ou não muda nada.
- **Arquivos ou janela** — O assistente trabalha nos arquivos de uma pasta autorizada ou no projeto aberto na janela. Na janela, a pessoa permite cada conexão, vê quem está conectado e pode encerrá-la.
- **Sem internet** — O ArgIO não abre conexão nem porta de rede. O conteúdo do projeto é entregue ao assistente que o usuário configurou, que pode enviá-lo ao próprio provedor.

## Internacionalização (i18n)

A primeira versão oferece **Português (Brasil)** (`pt-BR`), **Español** (`es`) e **English** (`en`). Os três idiomas acompanham todos os pacotes do ArgIO.

- **Primeira abertura** — Seguir o idioma do sistema. Usar português do Brasil para as variantes de português, espanhol para as de espanhol e inglês para as de inglês. Se o sistema indicar outro idioma ou não informar uma preferência, usar inglês.
- **Preferências** — Em *Preferências → Idioma*, apresentar a opção *Seguir o sistema* e listar cada idioma pelo nome no próprio idioma. A escolha manual vale para todos os projetos daquele usuário.
- **Cobertura** — Traduzir menus, ferramentas, dicas, catálogo de componentes, propriedades, estados da simulação, avisos, diagnósticos, recuperação e nomes acessíveis definidos pelo ArgIO. Diálogos nativos do sistema seguem o idioma do sistema operacional.
- **Tradução ausente** — Exibir em inglês apenas a mensagem que faltar. Manter o restante da interface no idioma escolhido, conforme a [ADR-007](ADR.md#adr-007--internacionalização-da-interface-i18n).
- **Continuidade** — Trocar o idioma preserva a seleção, o histórico de edição e a sessão de simulação. O projeto mantém os textos digitados pelo usuário, os identificadores, os valores e os vínculos. A troca por si só não marca o projeto como alterado.
- **Legibilidade** — Em cada idioma, os comandos devem continuar acessíveis pelo teclado e os textos devem permanecer legíveis com escala de 200%. Os atalhos mantêm as mesmas ações.

## Acessibilidade, desempenho e salvamento automático

Os valores abaixo são propostas para a primeira versão.

### Teclado e acessibilidade

| Ação | Atalho (`Cmd` no lugar de `Ctrl` no macOS) |
| --- | --- |
| Novo, abrir, salvar, salvar como | `Ctrl+N`, `Ctrl+O`, `Ctrl+S`, `Ctrl+Shift+S` |
| Desfazer, refazer | `Ctrl+Z`, `Ctrl+Shift+Z` |
| Alternar entre painéis e área de desenho | `F6`, `Shift+F6` |
| Percorrer componentes e terminais | `Tab`, `Shift+Tab` |
| Mover a seleção; girar; remover | Setas; `R`; `Delete` |
| Mover a seleção de um ponto a outro | `M`, e `Enter` em cada ponto |
| Abrir o catálogo para inserir | `Insert` ou `A` |
| Iniciar um fio no terminal em foco; concluir; cancelar | `W`; `Enter`; `Esc` |
| Iniciar e parar a simulação | `F5`, `Shift+F5` |
| Pressionar botão em foco; travar ou destravar | Segurar `Espaço`; `Shift+Espaço` |
| Ligar ou desligar o cursor de grade; movê-lo | `C`; setas |
| Selecionar o que está sob o cursor; somar à seleção | `Enter`; `Shift+Enter` |
| Inserir junção no cursor | `J` |
| Ampliar e reduzir o desenho | `+`, `-` |

Atalhos de um único caractere só funcionam com o foco na área de desenho.

- Contraste mínimo de 4,5:1 para texto e 3:1 para símbolos e indicador de foco, tomando a WCAG 2.2 nível AA como referência.
- Interface utilizável com escala de 200%.
- Painéis, menus e diagnósticos expostos a leitores de tela. A navegação do desenho por leitor de tela usa nós AccessKit criados pelo aplicativo sobre o `egui` ([ADR-010](ADR.md#adr-010--interface-com-egui-0381)) e é validada no protótipo.
- Cada componente e cada terminal do desenho tem um nome, o estado e a que está ligado, no idioma escolhido. O leitor de tela pode focá-los e acioná-los, com as regras do teclado.
- Mudanças de estado na simulação, recusas e pedidos de um assistente são falados uma vez, sem que a pessoa precise procurá-los.

### Desempenho

Medir em um computador com 4 núcleos, 8 GB de RAM e vídeo integrado, com um projeto de 500 componentes e 1.000 fios.

| Operação | Limite |
| --- | --- |
| Iniciar o aplicativo | 3 s |
| Abrir ou salvar o projeto | 1 s |
| Quadro ao arrastar, ampliar ou deslocar (percentil 95) | 33 ms |
| Resposta a um acionamento na simulação | 100 ms |

Medido em 17/12/2026, com a versão otimizada, em Debian 13, com Intel i7-8550U (4 núcleos), 15 GB de RAM e vídeo integrado Intel UHD 620. A máquina é mais forte que a definida acima, então o CA-13 está medido, mas não aprovado. O [guia de ferramentas](FERRAMENTAS.md#desempenho) diz como repetir.

| Operação | Medido | Limite |
| --- | --- | --- |
| Iniciar o aplicativo, até o primeiro quadro | mediana 0,19 s, máximo 0,53 s em 20 vezes | 3 s |
| Abrir o projeto | 4,3 ms | 1 s |
| Salvar o projeto, com a confirmação do disco | 12 ms | 1 s |
| Quadro ao arrastar um componente (percentil 95) | 19 ms | 33 ms |
| Quadro ao arrastar o desenho inteiro (percentil 95) | 18 ms | 33 ms |
| Quadro ao deslocar (percentil 95) | 11 ms | 33 ms |
| Quadro ao ampliar e reduzir (percentil 95) | 11 ms | 33 ms |
| Acionar um botão, até o quadro com o resultado (percentil 95) | 5 ms | 100 ms |

Fora da tabela: soltar os 500 componentes de uma só vez para a janela por 0,3 s, enquanto os fios são conferidos.

### Salvamento automático

- Havendo alterações ainda não copiadas, gravar a cada 60 segundos uma cópia de recuperação no diretório de dados do aplicativo, com a gravação atômica da [ADR-005](ADR.md). O arquivo do usuário só muda quando ele salva.
- A gravação não interrompe a edição.
- Apagar a cópia após salvar com sucesso ou descartar explicitamente as alterações.
- Ao iniciar, oferecer recuperar ou descartar. Uma cópia inválida é informada e não impede a abertura do aplicativo.

## Qualidade e distribuição

- **Reprodutibilidade** — O mesmo projeto com a mesma sequência de ações produz os mesmos estados em todas as plataformas. A velocidade de desenho da tela não altera o resultado.
- **Integridade** — Se a abertura falhar, o projeto atual permanece acessível. Uma falha ao salvar preserva o último arquivo válido. O aplicativo avisa sobre alterações pendentes antes de descartar o trabalho.
- **Operação local** — A edição, a simulação e a gravação de projetos devem funcionar sem conexão à internet.
- **Origem verificável** — Cada entrega permite conferir, sem conta nem serviço externo, que os pacotes foram aprovados pelo projeto e pertencem à versão anunciada, conforme a [ADR-012](ADR.md#adr-012--assinatura-e-publicação-dos-pacotes).

| Sistema | Entregas solicitadas | Verificação por entrega |
| --- | --- | --- |
| Windows | `.zip` e `.msi` | Extrair o ZIP ou instalar o MSI, iniciar e executar o exercício de referência. |
| Linux | `.rpm`, `.deb` e `.AppImage` | Instalar o pacote na distribuição correspondente ou iniciar o AppImage e executar o exercício. |
| macOS | Apple Silicon e Universal | Executar a edição Apple Silicon em ARM64 e a Universal em ARM64 e x86_64. Repetir o exercício em cada caso. |

## Cenários de aceite

| ID | Ação | Resultado esperado |
| --- | --- | --- |
| CA-01 | Executar o exercício de referência e trocar K1.1 de NA para NF entre execuções. | Com NA, H1 acende ao pressionar S1. Com NF, H1 inicia acesa, apaga ao pressionar e reacende ao soltar. |
| CA-02 | Adicionar um contato NA K1.2 em paralelo com S1 e um botão de parada NF em série com o conjunto, no ramo da bobina. | Após pressionar e soltar S1, H1 permanece acesa. Pressionar e soltar a parada mantém H1 apagada até uma nova partida. |
| CA-03 | Cruzar dois fios independentes, inserir uma junção e desfazer. | As redes permanecem separadas no cruzamento, unem-se com a junção e voltam a se separar ao desfazer. |
| CA-04 | Remover a bobina K1, tentar simular e desfazer a remoção. | O diagnóstico identifica os contatos sem bobina. Desfazer recupera as associações e permite repetir o exercício. |
| CA-05 | Usar um contato NF de K1 em série com a própria bobina como único comando. | O aplicativo identifica a oscilação, encerra o cálculo e permite corrigir o circuito. O selo válido de CA-02 continua funcionando. |
| CA-06 | Salvar o circuito de selo, abri-lo em outro sistema e repetir CA-02. Tentar abrir depois um arquivo corrompido. | O circuito reaberto começa em repouso e responde da mesma forma. O erro de leitura mantém o projeto aberto intacto. |
| CA-07 | Tentar simular uma ligação direta entre os polos da fonte ou duas cargas em série. | O aplicativo distingue o conflito entre polos da configuração fora do modelo e destaca o trecho afetado. |
| CA-08 | Montar um curto e, em outro projeto, uma ligação em série que só se formem ao pressionar um botão. Iniciar e pressionar. | A simulação inicia, encerra no acionamento, destaca o trecho e libera a edição. |
| CA-09 | Travar um botão com Shift+clique e pressionar outro. Depois, pressionar um botão sem travar e tirar o foco da janela. | Os dois ficam acionados juntos. Ao perder o foco, só o botão não travado é liberado. |
| CA-10 | Com duas bobinas, cada uma em série com o contato NF da outra, acionar ambas pelo mesmo botão. | O aplicativo informa que não há estado estável e cita a possibilidade de corrida entre relés. |
| CA-11 | Sem usar o mouse, montar, simular e salvar o exercício de referência. | Todas as etapas são concluídas, com foco visível. |
| CA-12 | Alterar um projeto, esperar 60 segundos, encerrar o processo à força e reiniciar. | A cópia de recuperação é oferecida com as alterações. O arquivo salvo antes permanece igual. |
| CA-13 | Executar as medições de desempenho no projeto de referência. | Todos os limites são atendidos. |
| CA-14 | Sem internet, testar a primeira abertura com o sistema em `pt-PT`, `es-MX`, `en-US` e `fr-FR`. Escolher outro idioma pelo teclado, reiniciar e voltar a seguir o sistema. | Os idiomas iniciais são, respectivamente, `pt-BR`, `es`, `en` e `en`. A escolha manual é imediata, persiste na reinicialização e pode ser revertida. |
| CA-15 | Abrir o [circuito de selo](exemplos/selo.aio), acionar e soltar S1, trocar o idioma e depois pressionar S0. | H1 permanece acesa durante a troca e apaga com S0. Os rótulos e vínculos permanecem intactos. Ao parar, o arquivo continua sem alterações pendentes e o histórico permanece igual. |
| CA-16 | Repetir CA-04 com escala de 200% e alternar entre os três idiomas com o diagnóstico visível. Em uma execução de teste, omitir a tradução em espanhol desse diagnóstico. | A mensagem e o nome acessível mudam de idioma e identificam os mesmos contatos. O texto fica legível. No teste de falha, apenas o diagnóstico aparece em inglês, sem expor chaves internas. |
| CA-17 | No circuito de selo, manter S1 pressionado, pressionar também S0 e tirar o foco da janela, sem travar nenhum botão. | S0 e S1 voltam juntos ao repouso. K1 permanece desenergizada e H1 apagada até uma nova partida, independentemente da ordem dos componentes. |
| CA-18 | Em cópias do circuito de selo, remover o campo `coil` de K1.2, apontá-lo para a lâmpada `h1` ou indicar um ID inexistente. | A primeira cópia abre e pode ser salva, mas a simulação exige corrigir K1.2. As demais são recusadas na abertura e o documento ativo permanece intacto. |
| CA-19 | Sem mouse, cruzar dois fios, posicionar o cursor no cruzamento e inserir uma junção. Digitar `R`, `A` e `W` no campo de rótulo. | A junção é criada e pode ser desfeita. No campo, as letras são só texto. |
| CA-20 | Atrasar a gravação em teste, salvar e editar antes de ela terminar. | A interface continua respondendo e o projeto permanece com alterações pendentes. |
| CA-21 | Abrir duas instâncias, alterar projetos diferentes, encerrar uma à força e abrir uma terceira. | Só a cópia da instância encerrada é oferecida. A da instância ativa não é alterada. |
| CA-22 | Alterar por fora o arquivo aberto e mandar salvar. | O aplicativo avisa e não sobrescreve sem confirmação. |
| CA-23 | Manter um botão pressionado pelo teclado, clicar nele e soltar o ponteiro. | O botão continua pressionado até soltar a tecla. |
| CA-24 | No circuito de selo, arrastar K1, girá-lo 90° e renomeá-lo para K9. Desfazer três vezes. | Fios e contatos continuam ligados após cada passo. Cada ação ocupa uma etapa, e o documento final é idêntico ao inicial. |
| CA-25 | Ver o circuito de selo em escala de cinza, em repouso e com S1 pressionado. | Contatos abertos e fechados, bobina energizada e lâmpada acesa são distinguíveis por forma ou texto. |
| CA-26 | Tentar simular sem fonte, com duas fontes, com rótulos repetidos e com um terminal solto. | Cada caso tem diagnóstico próprio, que aponta os elementos quando existem. O documento continua editável. |
| CA-27 | Em teste, encerrar a thread de gravação durante um salvamento e salvar de novo. | O aplicativo informa a falha, mantém as alterações pendentes e conclui o segundo salvamento. |
| CA-28 | Gravar e reabrir um projeto no limite de todas as contagens. Tentar excedê-las. Tentar salvar sobre um arquivo somente leitura. | O projeto reabre igual. A edição excedente e a gravação são recusadas sem alterar o documento nem o arquivo. |
| CA-29 | Verificar os pacotes de uma entrega com a chave pública do projeto. Repetir com um pacote alterado, uma lista de hashes alterada, um pacote antigo renomeado para a versão nova e sem a assinatura. | A entrega íntegra é aceita. Os outros quatro casos são recusados. |
| CA-30 | Pela linha de comando, simular o circuito de selo com os eventos S1, nenhum botão e S0, em JSON. Repetir. | Os estados são os do CA-02, o código de saída indica sucesso e as duas saídas são idênticas. |
| CA-31 | Pela linha de comando, verificar o circuito de selo sem K1, simular o curto do CA-08 e abrir um arquivo corrompido. | Os dois primeiros têm o código de saída de problema no circuito, e o terceiro, o de falha. O JSON traz o código do problema e os elementos. Nenhum arquivo muda. |
| CA-32 | Por MCP, partir de um projeto vazio, montar o exercício de referência com um contato sem bobina, simular, corrigir pelo diagnóstico, simular de novo e salvar. Abrir o arquivo na janela. | A primeira simulação é recusada e aponta o contato. A segunda responde como no CA-01, e o arquivo aberto na janela também. |
| CA-33 | Por MCP, abrir um arquivo fora da pasta autorizada, diretamente, com `..` e por link simbólico. Salvar sem permissão de gravação. Enviar um lote de edições com uma operação inválida. | Todos os pedidos são recusados com o motivo. O projeto ativo e os arquivos permanecem iguais. |
| CA-34 | Inserir, sem informar posições, os componentes e as ligações de um circuito com dois relés intertravados. Acrescentar depois um botão ligado a terminais existentes. Desfazer. | O desenho mostra exatamente as ligações pedidas, sem sobreposição. O botão fica perto dos terminais, e nada mais sai do lugar. Cada pedido ocupa uma etapa do histórico. |
| CA-35 | No circuito de selo, levar cada componente a muitos lugares, inclusive sobre fios e junções, e girá-lo. Soltar um componente sobre outro. Ligar dois terminais que têm um componente entre eles. Desfazer. | Nenhum fio fica inclinado, sobre um componente ou sobre outra rede, e as ligações não mudam. A sobreposição é recusada com o motivo, sem alterar o projeto. O fio novo contorna o componente. Cada gesto ocupa uma etapa do histórico. |
| CA-36 | Com um projeto vazio aberto na janela e o assistente permitido, montar por MCP o circuito de selo, acionar S1, soltar, acionar S0 e parar. Na janela, desfazer e refazer. | Cada mudança aparece na janela sem reabrir nada, e os estados são os do CA-02. Um comando de desfazer retira o lote inteiro, e refazer o devolve. |
| CA-37 | Fazer um pedido antes da permissão. Permitir, recusar e desconectar, em execuções separadas. Clicar no lugar do botão no instante em que o pedido aparece. | Nada muda antes da permissão, e o clique em trânsito não a concede. Depois de recusar ou desconectar, os pedidos são recusados com o motivo até a pessoa voltar a aceitar. |
| CA-38 | Com o assistente conectado, mudar o desenho pela janela e enviar uma edição feita sobre a versão anterior. Enviar outra durante um arraste, com um fio começado, com um texto sendo digitado e com um diálogo aberto. Pedir para desfazer uma alteração da pessoa e para parar uma simulação dela. | Todos são recusados com o motivo, sem mudar o projeto nem interromper o gesto. Ler o desenho continua permitido. |
| CA-39 | Pedir para salvar sem a permissão de gravação, com outro caminho, em um projeto nunca salvo, no arquivo do projeto e depois de outro programa alterar esse arquivo. | Só o arquivo do projeto é gravado, e o assistente é informado quando termina. Os demais pedidos são recusados com o motivo, e nenhum arquivo muda. |
| CA-40 | Com um leitor de tela, percorrer o circuito de selo, simular, acionar S1 e S0 pelo leitor e parar. Tentar simular sem K1. Receber o pedido de um assistente. Acionar um terminal com um diálogo aberto. | Componentes e terminais têm nome, estado e ligações no idioma escolhido. Os estados são os do CA-02. Cada mudança, recusa e pedido é falado uma vez. O que está atrás do diálogo não responde. |
| CA-41 | Abrir Ajuda, Sobre e Atualizações nos três idiomas, só com o teclado e com leitor de tela, a 200%. | As informações estão acessíveis, o foco aparece e volta ao fechar. |
| CA-42 | Consultar manualmente com canal ausente, em dia, com nova versão, sem rede e com erro de verificação. | Cada resultado tem mensagem própria. Apenas sucesso atualiza a data. O projeto continua acessível. |
| CA-43 | Simular sete dias, fechamento, reabertura, consulta manual, falhas de conexão e cancelamento da opção semanal. | Nenhum acesso periódico antes de optar. O próximo prazo considera o último sucesso, com tentativas espaçadas após falha transitória. |
| CA-44 | Oferecer versão antiga, prévia, incompatível ou com metadados vencidos. | Nenhuma habilita instalação, inclusive após reiniciar. |
| CA-45 | Adulterar assinatura, comentário, nome, publicador, lista ou pacote. | A instalação é bloqueada antes de executar qualquer arquivo. |
| CA-46 | Cancelar, interromper um download e esgotar o espaço. | A instalação atual continua intacta e o arquivo parcial é descartado. |
| CA-47 | Cancelar a instalação, interromper ou não confirmar o salvamento e editar durante a gravação. | O ArgIO continua aberto e não entrega o pacote ao instalador. |
| CA-48 | Atualizar de uma versão anterior em cada formato, reabrir um .aio existente e repetir o exercício de referência. Simular falha e, em Linux, testar também sem gerenciador de pacotes associado ao tipo de arquivo. | Projeto, preferências e recuperação são preservados. A edição portátil anterior permanece disponível. Sem gerenciador associado, o ArgIO permanece aberto e oferece salvar uma cópia verificada sem substituir arquivos. |
| CA-49 | Trocar chaves, renovar validade e repetir com metadados expirados ou raiz mal assinada. | Só uma cadeia válida permite continuar a consulta. |
| CA-50 | Alimentar com uma bateria, por um botão NA, uma sirene e uma cigarra em paralelo. Pressionar e soltar o botão. | As duas tocam só com o botão pressionado. O estado é distinguível no desenho por forma ou texto, anunciado pelo leitor de tela, e sai em `sounding` na linha de comando e no MCP, separado de `lit`. |
| CA-51 | Montar bateria, interruptor NA e lâmpada. Na simulação, clicar no interruptor e soltar, depois clicar de novo. Repetir com o teclado, com o botão cogumelo, e perder o foco da janela com o interruptor acionado. | O interruptor fica acionado e a lâmpada acesa depois de soltar, e volta ao repouso no segundo acionamento. Perder o foco não o solta. O desenho e o leitor de tela dizem em que posição ele está. Na linha de comando e no assistente, um interruptor listado em um evento está acionado naquele evento. |
| CA-52 | Montar bateria, uma lâmpada e, em cada circuito, um fusível, uma seccionadora, um fusível seccionável, um disjuntor e um disjuntor-motor, todos de um polo. Simular, acionar o dispositivo, perder o foco da janela e acioná-lo de novo. | Com o fusível, a lâmpada começa acesa, apaga ao atuar e acende ao acionar de novo. Com os outros, começa apagada e acende ao acionar. O desenho mostra a posição por forma, o fusível queimado aparece com a linha interrompida, e o leitor de tela diz íntegro, queimado, ligado, desligado, aberto ou fechado. |
| CA-53 | Montar uma fonte, uma lâmpada e, em cada circuito, um interruptor manual, um fim de curso ou um detector de dois fios (termostato, vacuostato, pressostato, magnético, capacitivo, indutivo ou barreira fotoelétrica), NA ou NF. Simular, acionar o dispositivo, perder o foco da janela e acioná-lo de novo. | Os NA começam com a lâmpada apagada e acendem ao acionar. Os NF fazem o inverso. A posição se mantém ao perder o foco e volta ao acionar de novo. O detector acionado aparece como detectado, e o leitor de tela diz detectado ou não detectado. |
| CA-54 | Selecionar a bobina K1 e depois um detector indutivo. | Para K1, o painel mostra "Em revisão", o identificador `coil.relay`, a norma IEC 60617, a referência anterior 07-15-01 e o identificador oficial pendente. Para o detector, mostra "Rascunho, sem referência" e nenhuma referência anterior. |
| CA-55 | Montar dois polos `+` e um `−`, um botão NA com uma lâmpada, um resistor e um emissor fotoelétrico, cada carga em um ramo. Simular e pressionar o botão. Depois, juntar uma fonte de dois polos; tirar o `−`; ligar os polos entre si; e pôr o resistor em série com a lâmpada. | Os dois `+` são o mesmo ponto: o resistor tem corrente e o emissor emite desde a partida, e a lâmpada acende só com o botão. Com a fonte junto, a simulação é recusada com `multiple_sources`; sem o `−`, com `missing_source`. Os polos ligados dão curto, e o resistor em série encerra a simulação como ligação em série. O desenho e o leitor de tela dizem com corrente e emitindo, e a linha de comando e o MCP trazem `conducting` e `emitting`. |
| CA-56 | Montar fonte, lâmpada e um disjuntor, um disjuntor-motor ou um fusível seccionável. Simular, ligar o dispositivo, dispará-lo com Shift+clique ou Shift+Espaço, perder o foco da janela e acioná-lo duas vezes. | Disparado, o dispositivo abre, a lâmpada apaga, e o desenho e o leitor de tela dizem disparado, ou queimado no fusível seccionável. O disparo se mantém ao perder o foco. O primeiro acionamento rearma e o deixa aberto, e o segundo o fecha. Enquanto disparado, o MCP o traz em `tripped`. Pela linha de comando, `Q1:tripped` em um evento o dispara, e o evento seguinte sem ele o rearma ainda aberto. Por MCP, o campo `tripped` de `simulate` e de `press` faz o mesmo. Pedir o disparo de um botão comum é recusado com `cannot_trip`. |
| CA-57 | Montar um botão NA+NF e um comutado, cada um com duas lâmpadas; um contator de três polos vinculado a uma bobina; um disjuntor de dois polos, um fusível com neutro e um borne de três conexões; e detectores de três fios NPN e PNP, NA e NF. Simular e acionar cada um. Organizar tudo automaticamente. | Os caminhos de um componente mudam juntos: o par NF conduz em repouso e o NA, acionado; o comum passa de 12 para 14; os três polos do contator fecham com a bobina; os dois polos do disjuntor ligam e disparam juntos; o fusível atua nos dois polos; as conexões do borne são o mesmo ponto. O NPN comuta o negativo e o PNP, o positivo, e a alimentação do detector não é simulada. O desenho mostra todos os polos, o leitor de tela diz acionado ou em repouso, e a organização automática liga todos os terminais sem cruzar fios nem passar sobre símbolos. A linha de comando e o MCP trazem cada caminho fechado de um componente com vários como `K1.1.1-2`, e os tipos de dois polos continuam com o rótulo só. |
| CA-58 | Inserir três sinalizadores e dar a cada um uma cor, e ligar fios de fase, neutro, terra de proteção, positivo e negativo, pelo painel, pela linha de comando e pelo MCP. Pedir uma cor que o tipo não tem e um condutor que não existe. Dividir um fio com uma junção, organizar tudo, salvar, reabrir e desfazer. | Cada tipo só aceita as cores do catálogo, e um condutor desconhecido é recusado com um código (`unknown_color`, `unknown_conductor`). O fio mantém o tipo ao ser dividido e ao ser retraçado, e o projeto salvo reabre igual. O desenho mostra uma sigla ao lado da cor, e o leitor de tela diz a cor e o condutor. As cores têm contraste nos dois temas, e as três cores de sinalizador acendem do mesmo jeito. A linha de comando e o MCP trazem as cores de cada tipo, a cor de cada componente e os fios com tipo. |
| CA-59 | Alimentar uma lâmpada por cada caminho do relé térmico. Dispará-lo com Shift+clique ou Shift+Espaço, perder o foco e rearmá-lo com um acionamento normal. Repetir pelo CLI e pelo MCP. | Em repouso, conduzem 1–2, 3–4, 5–6 e 95–96. Durante o disparo, conduz apenas 97–98. O desenho e o leitor de tela indicam o disparo, que persiste até o rearme. O CLI e o MCP mostram os caminhos fechados e indicam o relé em `tripped`. |
| CA-60 | Ligar os dois polos de uma fonte a vias diferentes de um cabo multipolar, de uma entrada de cabo e dos dois tipos de conector. Alimentar uma lâmpada através de cada via. Consultar a descrição, girar e organizar os componentes, salvar e reabrir. | A lâmpada recebe alimentação, as vias têm continuidade de ponta a ponta e os polos ficam em redes distintas. Os pares `A1–B1` em diante saem em `internal_connections`. Ligar os dois polos à mesma via causa curto. O desenho conserva os terminais e os fios. |
| CA-62 | Ligar um contador de pulsos a S1 e um zerador a S2. Apertar e soltar S1 três vezes, segurar S1 por 5 s, apertar S1 e S2 juntos, e depois S1 de novo. Reiniciar a simulação. | Cada energização conta uma vez e a contagem segue 1, 2, 3. Segurar não conta de novo, mesmo com o tempo passando. Zerar com a entrada de contar energizada deixa zero, e a próxima energização conta 1. Recomeçar a simulação zera a contagem. O leitor de tela anuncia o valor uma vez por mudança. |
| CA-63 | Ligar uma bobina biestável com S1 e desligá-la com S2, com um contato NA e uma lâmpada vinculados a ela. Apertar S1, soltar e esperar. Apertar S2. Apertar S1 e S2 juntos com a bobina ligada e desligada. Reiniciar a simulação. | A bobina segue ligada depois de soltar S1, e o contato e a lâmpada seguem a bobina. S2 desliga e ela fica desligada. Com os dois pares juntos, desliga, e desligada não liga. Recomeçar a simulação deixa desligada. |
| CA-64 | Alimentar uma lâmpada entre dois condutores vivos de cada fonte de corrente alternada (L e N, L1 e L2, L1 e N, L2 e L3). Usar fontes de um só condutor, duas fontes que repetem um condutor, uma fonte com terminais sem fio, cargas em paralelo em fases diferentes e em série. Ligar uma bobina e seu contato. | Cada lâmpada acende, e fontes que repetem um condutor são o mesmo ponto. Um condutor ou o PE sozinho não alimentam: a simulação é recusada por falta de fonte. Terminal de alimentação sem fio não impede. Cargas em fases diferentes não contam como série, e cargas em série entre dois condutores encerram a simulação por série. Bobina e contato funcionam como em corrente contínua. |
| CA-65 | Ligar uma lâmpada entre L e PE, entre PE e N, e ao lado de uma entre L e N. Ligar L1 a L2, L a N, L ao PE e N ao PE por fios e por botões fechados, e L, N e PE juntos. | A carga ligada ao PE não acende e é avisada com `earth_load`, e a outra segue acesa. Dois condutores vivos juntos encerram a simulação com `short_circuit`, e o botão fechado aparece como causa. Um condutor junto do PE encerra com `earth_short`, que vale mesmo com outros condutores na rede. |
| CA-66 | Alimentar uma lâmpada por uma tomada, ligar o limitador de sobretensão de uma e de três fases e indicar a sobretensão, e misturar uma fonte de corrente contínua com uma de alternada. | A tomada repassa cada condutor e uma carga no PE dela é avisada como na fonte. O limitador não altera o circuito até a sobretensão ser indicada, e então encerra com `earth_short` e o aponta, deixando o projeto editável. A mistura de corrente contínua e alternada é recusada com `mixed_supplies`, com as fontes citadas. |
| CA-67 | Partir um motor trifásico por um contator, invertê-lo com duas contatoras, e ligá-lo com fase faltando, repetida ou sem o PE. | O motor gira à direita com as fases na ordem e à esquerda com duas trocadas, em qualquer rotação cíclica. A segunda contatora inverte o sentido, e as duas juntas encerram com `short_circuit` citando as contatoras. Fase faltando ou repetida deixa o motor parado com `missing_phase` ou `repeated_phase`, o neutro não conta como fase, e a falta do PE ligado ao da alimentação avisa `unearthed` com o motor girando. Um motor monofásico gira entre dois condutores vivos e não entra nas cargas acesas. O aviso `motor_fault` sai uma vez por motor. |
| CA-68 | Ligar um motor de seis terminais em estrela, em triângulo, só com a linha, e com estrela e triângulo juntos. | Em estrela, o motor gira com `star`, e em triângulo, com `delta`, nos dois sentidos conforme a ordem das fases. Só com a linha, sem fechar os enrolamentos, fica parado com `winding`. Estrela e triângulo fechados juntos encerram com `short_circuit`. |
| CA-69 | Alimentar uma lâmpada pelo secundário de um transformador comandado por um botão, ligar uma carga entre o secundário e o neutro da fonte, pôr o secundário em curto, ligá-lo à fonte, ao PE, a outro transformador e à corrente contínua. | O secundário só alimenta enquanto o primário estiver alimentado. A carga entre o secundário e a fonte nunca é alimentada. O secundário em curto por contatos fechados encerra com `short_circuit` citando os contatos, e ligado à fonte, com `short_circuit` sem contatos. Ligado ao PE, encerra com `earth_short`. Dois transformadores em cascata alimentam a carga do último. O primário em série com outra carga encerra com `loads_in_series`. Misturar com corrente contínua é recusado com `mixed_supplies`. |
| CA-70 | Alimentar um motor pelo autotransformador com o ponto zero sem fio, e ligar o resistor trifásico em triângulo, em estrela com o ponto comum flutuando e em série com uma lâmpada. | O motor gira para o lado que a ordem das fases das saídas dá, e o ponto zero sem fio não impede a simulação. Em triângulo, os três elementos conduzem, e em estrela, os que chegam a fases diferentes conduzem e os três juntos quando as três fases chegam. Uma lâmpada em série com um elemento encerra com `loads_in_series`. As ferramentas listam cada elemento conduzindo em `conducting`, como `R1.U1-U2`. |
| CA-71 | Ligar um motor de ímã permanente nos dois sentidos de polaridade, um de excitação independente com armadura sem campo, só com o campo e com os dois, invertendo a armadura e o campo, e um motor de corrente contínua em série com uma lâmpada e em uma alimentação de corrente alternada. | O motor gira à direita com `A1` no positivo e à esquerda no oposto, e para quando o botão solta. O de excitação independente com a armadura sem o campo fica parado com `missing_field`, só com o campo fica parado sem defeito, e com os dois gira. Inverter a armadura ou o campo inverte o sentido, e os dois, não. Em série com uma lâmpada, encerra com `loads_in_series`, e com corrente alternada, é recusado com `mixed_supplies`. O defeito sai como o aviso `motor_fault`. |
| CA-72 | Alimentar um freio de motor por um botão, em corrente contínua e alternada. | O freio está liberado, e aparece em `energized`, só enquanto alimentado. O leitor de tela diz `liberado` e `freado`. |
| CA-73 | Ligar um motor de duas velocidades e um Dahlander em cada enrolamento, com as fases trocadas, com os dois enrolamentos alimentados, com fase faltando ou repetida, e escolher a velocidade por duas contatoras. | A baixa e a alta velocidade seguem o enrolamento alimentado, com o sentido pela ordem das fases. Os dois enrolamentos alimentados dão `both_windings`, sem encerrar a simulação. Fase faltando ou repetida segue o trifásico. No Dahlander, a alta com o outro enrolamento solto dá `winding`. A velocidade sai em `running`. |
| CA-74 | Ligar o rotor bobinado em curto, por resistores trifásicos, aberto e em um condutor vivo. | Em curto, gira em velocidade alta, e por resistores, em baixa. Aberto, fica parado com `rotor_open`, e em condutor vivo, com `winding`. |
| CA-75 | Ligar um trifásico como monofásico entre `L` e `N`, com `W1` em cada um, entre duas fases, com os três condutores e com um só. | `W1` no condutor de `U1` gira à direita, e no de `V1`, à esquerda. Com um condutor só dá `repeated_phase`, e com `W1` em um terceiro condutor, `missing_capacitor`. |
| CA-76 | Ligar um motor de passo bipolar por dois botões comutadores em cada bobina e percorrer a sequência de passos inteiros, meios-passos, a volta, o campo que inverte de uma vez e a ausência de corrente. | A posição sobe dois por passo inteiro e um por meio-passo no sentido da sequência, e desce na volta. O primeiro campo só alinha, o campo oposto não move e a falta de corrente mantém a posição. O giro é o sentido do último passo, e parado quando não houve passo. |
| CA-77 | Ligar um motor de passo unipolar por um botão em cada metade de bobina, percorrer a sequência em onda, apertar as duas metades de uma bobina e soltar tudo. | A posição avança dois por estado no sentido da sequência. As duas metades de uma bobina se anulam, e sem nenhuma metade o rotor fica. A volta pela sequência recua. |
| CA-78 | Ligar um motor de passo a uma alimentação de corrente alternada e uma bobina em série com uma lâmpada. | O primeiro caso é recusado como alimentações misturadas, e o segundo para com cargas em série. |
| CA-79 | Dar o número 13 ao terminal 1 de um botão, desfazer, refazer e devolver ao nome do catálogo. Tentar numerar um terminal que o tipo não tem, e um número de nove caracteres. | O número aparece em `describe` e no esquema, e desfazer e `null` o removem. A simulação não muda. O terminal inexistente é recusado como `unknown_terminal`, e o número longo como `invalid_designation`. |
| CA-80 | Em um esquema ligado, trocar um botão NA pelo NF, um contato NA+NF pelo NF, um sensor NPN pelo PNP e pelo de 2 fios, e um contato com bobina pelo NF. Tentar trocar um botão por um contato, por um tipo inexistente e por ele mesmo. Desfazer cada troca. | Os fios dos terminais que existem nos dois tipos seguem, o rótulo, a posição e a bobina ficam, e a simulação já usa o tipo novo. O fio de um terminal que some é desligado e o resto da rede segue ligado. Os tipos que não são variação são recusados como `not_a_variation`, sem mudar nada. Cada desfazer devolve o desenho anterior. |
| CA-81 | Em um esquema com sinalizadores de cores diferentes e fios positivo e negativo, esconder a cor vermelha e o condutor positivo pelo menu de Preferências. Clicar onde estavam, simular, depois mostrar tudo. Repetir só com o teclado. | Os escondidos saem do desenho e não respondem ao mouse, a barra de estado diz `Camadas ocultas: 2`, o projeto continua igual e sem alterações pendentes, e a simulação acende o sinalizador escondido. Pelo teclado, o componente escondido é alcançado e anunciado como oculto. `Mostrar todas` devolve tudo. |
| CA-82 | Simular as duas saídas dos oito detectores de quatro fios com uma carga em cada saída. Interromper WH e, em outro ensaio, ligar BK ao polo oposto ao comutado. | Só a carga de WH acende em repouso. A detecção acende só a de BK. Soltar restaura o repouso. O fio interrompido é diagnosticado antes de simular e o curto aparece ao detectar. |
| CA-83 | Inserir, ligar, mover, girar e remover pela linha de comando. Tentar comando inválido, desfazer e alternar a grade pelo teclado. Percorrer os menus, a faixa, a biblioteca e os grupos de propriedades nos três idiomas. | Cada edição bem-sucedida ocupa uma etapa no histórico. A recusa é anunciada e mantém o texto. A grade pode sumir, e as coordenadas continuam inteiras. Os controles têm foco visível e nomes acessíveis. |
| CA-84 | Abrir dois projetos, iniciar uma simulação e trocar de aba enquanto a primeira grava. | A gravação, o histórico e o tempo continuam pertencendo ao projeto de origem. |
| CA-85 | Anotar uma fonte e um sensor, desfazer a edição e salvar em formato v20. | O valor com unidade pode ser descrito, reaberto e desfeito. A simulação tem o mesmo resultado. |
| CA-86 | Abrir projetos das versões 19 e 20 com detectores de três e quatro fios, em várias rotações, e simulá-los. | Os fios chegam aos terminais novos por trechos retos, sem mudar as ligações, a posição dos componentes nem o traçado anterior. A simulação responde à detecção. O projeto é gravado na versão atual. |
| CA-87 | Procurar um tipo na biblioteca e arrastá-lo para o desenho. Soltá-lo fora do desenho. Fechar e reabrir o painel lateral e a linha de comando. Ampliar, voltar a 100% e enquadrar. Iniciar e parar a simulação, escrever um comando que não existe e escolher um componente. | O tipo é inserido no ponto da grade em que foi solto, e fora do desenho nada muda. Cada painel volta com o mesmo conteúdo. A escala mostrada acompanha o desenho, que fica inteiro à vista ao enquadrar, fora de baixo da linha de comando. O histórico aparece ao iniciar a simulação e ao responder o comando, e as propriedades voltam ao parar e ao escolher no desenho. Sem pendências, a barra de estado diz isso. |
| CA-88 | Alimentar uma lâmpada, um relé e dois motores CC por retificador e por fontes mono e trifásica. Tirar uma fase, pôr a saída em curto e no PE, ligar um motor à corrente errada e juntar uma bateria ao esquema. | A saída só existe com a entrada alimentada, é isolada da rede e dá a polaridade aos motores. Sem as três fases, a fonte trifásica não tem saída. O curto e a ligação ao PE encerram. O motor na corrente errada não gira e avisa `wrong_current`. A bateria é recusada como `mixed_supplies`. |
| CA-89 | Comandar um motor por partida eletrônica, com e sem contator de desvio, e por variadores CA e CC, para a frente, no sentido contrário e com os dois comandos. Ligar a saída do variador à rede, e fazer um variador desligar o próprio comando. | O motor gira enquanto houver comando e inverte com o outro comando. Com os dois, para. O desvio não é curto na partida eletrônica, e a rede na saída do variador é. O comando que se desliga encerra com `oscillation`. |
| CA-90 | Pôr diodos a favor, contra, em paralelo com uma bobina, entre duas cargas, entre dois comandos e na saída de duas fontes. Repetir em corrente alternada. Energizar uma eletroválvula. | O diodo conduz só do anodo para o catodo e separa os comandos e as fontes. Contra a bobina, não muda nada, e ao contrário é curto. Duas cargas em série por ele encerram com `loads_in_series`. Sem corrente contínua, sai o aviso `diode_without_direct`. A eletroválvula aparece entre as bobinas energizadas. |
| CA-91 | Exportar o circuito de selo antes e durante a simulação, com camadas ocultas, e um desenho largo com nome comprido. Escolher um arquivo que já existe sem confirmar, desistir, e imprimir pelo teclado. | A folha tem todos os rótulos, igual nos dois momentos, e o projeto não muda nem fica salvo. As camadas ocultas ficam de fora e a legenda diz quantas são. O desenho largo sai em A3, e o nome é cortado com reticências. O arquivo existente fica como estava. Imprimir entrega o PDF ao sistema, e sem desenho só avisa. |
| CA-92 | Pela aba de opções, mover um componente com dois cliques, arrastando e pelo teclado, e cancelar. Usar cada zoom e mover a vista. Girar, remover, desfazer e refazer. Iniciar, avançar e parar a simulação. Repetir em uma janela pequena e nos três idiomas. | Cada movimento ocupa uma etapa no histórico, e cancelar não muda nada. Os zooms e a vista não mudam o projeto. Durante a simulação, editar fica desabilitado, e parar, ampliar e exibir continuam valendo. Cada botão tem nome e estado para o leitor de tela. |
| CA-93 | Pulsar um relé de impulsos e um relé com contato. Levar um seletor de três posições a `I`, a `II` e a `0`. Pôr um motor no secundário de um transformador trifásico, trocando duas fases no primário e no secundário. Ligar cargas à alimentação + − com uma parada de emergência, à terra e a um bloco retificador, e usar uma barreira em um componente. | Cada pulso muda os contatos do relé de impulsos, e o relé com contato só fecha enquanto alimentado. O seletor fecha só o lado escolhido. O secundário mantém a ordem das fases do primário. A emergência abre enquanto acionada, a terra não alimenta, o bloco entrega corrente contínua, e a barreira fecha o contato ao detectar. |
| CA-94 | Partir um motor em um sentido, inverter, e partir um motor em estrela-triângulo. Parar a simulação. | O anel roda no sentido horário à direita e no anti-horário à esquerda. O símbolo mostra `Y` na partida e `Δ` depois da troca. A janela só redesenha sozinha enquanto há um motor girando à vista. |
| CA-95 | Abrir uma aba da faixa em uma janela larga e depois em uma mais estreita. Abrir o menu de um grupo e escolher um tipo que deixou de aparecer. | Na larga, o grupo mostra o botão grande e duas colunas de miniaturas. Na estreita, sobra uma coluna, o botão grande continua, e o tipo escolhido no menu fica na mão. |
| CA-96 | Preencher os dados da folha só pelo teclado, exportar, desfazer e exportar de novo. Gravar e reabrir um projeto com o carimbo. | A folha tem as zonas e os campos preenchidos. Sem título, vale o nome do arquivo. Desfazer tira os dados. O projeto reaberto tem o mesmo carimbo, e um projeto sem carimbo não grava o campo. |
| CA-61 | Energizar uma bobina com atraso de 1500 ms e um contato temporizado por ela. Apertar S1, esperar, soltar antes do fim do atraso e depois do fim. Repetir com atraso só para desenergizar e com os dois, em NA e em NF. Pedir atraso num tipo que não o aceita e um atraso acima de uma hora. | O contato só muda quando o tempo decorrido alcança o atraso, e soltar antes não muda nada. O atraso de desenergização segura o contato depois de a bobina cair. Sem atraso, o contato é igual ao auxiliar. Um laço temporizado pisca e não trava; sem atraso, oscila e para. O tipo sem atraso é recusado com `delay_not_accepted`, e o atraso acima de uma hora com `invalid_delay`. |

### Rastreabilidade

| Requisito | Cenários |
| --- | --- |
| RF-01 | CA-06, CA-18, CA-22, CA-27, CA-28 |
| RF-02 | CA-24, CA-35 |
| RF-03 | CA-03, CA-19 |
| RF-04 | CA-04, CA-18, CA-24, CA-54, CA-58 |
| RF-05 | CA-03, CA-04, CA-24 |
| RF-06 | CA-04, CA-07, CA-26, CA-55, CA-57 |
| RF-07 | CA-01, CA-02, CA-08, CA-09, CA-17, CA-23, CA-50, CA-51, CA-52, CA-53, CA-56, CA-57 |
| RF-08 | CA-05, CA-10, CA-25, CA-55, CA-56, CA-57 |
| RF-09 | CA-11, CA-19 |
| RF-10 | CA-12, CA-21 |
| RF-11 | CA-14, CA-15, CA-16 |
| RF-12 | CA-30, CA-31, CA-56, CA-57 |
| RF-13 | CA-32, CA-33, CA-56, CA-58 |
| RF-14 | CA-34, CA-57, CA-58 |
| RF-15 | CA-35 |
| RF-16 | CA-36, CA-37, CA-38, CA-39 |
| RF-17 | CA-41 |
| RF-18 | CA-42, CA-43, CA-44, CA-49 |
| RF-19 | CA-45, CA-46, CA-47, CA-48 |
| RF-20 | CA-59 |
| RF-21 | CA-60 |
| RF-22 | CA-61 |
| RF-23 | CA-62 |
| RF-24 | CA-63 |
| RF-25 | CA-64 |
| RF-26 | CA-65 |
| RF-27 | CA-66 |
| RF-28 | CA-67, CA-68 |
| RF-29 | CA-67, CA-68 |
| RF-30 | CA-69 |
| RF-31 | CA-70 |
| RF-32 | CA-71 |
| RF-33 | CA-72 |
| RF-34 | CA-73 |
| RF-35 | CA-74 |
| RF-36 | CA-75 |
| RF-37 | CA-76 |
| RF-38 | CA-77 |
| RF-39 | CA-78 |
| RF-40 | CA-79 |
| RF-41 | CA-80 |
| RF-42 | CA-81 |
| RF-43 | CA-82 |
| RF-44 | CA-83 |
| RF-45 | CA-84 |
| RF-46 | CA-85 |
| RF-47 | CA-86 |
| RF-48 | CA-87 |
| RF-49 | CA-88, CA-89, CA-90 |
| RF-50 | CA-91 |
| RF-51 | CA-92 |
| RF-52 | CA-93 |
| RF-53 | CA-94 |
| RF-54 | CA-95 |
| RF-55 | CA-96 |
| Acessibilidade | CA-40 |
| Desempenho | CA-13, CA-20 |
| Distribuição | CA-29 |

Todo requisito novo entra nesta tabela com ao menos um cenário, conforme a [ADR-011](ADR.md#adr-011--auditoria-e-cadeia-de-suprimentos).

Antes de habilitar a instalação de um formato, registrar o resultado dos cenários CA-41 a CA-49 nesse sistema, conforme a [ADR-016](ADR.md#adr-016--verificação-e-instalação-de-atualizações).

O aceite da primeira versão exige que os cenários CA-01 a CA-49 passem e que cada entrega tenha um registro do sistema, arquitetura, versão testada, idiomas verificados e resultado do exercício de referência.

## Pontos a confirmar

Definido em 24/12/2026 para a primeira entrega, que é só de Linux e sem atualização automática:

- **Sistemas mínimos** — Debian 13, Ubuntu 24.04 LTS e Fedora 44, ou mais novos, os que `packaging/linux/test.sh` confere. O AppImage pode funcionar em outros com glibc 2.35 ou mais nova, sem conferência.
- **Arquitetura** — Só x86_64.
- **Licença** — [AGPL-3.0-only](../LICENSE). Os avisos de segurança elétrica e de privacidade estão em [`LICENSES/AVISOS.md`](../LICENSES/AVISOS.md).
- **Convenção dos símbolos** — IEC 60617. A conferência de cada símbolo contra a norma continua em revisão.

O público, o recorte de componentes e a fidelidade lógica continuam como propostas. Antes de entregar para Windows e macOS, falta contratar o certificado de assinatura e a conta Apple Developer. O `.dmg` para macOS é a proposta registrada na [ADR-006](ADR.md).
