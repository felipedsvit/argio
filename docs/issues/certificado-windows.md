---
title: "Qual certificado usar para assinar os pacotes de Windows?"
labels: question
estado: "publicada em https://github.com/felipedsvit/argio/issues/1, onde a discussão continua"
---

## Pergunta

Qual serviço ou certificado assinará o `.msi` e o executável do ArgIO para Windows, em nome de quem e a partir de quando?

A assinatura com `minisign` já está definida na [ADR-012](../ADR.md#adr-012--assinatura-e-publicação-dos-pacotes) e não substitui esta: o Windows não a reconhece.

## Opções

Preços consultados em 16/12/2026, em dólares e sem impostos. Confirmar no site do fornecedor antes de contratar.

| Opção | Preço | Quem pode usar | Alerta do SmartScreen |
| --- | --- | --- | --- |
| Azure Artifact Signing | Cerca de 9,99 por mês, com 5.000 assinaturas mensais no plano básico | Organizações dos países listados abaixo; pessoas físicas só dos Estados Unidos e do Canadá | Aparece até formar reputação |
| Certificado OV | 150 a 300 por ano, segundo a Microsoft. Revendas anunciam Sectigo por cerca de 219 e DigiCert entre 400 e 439 | Qualquer país, após validação de identidade | Igual ao anterior |
| Certificado EV | A partir de 400 por ano | Qualquer país, com validação mais rigorosa | Igual ao OV desde 2024 |
| Microsoft Store com MSIX | Grátis | Qualquer país | Não aparece |
| SignPath Foundation | Grátis | Somente projetos de código aberto aprovados | Não consultado |
| Sem assinatura | Grátis | Todos | Bloqueio forte |

## Restrições

- **Países do Azure** — O guia de início lista organizações de Estados Unidos, Canadá, União Europeia, Reino Unido, Austrália, Nova Zelândia, Japão, Coreia do Sul, Singapura, Suíça, Noruega e Israel. Outra página da Microsoft cita só os quatro primeiros. O Brasil não aparece em nenhuma das duas.
- **Pessoa física no Azure** — Nome e endereço da conta de cobrança precisam coincidir com o documento oficial e aparecem no perfil do certificado.
- **Cobrança do Azure** — Começa ao criar a conta de assinatura, mesmo sem assinar nada.
- **Chave em hardware** — Certificados OV exigem, desde junho de 2023, chave em token ou módulo de segurança (HSM). Um token USB não funciona nas máquinas do GitHub Actions: seria preciso assinar no computador de quem aprova a entrega ou contratar um HSM em nuvem, cobrado à parte por alguns fornecedores.
- **Validade** — Certificados emitidos desde 01/03/2026 valem no máximo 460 dias. Usar carimbo de tempo ao assinar, para que a assinatura continue válida depois do vencimento.
- **Microsoft Store** — Só dispensa certificado no formato MSIX, que não está entre as entregas do PRD. Um `.msi` enviado à loja precisa vir assinado.
- **SignPath** — Oferece assinatura a projetos de código aberto. O ArgIO usa a AGPL-3.0; conferir os critérios de elegibilidade antes de pedir.

## Recomendação inicial

1. Não contratar agora. O certificado só é necessário antes da primeira entrega pública para Windows. Até lá, os pacotes são de teste e identificados como não assinados pelo sistema.
2. Se houver organização em um país aceito, usar o Azure Artifact Signing: menor custo anual entre os pagos e integração direta com o GitHub Actions.
3. Caso contrário, usar um certificado OV com HSM em nuvem.
4. Não pagar por EV para evitar o SmartScreen. Essa vantagem acabou em 2024.

## O que falta responder

- [ ] Quem assina: pessoa física ou organização?
- [ ] Em que país está registrada?
- [x] O projeto é de código aberto (AGPL-3.0-only).
- [ ] MSIX pela Microsoft Store interessa como entrega adicional?
- [ ] Quando será a primeira entrega pública para Windows?

## Conclusão esperada

Registrar a escolha em uma nova ADR, atualizar a etapa 2 da sequência de publicação da ADR-012 e testar a assinatura em um Windows sem o certificado instalado.

## Fontes

- [Opções de assinatura em Windows](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- [Requisitos do Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/quickstart)
- [Planos do Azure Artifact Signing](https://azure.microsoft.com/en-us/pricing/details/artifact-signing/)
- [Validade máxima de 460 dias, CA/Browser Forum](https://cabforum.org/2025/11/17/ballot-csc-31-maximum-validity-reduction)
- Preços de revenda: [comparação DigiCert e Sectigo](https://sslinsights.com/digicert-vs-sectigo-code-signing/) e [SSL Dragon](https://www.ssldragon.com/ssl-certificates/code-signing/)
