# ArgIO — análise inicial do projeto

## Objetivo

O ArgIO é um aplicativo desktop multiplataforma proposto para criar e simular esquemas elétricos. O projeto prevê desenvolvimento em Rust, com a versão 1.100.1 indicada como requisito a validar, e distribuição para Windows, Linux e macOS.

Esta análise se baseia no catálogo [componentes.md](componentes.md). No momento da análise, não havia código-fonte, manifesto Cargo, testes ou configuração de distribuição disponíveis na pasta do projeto. Assim, este documento descreve requisitos e recomendações iniciais, não uma avaliação de uma implementação existente.

## Escopo funcional

O catálogo reúne 19 categorias, incluindo alimentação, proteção, contatores, motores, contatos, acionamentos, detectores, bobinas, lógica, Ladder, GRAFCET, entradas e saídas, pneumática, símbolos e conexões. Também prevê ferramentas de desenho, texto e bibliotecas.

Para cada item, o projeto precisa distinguir três capacidades:

- **Desenho:** apresentar o símbolo e permitir sua edição no esquema.
- **Conectividade:** definir terminais e como eles se conectam a outros componentes.
- **Simulação:** determinar como o componente reage às entradas e altera suas saídas ao longo do tempo.

Um símbolo pode estar disponível no editor antes de ter comportamento simulado. Essa condição deve ser visível para quem usa o aplicativo.

## Primeira versão proposta

A primeira versão deve demonstrar o ciclo completo de criação e simulação de um circuito de comando simples:

1. Criar, abrir e salvar projetos.
2. Inserir, selecionar, mover, rotacionar e remover componentes.
3. Criar conexões entre terminais, com grade e aproximação para facilitar o desenho.
4. Desfazer e refazer operações de edição.
5. Simular fontes simples, contatos normalmente abertos e normalmente fechados, botões, bobinas, lâmpadas e relés.
6. Associar bobinas aos respectivos contatos e indicar visualmente o estado do circuito.
7. Apresentar erros de conexão, referências ausentes e componentes sem suporte à simulação.

Um exemplo de aceitação é um circuito com fonte, botão, bobina de relé e contato associado: ao acionar o botão, a bobina muda de estado e o contato correspondente responde; ao salvar e reabrir o projeto, componentes, conexões e associações são preservados.

## Evolução sugerida

Após validar a primeira versão, ampliar o produto em etapas:

1. Temporizadores, sinalizações e mais dispositivos de comando e proteção.
2. Modelos de motores e circuitos de potência, conforme o nível de fidelidade definido.
3. Ladder, entradas e saídas de CLP e componentes lógicos.
4. GRAFCET e integração com os demais modelos.
5. Pneumática e representações 3D, conforme a prioridade do produto.

A presença de um item no catálogo não garante que ele precise ser incluído na primeira versão. A ordem deve ser revista com base nos circuitos que o público pretende criar.

## Arquitetura recomendada

Separar o projeto em responsabilidades independentes:

- **Documento:** componentes, posições, propriedades, conexões e metadados do projeto.
- **Catálogo:** definições de componentes, terminais, símbolos e parâmetros.
- **Editor:** interação, desenho, seleção, comandos e visualização de estados.
- **Simulação:** validação do circuito, estados dos componentes e evolução no tempo.
- **Persistência:** leitura, escrita e evolução do formato de arquivo.
- **Aplicativo e distribuição:** inicialização, integração com o sistema operacional e empacotamento.

Essa separação permite testar o motor com circuitos preparados em código, sem depender da interface gráfica. Também permite evoluir a representação visual sem alterar a identidade e as conexões dos componentes no arquivo.

Cada componente deve ter uma identificação estável, terminais identificáveis, parâmetros validados e uma definição explícita de seu comportamento. O formato de arquivo deve incluir uma versão para permitir futuras migrações.

## Modelo de simulação

O catálogo combina problemas de naturezas diferentes. Contatos, botões, relés e temporizadores podem começar com um modelo de estados e eventos discretos. Já tensão e corrente, motores, proteções, eletrônica de potência e pneumática exigem decisões adicionais sobre modelos físicos, unidades, precisão e limites de validade.

Antes de implementar cada família, definir:

- Entradas, saídas, parâmetros e estados possíveis.
- Regras de atualização, temporização e condições iniciais.
- Comportamento em caso de conexões incompletas ou inválidas.
- O que o modelo representa e quais situações não são suportadas.
- Exemplos de circuitos com resultados esperados para teste.

O aplicativo deve comunicar os limites da simulação; os resultados não substituem a validação de uma instalação real por profissional habilitado.

## Plataformas e distribuição

| Sistema | Entregas desejadas | Pontos a definir e validar |
| --- | --- | --- |
| Windows | ZIP e MSI | Arquiteturas, conteúdo do ZIP, instalação, atualização, dependências e assinatura. |
| Linux | RPM, DEB e AppImage | Arquiteturas, distribuições e versões suportadas, bibliotecas de sistema e integração com o desktop. |
| macOS | Apple Silicon e Universal | Formato de entrega, suporte às arquiteturas, versão mínima do sistema, assinatura e notarização. |

O pacote Universal para macOS deve ser validado nas arquiteturas que pretende suportar. A matriz de testes deve identificar sistemas e arquiteturas efetivamente verificados, em vez de presumir compatibilidade apenas porque o pacote foi gerado.

## Qualidade e automação

- Testar o modelo de documento, a persistência e o motor de simulação com exemplos representativos.
- Verificar abertura de arquivos salvos e compatibilidade entre versões do formato.
- Cobrir operações essenciais do editor e fluxos de simulação com testes apropriados.
- Automatizar formatação, verificações, testes e compilações para as plataformas escolhidas.
- Testar instalação, inicialização e abertura de um projeto em cada formato de distribuição suportado.
- Documentar pré-requisitos, processo de compilação e limitações conhecidas.

## Decisões em aberto

1. Quem usará o aplicativo e quais circuitos precisam funcionar primeiro?
2. A simulação será inicialmente lógica, elétrica com cálculos numéricos, ou ambas? Qual fidelidade é necessária?
3. Quais componentes do catálogo são obrigatórios na primeira versão?
4. Quais sistemas operacionais, versões e arquiteturas serão oficialmente suportados?
5. Qual será o formato de entrega para macOS e como ocorrerão assinatura e notarização?
6. Qual será o formato dos projetos e haverá importação ou exportação para outros programas?
7. Como serão tratadas as unidades e as convenções de símbolos? A [especificação de internacionalização](PRD.md#internacionalização-i18n) já prevê português do Brasil, espanhol e inglês para a interface.
8. A versão Rust 1.100.1 está disponível no ambiente de desenvolvimento e é compatível com as dependências escolhidas?

## Próximos passos

Priorizar os circuitos de referência e os componentes da primeira versão; especificar suas conexões e comportamentos; escolher a tecnologia de interface após avaliar os requisitos; e criar a estrutura inicial do projeto com testes para documento, persistência e simulação. Em paralelo, definir a matriz de plataformas e um processo reproduzível de geração dos pacotes.
