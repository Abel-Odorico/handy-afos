# Plano do fork do Handy

Pedido original: uma aba que detalhe melhor as transcrições, a visão de mais
de um participante e um painel com volumes, histórico e tempos.

## Situação

| Item                                                             | Situação                                                        |
| ---------------------------------------------------------------- | --------------------------------------------------------------- |
| Painel: números do período, gráficos por dia e por horário       | Pronto                                                          |
| Painel: ditado x arquivo, idiomas, tabela das recentes           | Pronto                                                          |
| Painel: clicar numa linha abre a transcrição completa            | Pronto                                                          |
| Registro próprio com o texto completo (além dos 5 do histórico)  | Pronto                                                          |
| Exportar e importar dados para outro computador                  | Pronto                                                          |
| Transcrições: busca em todo o texto, filtro por tipo             | Pronto                                                          |
| Transcrições: detalhe com player e falas que pulam o áudio       | Pronto (se a gravação ainda existir)                            |
| Transcrições: copiar, exportar TXT, Markdown, SRT, JSON          | Pronto                                                          |
| Participantes: separar vozes, transcrever cada fala              | Pronto no Mac                                                   |
| Participantes: linha do tempo, tempo e % de fala, renomear vozes | Pronto no Mac                                                   |
| Instaladores Mac (Apple e Intel) e Windows em Releases           | Pronto                                                          |
| Separação de vozes no Windows                                    | Fora: bibliotecas incompatíveis                                 |
| Reconhecer a mesma pessoa em gravações diferentes                | Fora: cada gravação começa em Pessoa 1, 2                       |
| Exportar um período inteiro de uma vez; exportar CSV             | Fora: exporta uma transcrição por vez                           |
| Filtros por idioma e por pessoa na busca                         | Fora: filtro só por tipo                                        |
| Atualização automática                                           | Desligada: precisa de repositório público e chave de assinatura |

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
- **Limiar 0,7**: numa gravação de teste com 4 vozes, 0,5 achou 5; 0,6 a 0,8
  acharam 4.

A prévia interativa com dados de exemplo está em [preview.html](preview.html).
