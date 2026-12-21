# Plano do fork do Handy

Pedido original: uma aba que detalhe melhor as transcrições, a visão de mais
de um participante e um painel com volumes, histórico e tempos.

## Situação

| Item                                                                                   | Situação                                                           |
| -------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Painel: números do período, gráficos por dia e por horário                             | Pronto                                                             |
| Painel: comparação com o período anterior, sequência de dias, mapa dia × hora          | Pronto                                                             |
| Painel: quem mais falou no período                                                     | Pronto                                                             |
| Painel: ditado x arquivo, idiomas, tabela das recentes que abre a transcrição          | Pronto                                                             |
| Registro próprio com o texto completo (além dos 5 do histórico)                        | Pronto                                                             |
| Exportar e importar dados para outro computador                                        | Pronto                                                             |
| Transcrições: busca em todo o texto; filtros por tipo, período, idioma, pessoa e vozes | Pronto                                                             |
| Transcrições: exportar tudo o que o filtro achou (CSV, Markdown, TXT, JSON)            | Pronto                                                             |
| Transcrições: detalhe com player e falas que pulam o áudio                             | Pronto (se a gravação ainda existir)                               |
| Transcrições: copiar, exportar uma em TXT, Markdown, SRT, JSON                         | Pronto                                                             |
| Participantes: separar vozes, transcrever cada fala, linha do tempo, % de fala         | Pronto no Mac                                                      |
| Participantes: renomear vozes e reconhecer a mesma pessoa nas próximas gravações       | Pronto no Mac                                                      |
| Participantes: pessoas com tempo de fala total em todas as gravações                   | Pronto no Mac                                                      |
| Chamadas: perceber, propor, gravar microfone e som do Mac, separar por pessoa          | Pronto no Mac, falta testar numa chamada real                      |
| iPhone: transcrever e separar as vozes do que chega numa pasta do iCloud Drive         | Pronto no código; falta testar num Mac com iCloud                  |
| iPhone: transcrições em texto numa pasta do iCloud Drive                               | Pronto no código; falta testar num Mac com iCloud                  |
| Resumo de cada conversa, com assuntos, decisões e tarefas                              | Pronto; falta testar com a Apple Intelligence num Mac              |
| Resumo da semana no Painel                                                             | Pronto; falta testar com a Apple Intelligence num Mac              |
| Etiquetas por cliente ou projeto                                                       | Pronto                                                             |
| Instaladores Mac (Apple e Intel) e Windows em Releases                                 | Pronto                                                             |
| Separação de vozes no Windows                                                          | Fora: bibliotecas incompatíveis                                    |
| Atualização automática (aviso no app, instala e reinicia)                              | Pronto no código; liga com o segredo FORK_KEYS e Releases públicas |

## Como o fork se mantém atualizado

Tudo o que é novo fica em `src/fork/` e `src-tauri/src/fork/`. Os arquivos do
Handy original só recebem poucas linhas marcadas com `Fork`. O passo a passo
está no [FORK.md](../../FORK.md).

## Decisões

- **sherpa-onnx em vez de pyannote**: roda em Rust dentro do app, offline; o
  pyannote exigiria Python empacotado.
- **Transcrever por trecho**: os modelos do Handy não devolvem tempo por
  palavra, então o fork separa as vozes primeiro e transcreve cada trecho.
  Sem separação, os tempos na aba Transcrições são estimados pelo texto.
- **Resumos com os provedores do pós-processamento**: já existem no Handy, com
  chave e modelo. A escolha e a autorização de envio são próprias dos resumos,
  e a opção sem custo e sem envio (Apple Intelligence) aparece primeiro.
- **Formato em linhas (`SUMMARY:`, `TASK:`…) em vez de JSON**: modelos pequenos
  erram menos, e serve para todos os provedores.
- **Limiar 0,7**: numa gravação de teste com 4 vozes, 0,5 achou 5; 0,6 a 0,8
  acharam 4.

A prévia interativa com dados de exemplo está em [preview.html](preview.html).
