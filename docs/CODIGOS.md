# ArgIO — Códigos de problema

<!-- Gerado a partir de crates/argio-tools/src/code.rs. Não editar à mão. -->

A linha de comando e o servidor MCP identificam cada recusa ou problema do circuito por um código em `code`, que não muda com a versão nem com o idioma ([ADR-014](ADR.md#adr-014--linha-de-comando-e-servidor-mcp)). Os elementos envolvidos saem em `elements`, com tipo, identificador e rótulo. O texto de `message` pode mudar e não deve ser comparado.

Para atualizar esta tabela depois de mudar o código:

```sh
ARGIO_ATUALIZAR=1 cargo test --locked -p argio-tools --lib code
```

| Código | Significado | Elementos |
| --- | --- | --- |
| `missing_source` | O esquema não tem fonte completa: faltam polos, ou condutores vivos de corrente alternada. | — |
| `multiple_sources` | O esquema tem mais de uma fonte de dois polos, ou mistura uma com polos avulsos. | As fontes e os polos |
| `mixed_supplies` | O esquema mistura alimentação de corrente contínua e de corrente alternada. | As fontes e os polos |
| `duplicate_label` | Componentes diferentes têm o mesmo rótulo. | Os componentes com o rótulo |
| `loose_terminal` | Um terminal obrigatório não tem nenhum fio. | O componente, com o terminal |
| `unlinked_contact` | Um contato não está associado a uma bobina. | O contato |
| `loose_junction` | Uma junção une menos de dois fios. É um aviso e não impede a simulação. | A junção |
| `earth_load` | Uma carga tem um terminal no condutor de proteção (PE) e nunca é alimentada. É um aviso. | A carga |
| `diode_without_direct` | Um diodo está em um esquema sem corrente contínua e nunca conduz. É um aviso. | O diodo |
| `motor_fault` | Um motor alimentado tem um defeito: falta ou repete fase, enrolamentos sem fechamento, ou PE sem ligação. É um aviso. | O motor |
| `short_circuit` | Os polos da fonte, ou dois condutores vivos da alimentação, estão ligados. Encerra a simulação. | Os contatos e botões do caminho, se houver |
| `earth_short` | Um condutor da alimentação está ligado ao condutor de proteção (PE). Encerra a simulação. | Os contatos e botões do caminho, se houver |
| `loads_in_series` | Há cargas em série, o que o modelo não representa. Encerra a simulação. | As bobinas e lâmpadas em série |
| `oscillation` | As bobinas não param de alternar, e não há estado estável. Encerra a simulação. | As bobinas que alternam |
| `limit_reached` | A estabilidade não foi confirmada no limite de passos. Encerra a simulação. | — |
| `not_ready` | A simulação não começou porque o esquema tem impedimentos. | — |
| `simulation_running` | O desenho não pode mudar durante a simulação. | — |
| `simulation_not_running` | O pedido exige uma simulação em andamento. | — |
| `simulation_in_use` | A simulação em andamento é da pessoa, e o assistente não pode mudá-la. | — |
| `not_a_button` | Só botões podem ser pressionados. | O componente citado |
| `cannot_trip` | Só disjuntores e fusíveis seccionáveis podem ser disparados. | O componente citado |
| `label_in_use` | Outro componente já tem o rótulo. | O componente que tem o rótulo |
| `not_a_variation` | O tipo pedido não é uma variação do componente, como o contato NF no lugar de um botão. | — |
| `invalid_label` | O rótulo está vazio, é longo demais ou tem caracteres não permitidos. | — |
| `open_in_another_tab` | O destino já está aberto em outra aba. | — |
| `invalid_display_value` | O valor de exibição ou sua unidade é inválido. | — |
| `display_not_accepted` | O tipo do componente não admite o campo de exibição. | O componente citado |
| `invalid_designation` | O número de um terminal está vazio, passa de 8 caracteres ou tem caracteres não permitidos. | — |
| `invalid_rotation` | A rotação não é 0, 90, 180 nem 270 graus. | — |
| `out_of_range` | A posição passa dos limites do desenho. | — |
| `limit_exceeded` | O projeto passaria do tamanho máximo. O detalhe traz a contagem e o limite. | — |
| `same_end` | As duas pontas do fio são a mesma. | — |
| `on_terminal` | Há um terminal no ponto escolhido para a junção. | O componente dono do terminal |
| `occupied` | Outro componente já ocupa o lugar. | O componente que ocupa o lugar |
| `no_route` | Não há caminho livre para um fio. | Os componentes das pontas do fio |
| `nothing_to_join` | Nenhum fio passa pelo ponto escolhido para a junção. | — |
| `not_a_contact` | O componente associado a uma bobina não é um contato auxiliar. | O componente citado |
| `not_a_coil` | O contato foi associado a algo que não é uma bobina. | O contato e o componente citado |
| `unknown_color` | O tipo do componente não tem a cor pedida. O detalhe traz a cor. | O componente |
| `unknown_conductor` | O tipo de condutor pedido não existe. O detalhe traz o tipo. | — |
| `invalid_delay` | O atraso passa do máximo de uma hora. | — |
| `delay_not_accepted` | O componente informa atrasos, mas o tipo não os aceita. | O componente citado |
| `refused` | A mudança não é válida no desenho atual, por outro motivo. | — |
| `unknown_component` | Não há componente com o rótulo ou identificador citado. | O identificador, se foi ele o citado |
| `ambiguous_label` | Mais de um componente corresponde ao rótulo citado. | Os componentes que correspondem |
| `unknown_type` | Não existe o tipo de componente pedido. | — |
| `unknown_terminal` | O componente não tem o terminal citado. | O componente |
| `invalid_terminal` | O terminal não foi escrito como `rótulo.terminal`. | — |
| `too_many_operations` | O pedido tem operações demais. | — |
| `invalid_arguments` | Os argumentos não seguem o esquema. | — |
| `unknown_tool` | A ferramenta não existe ou não está disponível neste modo. | — |
| `stale_version` | O desenho mudou depois da versão informada. O detalhe traz a versão atual. | — |
| `not_yours` | A última alteração não foi feita pelo assistente, que não pode desfazê-la. | — |
| `nothing_to_redo` | O assistente não desfez nenhuma alteração. | — |
| `invalid_project` | O arquivo usa tipos, terminais ou vínculos inválidos. | — |
| `too_large` | O arquivo é grande demais. | — |
| `not_a_project` | O arquivo não é um projeto do ArgIO. | — |
| `newer_version` | O arquivo foi salvo por uma versão mais nova do ArgIO. | — |
| `damaged_file` | O arquivo está danificado. | — |
| `unreadable_file` | O arquivo ou a pasta não pôde ser lido. O detalhe traz a causa. | — |
| `unwritable_file` | O arquivo não pôde ser gravado e continua como estava. O detalhe traz a causa. | — |
| `changed_outside` | Outro programa alterou o arquivo depois de ele ser aberto. | — |
| `file_missing` | O arquivo não existe mais ou não está na pasta autorizada. | — |
| `file_exists` | Já existe um arquivo com o nome. | — |
| `save_interrupted` | A gravação parou antes de terminar, e o projeto não foi salvo. | — |
| `unsaved_changes` | O projeto atual tem alterações não salvas, e o pedido as descartaria. | — |
| `no_path` | O projeto nunca foi salvo, e falta o caminho. | — |
| `path_not_allowed` | O projeto aberto na janela só pode ser salvo no próprio arquivo. | — |
| `outside_folder` | O caminho sai da pasta autorizada. | — |
| `not_a_project_file` | Só arquivos `.aio` são permitidos. | — |
| `window_not_open` | Nenhuma janela do ArgIO foi encontrada. | — |
| `waiting_for_permission` | A pessoa ainda não respondeu ao pedido de permissão. | — |
| `not_accepting` | A pessoa recusou ou desligou os assistentes, e só ela pode aceitá-los de novo. | — |
| `another_assistant` | Já há outro assistente conectado à janela. | — |
| `user_busy` | A pessoa está no meio de algo na janela. | — |
| `window_not_responding` | A janela não respondeu a tempo, e nada foi feito. | — |
| `disconnected` | A pessoa desconectou o assistente. | — |
| `connection_lost` | A janela fechou antes de responder. O pedido pode ter sido executado. | — |
| `incompatible_window` | A janela e o comando `argio` são de versões que não se entendem. | — |
| `no_user_folder` | O sistema não informou a pasta do usuário. | — |
| `unreadable_folder` | A pasta autorizada não pôde ser aberta. O detalhe traz a causa. | — |
| `unreadable_operations` | A lista de operações não pôde ser lida. O detalhe traz a causa. | — |
| `output_failed` | O resultado não pôde ser escrito na saída. | — |
| `server_failed` | O servidor MCP não começou ou parou de forma inesperada. | — |
| `internal_error` | Uma falha do próprio ArgIO ao montar o resultado. | — |
