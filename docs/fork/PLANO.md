# Plano do fork do Handy

Pedido original: uma aba que detalhe melhor as transcrições, a visão de mais
de um participante e um painel com volumes, histórico e tempos.

## Situação

| Item                                                                                          | Situação                                               |
| --------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| Painel: números do período, gráficos por dia e por horário                                    | Pronto                                                 |
| Painel: comparação com o período anterior, sequência de dias, mapa dia × hora                 | Pronto                                                 |
| Painel: quem mais falou no período                                                            | Pronto                                                 |
| Painel: ditado x arquivo, idiomas, tabela das recentes que abre a transcrição                 | Pronto                                                 |
| Registro próprio com o texto completo (além dos 5 do histórico)                               | Pronto                                                 |
| Exportar e importar dados para outro computador                                               | Pronto                                                 |
| Transcrições: busca em todo o texto; filtros por tipo, período, idioma, pessoa e vozes        | Pronto                                                 |
| Filtro por mês, e a mesma conversa aberta em Histórico, Transcrições e Participantes          | Pronto; falta conferir num Mac                         |
| Transcrições: exportar tudo o que o filtro achou (CSV, Markdown, TXT, JSON)                   | Pronto                                                 |
| Transcrições: página de leitura em etapas (Texto, Pessoas, Resumo), ampliar, tamanho da letra | Pronto; falta conferir num Mac                         |
| Transcrições: detalhe com player e falas que pulam o áudio                                    | Pronto (se a gravação ainda existir)                   |
| Transcrições: copiar, exportar uma em TXT, Markdown, SRT, JSON                                | Pronto                                                 |
| Participantes: separar vozes, transcrever cada fala, linha do tempo, % de fala                | Pronto; motor novo falta testar num Mac de verdade     |
| Participantes: renomear vozes e reconhecer a mesma pessoa nas próximas gravações              | Pronto no Mac                                          |
| Participantes: pessoas com tempo de fala total em todas as gravações                          | Pronto no Mac                                          |
| Chamadas: perceber, propor, gravar microfone e som do Mac, separar por pessoa                 | Pronto no Mac, falta testar numa chamada real          |
| iPhone: transcrever e separar as vozes do que chega numa pasta do iCloud Drive                | Pronto no código; falta testar num Mac com iCloud      |
| iPhone: transcrições em texto numa pasta do iCloud Drive                                      | Pronto no código; falta testar num Mac com iCloud      |
| Resumo de cada conversa, com assuntos, decisões e tarefas                                     | Pronto; chamadas longas medidas com a Apple e o Gemma  |
| Resumo da semana no Painel                                                                    | Pronto; falta testar com a Apple Intelligence num Mac  |
| Backup diário e sincronia entre computadores, por uma pasta                                   | Pronto no código; falta testar com iCloud em dois Macs |
| Tarefas e decisões de todas as conversas numa lista, com responsável e prazo                  | Pronto; falta testar com a Apple Intelligence num Mac  |
| Perguntar às conversas, com a resposta apontando a conversa e o momento                       | Pronto; falta testar com a Apple Intelligence num Mac  |
| Sugestões de nomes, responsáveis e palavras, para aceitar ou recusar                          | Pronto; falta testar num Mac com reuniões de verdade   |
| Etiquetas por cliente ou projeto                                                              | Pronto                                                 |
| Instaladores Mac (Apple e Intel) e Windows em Releases                                        | Pronto                                                 |
| Separação de vozes no Windows                                                                 | Pronto no código; falta testar num Windows             |
| Reconhecer no Windows uma voz já nomeada                                                      | Fora: bibliotecas incompatíveis                        |
| Atualização automática (aviso no app com o que mudou, instala e reinicia)                     | Pronto desde a 0.10.3006                               |
| Barra de gravação: arrastar e guardar a posição                                               | Pronto (0.10.3007)                                     |
| Barra de gravação: seis animações para escolher                                               | Pronto (0.10.3009)                                     |
| Barra de gravação: animação que parou num Mac na 0.10.3007                                    | Aberto: não se repetiu nos testes                      |
| Prompts por finalidade, troca pelo ícone e campo de teste                                     | Pronto (0.10.3009); falta testar o Swift novo num Mac  |
| Texto ao vivo: clicar na barra, final rápido, recuperar a gravação                            | Pronto; falta testar num Mac com o Whisper Large v3    |
| Ocultar as janelas flutuantes no compartilhamento de tela                                     | Pronto; falta testar numa reunião real                 |
| Pós-processamento: as duas etapas explicadas e textos longos                                  | Pronto no código; falta testar num Mac                 |
| Identidade própria: Vozerio (nome, ícones, cores, letras e README)                            | Pronto no código; falta conferir num Mac               |
| Nuvem e contas: onde cada tarefa roda, entrar com ChatGPT ou OpenRouter                       | Pronto no código; falta entrar com uma conta real      |
| Slack e agentes: enviar resumos, decisões e tarefas pelo Compartilhar                         | Pronto no código; falta um envio de verdade            |
| App nativo para iPhone                                                                        | Por último, só com confirmação                         |

## Como o fork se mantém atualizado

Tudo o que é novo fica em `src/fork/` e `src-tauri/src/fork/`. Os arquivos do
Handy original só recebem poucas linhas marcadas com `Fork`. O passo a passo
está no [FORK.md](../../FORK.md).

## Decisões

- **Sincronia por arquivos numa pasta, sem servidor**: não custa nada, serve com
  qualquer nuvem e os dados ficam com o dono. Copiar o `dashboard.db` pela nuvem
  perderia mudanças quando os dois computadores estivessem em uso.

- **Nemotron 3 Diarization em vez de pyannote + sherpa-onnx**: usa a placa
  gráfica, informa o progresso desde o começo e roda no motor que o Handy já tem.
  O sherpa-onnx ficou só para a memória de vozes.
- **Transcrever a gravação uma vez só**: o Whisper gasta o mesmo tempo numa fala
  de 2 s e num pedaço de 30 s, então fala por fala demorava demais. Sem
  separação, os tempos na aba Transcrições são estimados pelo texto.
- **Resumos com os provedores do pós-processamento**: já existem no Handy, com
  chave e modelo. A escolha e a autorização de envio são próprias dos resumos,
  e a opção sem custo e sem envio (Apple Intelligence) aparece primeiro.
- **Lista de tarefas lida dos resumos a cada vez**: só o que você muda é gravado
  (`meeting_items`). Copiar as tarefas para uma tabela as duplicaria entre
  computadores e a cada novo resumo.
- **Perguntas com busca por palavras, sem banco de vetores**: não baixa outro
  modelo, não precisa indexar nada e funciona mesmo sem modelo de linguagem. Os
  sinônimos, que ela não enxerga, vêm do modelo quando falta uma palavra.
- **Formato em linhas (`SUMMARY:`, `TASK:`…) em vez de JSON**: modelos pequenos
  erram menos, e serve para todos os provedores.
  O que aprendemos no caminho e o que falta conferir num Mac: [APRENDIZADOS.md](APRENDIZADOS.md).

A prévia interativa com dados de exemplo está em [preview.html](preview.html).
