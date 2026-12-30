# Aprendizados do fork

O que se descobriu ao construir este fork e o que ainda falta conferir. Serve
para quem for mexer nele depois (pessoa ou IA), para não repetir os mesmos
tropeços. O guia de uso e a estrutura estão no [FORK.md](../../FORK.md), e a
situação de cada recurso no [PLANO.md](PLANO.md).

## Branches

- `main`: espelho do Handy oficial mais o fork. Recebe o fork pelo PR da
  `fork/combined`.
- `fork/combined`: integração. Cada recurso nasce numa branch própria e o PR é
  mesclado aqui. É a fonte dos instaladores.
- `fork-release`: enviar commits para ela gera um instalador. Ela só avança
  com o mesmo conteúdo da `fork/combined`, sem commits próprios.
- `fork-keys`: só existe para rodar o `Fork Keys` uma vez. Não use de novo
  (veja abaixo).

## Instaladores e versões

- A versão é `0.10.<patch × 1000 + número da execução>` do workflow
  `Fork Release`. Assim cada build é mais novo que o anterior, também para o
  atualizador.
- A publicação só acontece se Mac Apple, Mac Intel e Windows compilarem. Se uma
  parte falha, a Release fica como **rascunho** e o app não a vê.
- O GitHub às vezes cancela os jobs de Mac sem começar ("The job was not
  acquired by Runner..."): faltam máquinas Mac. Não é erro do código. Espere a
  execução terminar e use **Re-run failed jobs**, que mantém o mesmo número de
  versão. Se já houver código novo, é mais simples gerar a versão seguinte e
  deixar a outra como rascunho.
- Num repositório privado, os minutos de Mac do Actions acabam rápido (o Mac
  conta 10 vezes mais). Quando acabaram, todos os jobs foram recusados. No
  repositório público os minutos não são cobrados.
- Do ambiente da IA não é possível criar, editar nem publicar uma Release, nem
  apagar branches remotas. Gerar versões é sempre enviando commits para
  `fork-release`.

## Atualização automática

- As chaves são geradas uma vez, dentro do GitHub (`fork-keys.yml`), e vão para
  um único segredo `FORK_KEYS`. **Nunca gere chaves de novo:** apps já
  instalados só aceitam atualizações assinadas com a chave atual. O workflow se
  recusa a rodar se o segredo já existe ou se o repositório é público (num
  repositório público qualquer um baixa os artifacts).
- Chaves nunca passam por chat, por arquivos de projeto nem pelo git.
- O app de Mac é assinado com um certificado próprio, não da Apple. Mesmo sem
  ser confiável, ele dá ao app a mesma identidade em todas as versões
  (`identifier "com.pais.handy" and certificate leaf = H"..."`). Por isso o
  macOS mantém Microfone e Acessibilidade depois de atualizar. Com assinatura
  "ad-hoc", cada versão vira um app novo e o macOS pede tudo de novo.
- O app baixa a atualização sem login, então as Releases precisam ser
  públicas.
- O texto do aviso vem de `notes` no `latest.json`. Até a 0.10.3008 ia vazio. A
  partir da 0.10.3009, o workflow coloca ali a lista de commits desde a versão
  anterior.
- Para procurar na hora: **Verificar atualizações** no rodapé ou no menu do
  ícone (recurso do Handy oficial, que usa o mesmo endereço).
- Com três cópias abertas, atualizar uma deixava as três (visto em dois Macs do
  GitHub, com a 0.10.3018). Partindo de uma cópia, sobrava uma só. O log diz `Older copies of the app
were open` quando a versão nova encerra alguma. Não era o caso do Abel: veja o próximo.
- Três ícones no Dock não eram três apps. No macOS 27, um app que sai do Dock enquanto
  roda deixa o ícone lá e ganha outro ao voltar, e o ícone morto fica até o Dock
  reiniciar. O `no_activate(true)` do `PanelBuilder` faz isso a cada janela flutuante
  criada, e o Vozerio cria três ao abrir. No macOS 26 não sobra nada, e o GitHub ainda não
  tem Mac com o 27. Antes de corrigir, conte os processos (`ps`) e veja o que o Dock fez:
  `log show --predicate 'process == "Dock"'`, linhas `Inserting tile`.
- Um build `--debug` não abre pelo Finder nem pelo `open`: ele grava `bindings.ts` pelo
  caminho relativo e sai. Num teste de Mac, use o build normal. `lsappinfo listen +all
forever` mostra cada saída do Dock (`TypeChanged`).
- `SMAppService` (abrir no login) pode levar perto de um minuto para responder logo
  depois que o arquivo do app muda. Na thread principal, a janela ficava 46 s sem abrir.
- Para testar a atualização num Mac do GitHub: a permissão de Acessibilidade entra pelo
  `TCC.db`, e um pequeno programa em Swift aperta o botão pela Acessibilidade.
- A primeira versão assinada (0.10.3006) foi instalada à mão. As seguintes
  chegam pelo aviso.

## Juntar branches

- Conflitos quase sempre estão nas linhas `Fork` dos arquivos do Handy
  (`lib.rs`, `Sidebar.tsx`) e nos docs. A solução foi juntar os dois lados.
- `src/bindings.ts` não se resolve à mão: gere de novo. No Linux, um teste
  temporário em `lib.rs` copia o bloco `Builder` do specta de `run()` e exporta
  o arquivo. Depois, troque o comentário da versão Linux de
  `is_laptop` pelo da versão Mac, que é a que vale no app.
- Tabelas novas vão em `db.rs`. Colunas acrescentadas depois de a tabela já
  existir entram na lista `ADDED_COLUMNS`, que as cria em bancos antigos.
- Apagar uma conversa do histórico também apaga as falas e vozes dela no
  `dashboard.db` (desde a 0.10.3005).

## Vozes

- O motor antigo (sherpa-onnx) não informava progresso na primeira parte do
  trabalho, então a tela ficava em 0% sem estar travada. Depois, cada fala era
  transcrita sozinha, e o Whisper gasta 30 s de áudio até numa fala de 2 s.
- O Nemotron às vezes junta pessoas que falam pouco ou têm vozes muito parecidas.
  Testamos dividir uma voz pela impressão de voz: em 9 gravações reais, melhorou
  uma e piorou duas, então ficou de fora.
- Juntar vozes com semelhança de 0,7 ou mais é seguro: em 13 gravações reais,
  pessoas diferentes ficaram em até 0,47.
- Vozes sintéticas enganam: duas delas podem soar iguais para o modelo. Para medir
  a separação, use gravações reais (AMI e VoxConverse, no Hugging Face).
- Transcrever de novo pode piorar: dois ditados de uma pessoa só perderam ou
  trocaram o texto ao separar. Com uma voz, use o texto que já existe.
- Num MacBook Air, na placa gráfica, separar 8 a 10 s levou cerca de 1 s. Os
  4min35 de uma separação foram quase só espera por um ditado.
- Falta conferir num Mac de verdade o tempo total de uma gravação longa. O teste
  com o modelo é
  `finds_several_voices_in_a_real_recording`.
- Memória de vozes: semelhança mínima 0,5. No mesmo teste, pessoas diferentes
  ficaram em até 0,24 e a mesma pessoa em 0,91 ou mais. Trechos com menos de 1 s
  não entram.

## Sincronia

- Um dado novo a sincronizar entra em três lugares de `sync/items.rs`: `gather`
  (ler), `apply_one` (gravar) e `KINDS` (ordem). Gravar e ler de novo precisa dar
  o mesmo valor; senão os computadores ficam mandando a mudança um para o outro
  sem parar. O teste `conversations_cross_whole_and_nothing_echoes` pega isso.
- Mudar o significado de um campo já enviado pede aumentar `FORMAT` em
  `sync/folder.rs`: versões antigas então avisam em vez de ler errado.
- O id de uma conversa não vale em outro computador. As recebidas têm id negativo;
  o nome comum fica em `sync_entries`.
- Texto vazio não quer dizer apagado. Só `deleted_at` quer.

## Pós-processamento com a Apple Intelligence

- O que mais atrapalha é pedir a resposta num campo estruturado, como o Handy
  oficial faz. Texto simples com o ditado entre marcas, e sempre a resposta mais
  provável, funciona melhor. O tamanho do prompt pesou menos do que parecia.
- Mesmo com o melhor prompt, cerca de 40% dos ditados novos saem com algum erro,
  e às vezes o conteúdo muda (uma data trocada). Para textos importantes, use um
  modelo maior.
- A transcrição inteira ia num pedido só, com 1 minuto de limite. Uma reunião de
  1h20 (estimativa: 60 mil caracteres ou mais) não cabe no modelo da Apple. A
  chamada a ele também travava a tarefa, então nem o limite nem o cancelar
  funcionavam. Agora roda numa thread própria.
- Num ditado de 5 minutos (716 palavras), o modelo da Apple levou 25 s e devolveu
  o texto quase igual, com 4 palavras mudadas. Duas delas pioraram: ele espalhou
  a grafia errada de um nome. Os testes de 60 ditados curtos não mostravam isso.
- Limpar um ditado longo em partes não compensa na Apple Intelligence. Num texto
  inventado de 589 palavras (`scripts/fork-prompt-bench/long.swift`, uma rodada):
  17,7 s inteiro e 14,0 s na melhor divisão; três partes ao mesmo tempo ganharam
  no máximo 1,3 s. Em partes, uma das saídas inventou uma lista. Das 5
  autocorreções da fala, no máximo 1 foi resolvida, em qualquer tamanho. A
  contagem do script subestima isso: é preciso ler as saídas.
- Um modelo local maior acerta mais que o da Apple: o Gemma 4 E4B (5 GB) limpou
  de 88% a 95% dos ditados de teste, contra 68%. Tamanho não é tudo: ele foi
  melhor que o Qwen3.5 9B e que o GPT-OSS 20B. A tabela está no FORK.md.
- O llama.cpp do conda-forge vem sem AVX e fica umas 7 vezes mais lento. Para
  testar modelos no Linux, compile com `GGML_NATIVE=ON`.
- Sem Xcode, o código Swift do app não compila no Mac. O teste de prompts
  (`scripts/fork-prompt-bench/bench.swift`) roda só com as Command Line Tools.

## Tarefas nos resumos

- Testado com o Qwen2.5 3B, do tamanho do modelo da Apple, em quatro conversas
  curtas inventadas. Pedir a tarefa em colunas (`o quê | quem | quando`) piorou:
  ele deixava "o quê" vazio. Uma frase que começa pelo nome, com dois exemplos,
  funcionou melhor, e o Handy tira dela o responsável e a data.
- Num pedido só, ele deixa tarefas de fora. Um segundo pedido só de tarefas acha
  outras, e juntar os dois cobre mais que qualquer um sozinho. Mesmo assim
  algumas escapam: confira as reuniões importantes.

## Sugestões

- Medido em inglês, em 1.500 entrevistas de rádio e TV (MediaSum) e 819 conversas
  por mensagem (SAMSum), escondendo os nomes: umas 8 em cada 10 sugestões de nome
  batiam com o rótulo. Parte dos erros é apelido ("Andy" para Andrew). A maioria das
  vozes fica sem sugestão. Em português só há os testes de unidade: não achamos
  conversas com o nome de quem fala.
- Os erros de verdade são lugares ("this is Wilmington") e gente citada entre
  vírgulas. O Whisper precisa acertar a pontuação para a regra saber quem foi chamado.
- Não sugerir palavra só porque é frequente: se sai sempre igual, não há o que corrigir,
  e nos modelos que não recebem a lista ela pode trocar palavras parecidas.

## Resumos de chamadas longas

- Não peça ao modelo para juntar os relatórios das partes: ele perde e reescreve
  itens. O código junta decisões e tarefas; o modelo escreve só a abertura.
- Peça em português para receber em português. Com o pedido em inglês, a Apple
  respondeu metade em inglês, mesmo com "you MUST write in Brazilian Portuguese".
- Nada de respostas de exemplo: a Apple devolveu uma delas ("sem convites
  impressos") como decisão da reunião. Pontos no lugar do conteúdo funcionam.
- Partes menores (3 mil caracteres) pioraram: mais itens inventados.
- O primeiro avaliador só procurava palavras: aceitava "o modo escuro entra na
  primeira versão", "quinta às 14h" e "contrato até segunda" como acertos. De 44
  respostas erradas escritas para o teste, passavam 32. O de agora (`scoring.py`)
  confere data, hora, valor, responsável e sentido. As notas quase não mudaram: os
  modelos medidos não tinham cometido esses erros nos itens contados.
- Teste o avaliador com respostas escritas depois das regras: duas rodadas acharam
  16 falhas que os primeiros testes não mostravam. As regras valem só para esta
  reunião e em português: leia o relatório também.

## Perguntas às conversas

- Testado com o Qwen2.5 3B, do tamanho do modelo da Apple, em 18 perguntas sobre
  conversas inventadas com muita conversa fiada no meio. Pedir só a resposta
  falhou: ele dizia que não achou, com a resposta na frente. Funcionou repetir a
  pergunta depois dos trechos e pedir primeiro as frases copiadas (`QUOTE:`) e só
  depois a resposta (`ANSWER:`).
- Ele troca os números dos trechos. Por isso o Handy confere: a frase copiada
  precisa existir, e um número vai para o trecho que tem as palavras da resposta.
- Resta um erro que o Handy não evita: perguntado sobre algo que ninguém disse (o
  preço do treinamento), ele pode responder com algo parecido (o do contrato). A
  tela avisa qual palavra da pergunta não aparece nos trechos.
- A busca é por palavras: "orçamento para publicidade" não acha "verba para
  anúncios" se o modelo não sugerir essas palavras.
- Uma pergunta ditada no Handy vira uma transcrição igual à pergunta. A busca a
  ignora, senão ela seria o melhor resultado.

## Contas conectadas

- As regras de cada provedor mudam rápido: a OpenAI só liberou o plano do ChatGPT para
  outros apps em setembro de 2026. Releia a página oficial antes de acrescentar um.
- O DevKit da OpenAI tem licença só para uso não comercial, então o código do Vozerio foi
  escrito a partir da documentação, sem copiar nada dele. O logotipo do ChatGPT também
  ficou de fora.
- O token de renovação vale uma vez só. A renovação roda numa tarefa própria, para que
  cancelar um ditado não perca o novo antes de gravá-lo.
- O Porta-chaves do macOS prende o acesso à assinatura do app, e a nossa não é da Apple:
  poderia pedir a senha a cada atualização. Por isso o acesso fica num arquivo.

## Compilar e testar no Linux

- Pacotes apt: `libgtk-3-dev libwebkit2gtk-4.1-dev
libayatana-appindicator3-dev librsvg2-dev libasound2-dev libevdev-dev
libvulkan-dev glslc libgtk-layer-shell-dev spirv-headers`.
- Atrás de um proxy com certificado próprio, o download do sherpa-onnx falha:
  baixe o arquivo à parte e aponte `SHERPA_ONNX_ARCHIVE_DIR` para a pasta.
- Para abrir o binário de debug: `LD_LIBRARY_PATH` na pasta `out/lib` de
  `transcribe-cpp-sys` em `target/debug/build/`.
- Teste do app de verdade no Linux: build de debug + `vite` + Xvfb +
  WebKitWebDriver (`TAURI_AUTOMATION=true`, pacote `webkit2gtk-driver`).
- `test_delete_reports_a_file_it_cant_remove` (do Handy oficial) falha quando
  os testes rodam como root.
- O workflow `Main Branch Build` do Handy oficial falha aqui, porque usa os
  certificados do autor. Pode ser desativado.

## Transcrição durante a gravação

- O Handy oficial já transcreve em pedaços enquanto grava, mas não com o
  Whisper: com ele, tudo ficava para o fim. Era essa a demora das reuniões.
- O estilo "Ao vivo" da barra só mostra texto dos modelos que transcrevem em
  fluxo.
- O áudio de um ditado ficava só na memória até parar. Fechar o app, ou apertar
  Esc sem querer (o atalho padrão de cancelar), apagava a reunião inteira.
- A janela da barra não carregava os textos do fork. Quem usa `fork.*` ali
  precisa do `import "@/fork/i18n"` em `RecordingOverlay.tsx`.
- Para testar sem microfone no Linux: PulseAudio com um _null sink_, `paplay`
  nele e `kill -USR2` no processo do Handy para começar e parar.

## Chamadas com duas faixas

- O Whisper escreve só quem está mais alto. Com duas vozes ao mesmo tempo numa
  faixa, a que está 6 dB abaixo some quase toda, e a 12 dB abaixo some inteira.
  Aumentar o volume dela só troca quem some: transcreva cada faixa por si.
- Uma faixa com muito silêncio faz o Whisper inventar ou repetir frases. O lado
  do usuário é cortado para só a fala antes de transcrever, e os horários são
  devolvidos depois (`own_voice::Speech`).
- O cancelador de eco não pode aprender nos trechos em que o microfone está no
  mudo (tudo zero): ele "desaprenderia" a sala.

## Telas

- A janela do app abre com 720 × 600. Confira cada tela nesse tamanho: a aba
  Transcrições mostrava o detalhe abaixo da lista, fora da vista, e parecia que
  clicar não fazia nada.
- O app inteiro tem `select-none`. Texto para ler precisa de `select-text`.
- No Mac, crie os painéis (`PanelBuilder` com `no_activate`) na abertura do app. Ao
  criar um, a biblioteca põe o app em `Prohibited` por um instante, e o macOS esconde
  tudo o que ele tem na tela. No primeiro clique na barra, ela e a janela principal
  sumiam, e o texto ao vivo não aparecia.
- `web content process terminated` no log não é queda: o `tauri-runtime-wry` 2.11
  escreve isso sempre que cria uma janela.

## Compartilhamento de tela

- No macOS 26, uma janela com `sharingType = .none` fica fora do que o Chrome e o
  ScreenCaptureKit capturam (medido em 28/12/2026 num Mac do GitHub, com o
  `getDisplayMedia` da tela inteira). Há relatos na internet de que a marca é ignorada
  desde o macOS 15.4: meça antes de acreditar em qualquer um dos lados.
- Para medir sem ninguém clicando, abra o Chrome com `--auto-select-desktop-capture-source`,
  chame `getDisplayMedia` pela porta de depuração e libere a gravação de tela no
  `TCC.db` do sistema, copiando uma linha que já está lá.
- Sinais de que a tela está sendo capturada, vistos no mesmo teste:
  `CGSIsScreenWatcherPresent` (função privada) e `hasActiveWindowSharingSession`.
  Servem para esconder a janela por conta própria onde a marca não funcionar.

## Ainda não conferido num Mac de verdade

- Janelas fora do compartilhamento de tela: Zoom, Teams, Safari, uma reunião real, o
  macOS 15 e o Windows.
- Transcrições: a página de leitura só foi testada no Chromium, com dados de
  exemplo.
- Filtro por mês e "Ver em" (Histórico, Transcrições e Participantes): só testado
  no Chromium, com dados de exemplo.
- Texto ao vivo: se o Whisper Large v3 acompanha a fala, uma gravação de 1 hora,
  a janela sobre outro app em tela cheia (o `Fork Mac Check` só confere que ela abre) e o arrasto da barra junto com o
  clique. O caminho das chamadas também.
- Chamadas: numa reunião real do Meet (0.10.3017), o Vozerio não achou o botão do
  microfone no Chrome em 90 segundos e deixou a voz do Abel de fora. A suspeita é o
  tempo: lia todas as janelas, um elemento por vez, em até 0,9 s. Agora pede ao
  navegador só os botões que falam de microfone (`AXUIElementsForSearchPredicate`).
  Falta confirmar numa reunião real.
- Chamadas: a sua voz e o som do Mac em faixas separadas, com e sem fone. A causa
  foi reproduzida e o conserto medido só com gravações montadas (FLEURS em
  português, eco simulado). Conferir numa chamada real: a voz aparece no texto ao
  vivo e no final, nada sai repetido, e o Mac acompanha as duas transcrições.
- Chamadas: apps fora do Chrome.
  No workflow manual `Fork Mac Check`, com uma página que imita o Meet, o aviso
  apareceu entrando no mudo e com o microfone aberto, e a leitura do mudo
  acompanhou o botão. O `open` do macOS trava nesse Mac: abra o Chrome pelo
  executável.
- iPhone: iCloud Drive de verdade, transcrição completa a partir da pasta, um
  iPhone de verdade.
- Resumos com a Apple Intelligence e a qualidade com um modelo real.
- Compartilhar o resumo: colar no WhatsApp, no Mail e no Notas, e o rascunho aberto no app
  de e-mail. Foi testado no Chromium, olhando o que foi para a área de transferência.
- Tarefas: com a Apple Intelligence e com uma reunião longa de verdade. A tela foi
  testada no Chromium, com dados de exemplo.
- Perguntas: com a Apple Intelligence e com conversas de verdade. A tela foi
  testada no Chromium, com dados de exemplo.
- Slack e agentes: nenhum envio de verdade ainda, nem a criação do app pelo botão. Os
  testes usam um servidor de mentira que segue a documentação.
- Contas: entrar de verdade no ChatGPT e no OpenRouter. Os testes usam servidores de
  mentira que seguem a documentação. Falta também medir quanto o ChatGPT demora num
  ditado.
- Prompts: a nova função Swift (só compilada no GitHub) e o submenu Prompt no
  ícone.
- Identidade: o ícone na barra de menus e no Dock, o nome nos pedidos de permissão, e
  se Microfone e Acessibilidade continuam liberados depois da atualização que troca o
  nome (o identificador e o certificado são os mesmos). As telas em `docs/fork/*.png`
  e a prévia ainda são do visual antigo.
- Nome do arquivo: a troca de `Handy.app` para `Vozerio.app` num Mac de verdade, também no
  administrado pela empresa: o aviso do controle de aplicativos, ícone
  fixado no Dock, abertura no login e as permissões de Microfone e Acessibilidade.
- Backup e sincronia: iCloud Drive de verdade entre dois Macs (arquivos que
  demoram a chegar ou só existem na nuvem). Foi testado com dois Handys no Linux
  e uma pasta comum.
- Textos longos no pós-processamento: testado com um servidor de mentira. Falta
  ver com a Apple Intelligence o tempo, o corte em partes, o cancelar e o aviso.
- Barra de gravação: na 0.10.3007 a animação parou num Mac, e isso não se
  repetiu no Linux nem num Mac do GitHub. **Ainda não corrigido.** As seis
  animações novas não mexem nisso.
