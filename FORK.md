# Vozerio: guia do app

O Vozerio é um fork pessoal do [Handy](https://github.com/cjpais/Handy) com identidade e
recursos próprios. O que mudou no nome e no visual está em
[Identidade](#identidade).
Tudo o que é do fork mora em pastas próprias, para que puxar as atualizações
oficiais continue sendo um merge simples.

## Baixar e instalar

Instaladores prontos ficam em
[Releases](https://github.com/Abel-Odorico/handy-afos/releases/latest):

- Mac com chip Apple (M1 ou mais novo): arquivo `..._aarch64.dmg`
- Mac com chip Intel: arquivo `..._x64.dmg`
- Windows: arquivo `..._x64-setup.exe` (não reconhece pelo nome vozes já conhecidas, veja abaixo)

## O que o fork acrescenta

| Aba                 | O que faz                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Painel**          | Palavras do período, com comparação ao anterior (▲▼) e gráfico por dia, resumo da semana e transcrições recentes. O resto abre com um clique: uso por horário, mapa dia da semana × hora, quem mais falou, etiquetas, mais números (ritmo, tamanho médio, ditado x arquivo, idiomas), iPhone, backup e exportar e importar dados                                                                                                                                                                                            |
| **Transcrições**    | Transcrever um arquivo; busca em todo o texto (sem diferenciar acentos, inclui nomes das pessoas), filtros por tipo, período, idioma, pessoa e vozes separadas, exportar todos os resultados (CSV, Markdown, TXT, JSON). Cada transcrição abre numa página só dela, que pode ocupar a janela toda, em três etapas: **Texto** (parágrafos, tamanho da letra, busca, player), **Pessoas** (separar as vozes, dar nomes, quanto cada um falou, ler só uma pessoa) e **Resumo**. Copiar, exportar em TXT, Markdown, SRT ou JSON |
| **Participantes**   | Separa as vozes de uma gravação e transcreve, com progresso, fila e cancelar; linha do tempo, tempo e % de fala por pessoa, renomear vozes, filtrar por uma voz; **lembra as vozes com nome** e reconhece a pessoa nas próximas gravações; lista de pessoas com tempo de fala total em todas as gravações                                                                                                                                                                                                                   |
| **Painel > iPhone** | Transcreve os áudios que o iPhone salvar numa pasta do iCloud Drive e guarda as transcrições em texto para ler no app Arquivos (veja abaixo)                                                                                                                                                                                                                                                                                                                                                                                |

**Tarefas**, uma aba: as tarefas e decisões de todas as conversas resumidas, com
responsável e prazo. Veja [Tarefas e decisões](#tarefas-e-decisões).

**Perguntar**, uma aba: "o que combinamos com a Marina sobre o contrato?", com a
resposta apontando a conversa e o momento. Veja
[Perguntar às conversas](#perguntar-às-conversas).

**Nuvem**, uma aba: o que roda no computador, o que vai para a nuvem e para
quem, e as contas conectadas. Veja [Nuvem](#nuvem).

**Chamadas** (dentro de Participantes, só no Mac): percebe quando uma chamada
começa, propõe transcrever e só grava se você aceitar. Veja
[Chamadas](#chamadas).

**Backup diário e sincronia entre computadores**, no Painel: veja
[Backup e sincronia](#backup-e-sincronia).

**Barra de gravação móvel**: arraste a barrinha que aparece ao gravar para onde
quiser. Veja [Mover a barra de gravação](#mover-a-barra-de-gravação).

**Texto ao vivo**: clique na barra de gravação para acompanhar a transcrição. O
texto fica pronto logo depois de parar, mesmo numa reunião longa. Veja
[Texto ao vivo](#texto-ao-vivo).

**Ocultar no compartilhamento de tela**: o texto ao vivo, o cartão da chamada e a
barra de gravação só aparecem para você. Veja
[Ocultar no compartilhamento de tela](#ocultar-no-compartilhamento-de-tela).

**Prompts por finalidade**, em Pós-Processamento: ditado limpo, e-mail,
WhatsApp, ata, tarefas e tradução, com troca pelo ícone do Vozerio e um campo para
testar. Veja [Prompts do pós-processamento](#prompts-do-pós-processamento).

**Sugestões** de nomes para as vozes, de responsáveis para as tarefas e de palavras
personalizadas, para aceitar ou recusar. Veja [Sugestões](#sugestões).

Em cima disso, nas abas Painel e Transcrições:

- **Resumo de cada conversa**, com assuntos, decisões e tarefas (Transcrições >
  abrir uma > Resumo).
- **Resumo da semana**, com os assuntos principais (Painel).
- **Etiquetas** por cliente ou projeto: na conversa, como filtro, nas
  exportações e como tempo por etiqueta no Painel.

Veja [Resumos e etiquetas](#resumos-e-etiquetas),
as telas do [resumo de uma conversa](docs/fork/resumo-conversa.png),
[da semana](docs/fork/resumo-semana.png) e do [compartilhar](docs/fork/resumo-compartilhar.png).

Telas: [Painel](docs/fork/painel.png), [Transcrições](docs/fork/transcricoes.png),
[uma transcrição](docs/fork/transcricao-texto.png), [as pessoas dela](docs/fork/transcricao-pessoas.png),
[Participantes](docs/fork/participantes.png), [iPhone](docs/fork/iphone.png), [texto ao vivo](docs/fork/texto-ao-vivo.png), [vozes de uma gravação](docs/fork/participantes-vozes.png). Plano e situação de cada item em
[docs/fork/PLANO.md](docs/fork/PLANO.md); o que aprendemos e o que falta conferir em
[docs/fork/APRENDIZADOS.md](docs/fork/APRENDIZADOS.md); e as práticas de
desenvolvimento em teste em [docs/fork/PRATICAS.md](docs/fork/PRATICAS.md).

## Mês e conversa entre as abas

- **Mês:** Histórico, Transcrições e Participantes têm o mesmo filtro. O mês
  escolhido numa vale nas outras até você trocar ou fechar o app.
- **Ver em:** em cada conversa, abre a mesma nas outras duas abas, já no lugar
  certo. Histórico só aparece se o item ainda estiver lá.
- O Histórico guarda só os últimos itens. Com um mês escolhido, ele diz quantas
  conversas daquele mês estão só em Transcrições.
- Em Participantes, uma conversa sem vozes separadas mostra o botão para separar.

Código: `src/fork/shared/` (`MonthFilter`, `ConversationLinks`, `navigation`) e
`src/fork/history/`.

## Estrutura do repositório

```text
handy-afos/
├── FORK.md                         este guia
├── docs/HANDY.md                   README original do Handy
├── docs/fork/                      plano, aprendizados, telas, prévia e marca
├── scripts/
│   └── fork-fetch-diarization-models.sh   baixa o modelo da memória de vozes (Mac)
├── .github/workflows/
│   └── fork-release.yml            gera os instaladores em Releases
├── src/                            interface (React)
│   ├── fork/                       tudo da interface do fork
│   │   ├── i18n.ts                 textos do fork em português e inglês
│   │   ├── brand/                  nome, marca, letras e crédito (Identidade)
│   │   ├── dashboard/              aba Painel + exportar/importar dados
│   │   ├── transcriptions/         aba Transcrições (lista, leitura, pessoas, exportação)
│   │   ├── participants/           aba Participantes
│   │   ├── history/                filtro por mês no Histórico
│   │   ├── calls/                  aviso de chamada (janela própria) e opções
│   │   ├── live/                   janela do texto ao vivo e a opção em Avançado
│   │   ├── iphone/                 Painel > iPhone
│   │   ├── overlay/                barra de gravação: arrastar e animações
│   │   ├── prompts/                prompts prontos e campo de teste
│   │   ├── sync/                   Painel > Backup e sincronia
│   │   ├── insights/               resumos, compartilhar e etiquetas (com seus textos)
│   │   ├── ask/                    aba Perguntar
│   │   ├── suggest/                sugestões de nomes, responsáveis e palavras
│   │   ├── cloud/                  aba Nuvem, o selo de onde roda
│   │   ├── send/                   Slack e agentes: conectar e enviar
│   │   ├── tasks/                  aba Tarefas (lista única de tarefas e decisões)
│   │   └── shared/                 dados, formatos e navegação entre abas
│   ├── components/Sidebar.tsx      (upstream) recebe as 5 abas, linhas "Fork"
│   └── bindings.ts                 (gerado) inclui os comandos do fork
└── src-tauri/                      app nativo (Rust)
    ├── tauri.fork.conf.json        ajustes do build do fork
    ├── resources/fork/diarization/ modelo da memória de vozes (baixado, fora do git)
    └── src/
        ├── lib.rs                  (upstream) registra o fork, linhas "Fork"
        └── fork/
            ├── brand.rs            nome do app nos textos nativos
            ├── db.rs               banco próprio dashboard.db
            ├── dashboard.rs        registro de cada transcrição (texto completo)
            ├── speakers.rs         separação de vozes: etapas, progresso, resultado
            ├── voice_model.rs      baixa o modelo que separa vozes
            ├── voice_worker.rs     roda esse modelo num processo separado
            ├── timed.rs            transcreve a gravação uma vez, com tempos
            ├── turns.rs            dá cada pedaço de texto a quem falava
            ├── voices.rs           memória de vozes (reconhecer a mesma pessoa)
            ├── calls/              chamadas: detectar, propor e gravar
            ├── live/               transcrição durante a gravação, janela e cópia do áudio
            ├── iphone.rs           pasta do iPhone: acha, transcreve, separa vozes
            ├── iphone_export.rs    transcrições em texto numa pasta do iCloud
            ├── ai.rs               modelo dos resumos e autorização de envio
            ├── send.rs             envia um texto ao Slack ou a um agente
            ├── places.rs           onde cada tarefa roda, para a aba Nuvem
            ├── connect/            entrar com o ChatGPT ou o OpenRouter
            ├── summaries.rs        resumos de conversa e de semana
            ├── tags.rs             etiquetas
            ├── ask.rs              perguntas: o pedido ao modelo e a resposta
            ├── recall.rs           acha os trechos das conversas para uma pergunta
            ├── suggest/            sugestões: vozes, responsáveis, palavras e recusas
            ├── tasks.rs            lista única de tarefas e decisões
            ├── due.rs              "sexta", "dia 15": de palavras para data
            ├── overlay_drag.rs     posição da barra de gravação
            ├── screen_privacy.rs   janelas flutuantes fora do compartilhamento de tela
            ├── prompts.rs          prompts no ícone do Vozerio e campo de teste
            ├── files.rs            salvar exportação, achar a gravação
            ├── sync/               sincronia: o que muda (items.rs), pasta (folder.rs)
            └── backup.rs           exportar/importar dados e backup diário
```

Linhas acrescentadas em arquivos do upstream (todas marcadas com `Fork`):

- `src-tauri/src/lib.rs`: `mod fork;`, `fork::dashboard::init(...)`,
  `fork::calls::init(...)`, `fork::iphone::init(...)`,
  `fork::summaries::init(...)`, `fork::sync::init(...)` e os comandos `fork::...` na lista de comandos.
- `src-tauri/src/lib.rs` (`fork::screen_privacy`): lê a opção antes de criar as janelas e
  a aplica à barra de gravação.
- `src-tauri/src/main.rs`: abre o processo que separa vozes.
- `src-tauri/src/lib.rs` (`fork::live::init`), `actions.rs`, `utils.rs`,
  `managers/audio.rs`, `managers/transcription.rs`,
  `managers/transcription/` (`live.rs`, `chunked.rs`) e
  `audio_toolkit/chunking.rs`: avisam o fork do começo, do áudio, de cada pedaço
  de texto e do fim de uma gravação, e deixam o Whisper transcrever em pedaços.
- `src-tauri/src/engine_supervisor/`, `src-tauri/src/catalog/mod.rs` e
  `src-tauri/src/managers/` (`model.rs`, `transcription.rs`,
  `transcription/job.rs`): deixam o fork usar o catálogo, o download e o motor de
  transcrição do Vozerio.
- `src-tauri/src/overlay.rs`: duas chamadas a `fork::overlay_drag::adjust`, que
  trocam a posição calculada pela que você escolheu.
- `src-tauri/src/shortcut/mod.rs`: escolher Topo ou Base esquece essa posição.
- `src/overlay/RecordingOverlay.tsx`: o arrasto (`useOverlayDrag`), de que lado
  a barra cresce (`forkOverlayEdge`), a animação escolhida, o clique que abre o
  texto ao vivo e os textos do fork.
- `src/components/settings/advanced/AdvancedSettings.tsx`: a escolha da animação e
  as opções Transcrever Durante a Gravação e Ocultar no Compartilhamento de Tela.
- O mesmo arquivo mostra as sugestões de palavras abaixo das Palavras Personalizadas.
- `src/components/settings/post-processing/PostProcessingSettings.tsx`: os
  prompts prontos e o campo de teste, abaixo do editor de prompts.
- `src-tauri/src/tray.rs`: o submenu Prompt.
- `src-tauri/src/actions.rs`: `post_process_transcription` visível para o fork, e
  a chamada `apple_intelligence::clean_dictation`.
- `src-tauri/src/apple_intelligence.rs` e `src-tauri/swift/`: o pedido em texto
  simples (`fork_clean_dictation_apple`).
- `src/components/settings/history/HistorySettings.tsx`: o filtro por mês, o
  destaque de um item aberto por outra aba e o "Ver em".
- `src/components/Sidebar.tsx`: imports, as entradas `dashboard`,
  `transcriptions`, `participants`, `tasks` e `ask`, e um efeito que deixa uma aba abrir outra.
- `src-tauri/Cargo.toml`: um bloco no fim com a dependência `sherpa-onnx`
  (só no macOS). `Cargo.lock` muda junto.
  As dependências das chamadas ficam no mesmo bloco. Outro bloco tem
  `rust-stemmers`, das perguntas, que o Vozerio já usava por outra biblioteca.
- `src-tauri/Info.plist`: o texto do pedido de permissão para gravar o som do Mac.
- `vite.config.ts`: as páginas do aviso de chamada e do texto ao vivo. As
  permissões ficam em `src-tauri/capabilities/fork.json` e `fork-live.json`
  (arquivos do fork).
- `.gitignore`: ignora `src-tauri/resources/fork/` (modelos de voz).
- `src/bindings.ts`: gerado automaticamente pelo `tauri dev`; inclui os
  comandos `getDashboardEvents`, `fork...` e seus tipos.

- `src-tauri/src/settings.rs`, `src-tauri/src/llm_client.rs` e
  `src-tauri/src/shortcut/mod.rs`: o provedor ChatGPT na lista, o pedido e os
  modelos dele, que usam a conta em vez de uma chave.

As traduções do fork ficam em `src/fork/i18n.ts` e
`src/fork/insights/i18n.ts` (inglês e português), fora
de `src/i18n/locales`, para não gerar conflito nos arquivos de tradução.

Dados pessoais (gravações, histórico, `dashboard.db`) ficam na pasta de dados
do app e nunca vão para o git. O texto de uma conversa só sai do computador se
você compartilhar ou enviar ao Slack ou a um agente, ligar o backup, a sincronia ou a pasta do iPhone (vai para a pasta que você
escolher), se escolher um serviço externo para os resumos e as perguntas e autorizar o envio, ou se usar
o pós-processamento do Vozerio com um serviço externo.

## Identidade

O código do Handy é MIT, mas o nome, o logotipo e o ícone dele não são livres, e
forks precisam usar os próprios. Por isso o app se chama **Vozerio** em tudo o que
aparece.

| Papel                         | Cor                                                           |
| ----------------------------- | ------------------------------------------------------------- |
| Azul Foco: ações e aba ativa  | `#1D4ED8` (`#6D94F8` em textos e bordas finas no tema escuro) |
| Grafite Mac: texto e escuro   | `#18181B`                                                     |
| Alumínio Escovado: divisórias | `#E4E4E7` (no app, o cinza a 20%, que dá quase no mesmo)      |
| Janela Clara: fundo claro     | `#FAFAFA`                                                     |

Títulos em Plus Jakarta Sans, texto em Inter, caminhos e versões em JetBrains
Mono. As três vão dentro do app, que funciona sem internet.

**Para trocar o nome**, mude: `APP_NAME` em `src/fork/brand/name.ts` (todas as
telas e idiomas) e em `src-tauri/src/fork/brand.rs` (menu do ícone e janelas);
`productName` em `src-tauri/tauri.fork.conf.json` (nome do app instalado); o texto
da permissão em `src-tauri/Info.plist`; os `<title>` dos `index.html`; o nome da
Release em `fork-release.yml`; o crédito em `src/fork/brand/i18n.ts`; e o desenho
do nome em `src/fork/brand/Wordmark.tsx`. As traduções continuam dizendo "Handy" nos
arquivos: o nome é trocado quando elas carregam.

**Seus dados no Sobre** ("Feito por" e a chave Pix) ficam em `src/fork/brand/author.ts`. O
repositório é público: ponha ali só o que pode ser visto por qualquer pessoa.

**Continua "Handy" de propósito**, porque versões anteriores e outros computadores
procuram por isso:

- o identificador `com.pais.handy`: dele dependem os dados, as permissões do macOS e
  a atualização automática;
- o endereço, as chaves e o certificado das atualizações;
- a pasta `Handy` no iCloud Drive (iPhone e sincronia) e os nomes `Handy-backup-…` e
  `Handy-dados-…`;
- o comando `handy` e as variáveis `HANDY_…`;
- o build comum (`bun run tauri dev` ou `build`, sem o `tauri.fork.conf.json`), que
  ainda gera `Handy.app`.

**Quem já tem o app no Mac:** a atualização troca o conteúdo no mesmo lugar, então o
arquivo em Aplicativos continuaria `Handy.app`. Na primeira abertura depois de
atualizar, o app troca o próprio nome para `Vozerio.app` e reinicia
(`src-tauri/src/fork/app_file.rs`). O nome antigo fica quando:

- já existe um `Vozerio.app` na mesma pasta. Apague um dos dois;
- o macOS não abre o app com o nome novo. Ele volta ao antigo e não tenta mais (o
  arquivo `fork-rename-failed`, na pasta de dados, guarda o motivo).

Num Mac com controle de aplicativos da empresa, o aviso dela pode aparecer para o nome
novo. Se ela recusar, o app segue como `Handy.app`. Depois de liberado, feche o app e
renomeie o arquivo no Finder.

**Uma cópia aberta por vez:** a trava do Handy acha o app aberto por um arquivo em
`/tmp`, e qualquer cópia que fecha apaga esse arquivo. Com duas abertas, cada
atualização reiniciava uma e deixava as outras. No Mac, a cópia mais nova encerra as
mais antigas ao abrir (`src-tauri/src/fork/instance.rs`). Uma gravação em andamento
numa cópia antiga é interrompida.

**Um ícone no Dock:** no macOS 27, sair do Dock com o app aberto deixa um ícone morto.
Por isso o app não sai dele ao criar as janelas flutuantes e, do macOS 27 em diante,
também fica no Dock quando a janela fecha, até você sair do app. Aberto escondido, ele
só ganha o ícone quando a janela aparece (`src-tauri/src/fork/dock.rs`).

No Windows, o instalador novo cria uma pasta `Vozerio` ao
lado da antiga; desinstale o Handy depois, sem marcar a opção de
apagar os dados, que são os mesmos.

**Ícones.** Os PNG do pacote original são grandes demais para tamanhos pequenos. O
ícone de 16 e 24 px foi redesenhado ponto a ponto, e o da barra de menus usa a marca
preenchendo o espaço. Os estados: barras e linhas (parado), disco com barras
(gravando) e disco com linhas (transcrevendo). As mesmas formas estão em
`src/fork/brand/Mark.tsx`. Imagens do README em `docs/fork/marca/`; a de
compartilhamento (`vozerio-open-graph-light.jpg`) se envia em Settings > Social
preview.

## Como o Painel conta

O histórico do Vozerio guarda só os últimos ditados (5 por padrão). Por isso o
fork mantém um registro próprio em `dashboard.db`, ao lado do `history.db`,
alimentado pelos eventos do histórico: uma linha por transcrição com o texto
completo, palavras, caracteres, duração do áudio, idioma e o nome do arquivo.
Ao abrir, ele copia o que ainda estiver no histórico. Apagar um item no
Histórico apaga o texto do registro, mas mantém os números.

"Tempo economizado" compara com digitar a 40 palavras por minuto, menos o tempo
falando.

## Separação de vozes (Participantes)

- Quem fala quando: o modelo Nemotron 3 Diarization, da NVIDIA (até 8 vozes),
  no mesmo motor do Vozerio (transcribe.cpp). Usa a placa gráfica quando dá e, se
  ela falhar, recomeça no processador. Roda num processo separado
  (`voice_worker.rs`), offline. O Vozerio baixa o modelo (~109 MB) na primeira vez.
- Fluxo: separa as vozes, transcreve a gravação **uma vez só**, em pedaços de uns
  30 s, com o modelo escolhido no Vozerio, e dá cada pedaço de texto a quem falava
  naquele momento. Modelos que não informam tempos continuam fala por fala, o que
  demora mais.
- **Uma voz só:** o texto que a gravação já tem é mantido palavra por palavra, sem
  transcrever de novo. Os tempos das falas são estimados.
- **O texto original não se perde:** se a separação de várias vozes sair com menos
  da metade do texto (um quarto, quando o pós-processamento o reescreveu), ela não
  é salva e a tela avisa. As que já estavam salvas assim deixam de contar como
  separadas, e o texto original volta a aparecer. Nada é apagado.
- **Ditado ao mesmo tempo:** com placa gráfica, separar as vozes continua enquanto
  você dita, e só a transcrição espera. A tela diz quando está pausada por isso.
- O Whisper informa o tempo por frase, não por palavra. Quando duas pessoas falam
  na mesma frase, a troca é estimada e puxada para a pontuação mais próxima, então
  uma palavra ou outra pode cair na pessoa errada.
- **No máximo quantas vozes**: junta as mais parecidas quando aparecem vozes
  demais. Não força mais vozes do que o modelo achou.
- A tela mostra a etapa, a porcentagem e o tempo que falta, deixa cancelar, aceita
  uma fila de gravações e mostra a conversa enquanto ela é transcrita. Sair da aba
  não interrompe nada.
- Memória de vozes: ao dar nome a uma voz, o fork guarda a "impressão" dela
  (a média das impressões de cada gravação em que você confirmou o nome).
  Numa gravação nova, cada voz parecida o bastante (semelhança ≥ 0,5; numa
  gravação de teste a mesma pessoa deu 0,91+ e pessoas diferentes até 0,24)
  já aparece com o nome e a etiqueta "reconhecido pela voz"; **Confirmar**
  reforça a memória. Em Participantes > Pessoas dá para esquecer uma voz.
- Só funciona em gravações que o Vozerio ainda guarda: em Histórico, ajuste a
  retenção de gravações para mantê-las.
- **A memória de vozes é só no Mac.** Ela usa o
  [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) com o modelo WeSpeaker
  ResNet34 (~27 MB, no app de Mac), e no Windows as bibliotecas prontas dele usam
  outro tipo de runtime do C++ que o do Vozerio. Separar vozes funciona nos dois.
- Para rodar em desenvolvimento no Mac: `scripts/fork-fetch-diarization-models.sh`
  uma vez, depois `bun run tauri dev`.

## Chamadas

- **Detectar:** a cada 2 segundos o fork pergunta ao macOS quais apps estão
  usando o microfone (não precisa de permissão e não ouve nada). Se um app de
  chamada usa microfone e som juntos por 4 segundos, aparece o aviso. Só
  microfone pode ser uma mensagem de voz, então espera 45 segundos (12 em Zoom,
  Teams, Webex e FaceTime).
  - **Entrar no mudo:** o app pode nem abrir o microfone. O título da janela
    ("Meet - …", "Zoom Meeting", "Reunião … | Microsoft Teams"), lido pela
    permissão de Acessibilidade, com som tocando também conta como chamada.
  - A lista de apps e de títulos está em `calls/tracker.rs`. No navegador,
    qualquer página que use microfone e som conta como chamada.
- **Aviso:** no canto superior direito da tela em que está o mouse, com um som
  curto (dá para desligar). Nunca grava sozinho.
  - **X** ou **Agora não** recusa: não pergunta de novo nessa chamada.
  - **–** minimiza para a barra de menus. Sem resposta em 30 segundos, o aviso
    faz isso sozinho.
  - Minimizado, aparece **Chamada** ao lado do ícone, e o menu tem **Transcrever
    a chamada em …**, que traz o aviso de volta, até a chamada acabar.
  - Outra reunião logo em seguida pergunta de novo: basta o app soltar o
    microfone por uns 6 segundos, ou o código do Meet no título mudar.
- **Conferir:** em Participantes > Chamadas, **Ver um exemplo** mostra o aviso, e
  **Últimas chamadas percebidas** diz o que houve com cada uma: sem resposta,
  recusada, ou feita num app que o Vozerio não conhece. O log (`handy.log`) tem as
  linhas `Using audio` e `Call:`, com o que o macOS informou.
- **Gravar:** só depois de **Transcrever** (ou **Gravar agora**, em
  Participantes). Grava o microfone escolhido no Vozerio e tudo o que o Mac toca,
  inclusive música e notificações. O aviso fica na tela enquanto grava;
  minimizado, a barra de menus mostra **Gravando**.
- **Você e os outros, separados:** o microfone e o som do Mac são gravados e
  transcritos cada um por si. Numa faixa só, o Whisper escreve apenas quem está
  mais alto, e a sua voz sumia. A conversa é montada pelo horário de cada fala, e
  o que veio do microfone sai com o nome **Você** (ou o seu, depois de renomear
  uma vez, pela memória de vozes).
  - **Sem fone:** o microfone também ouve o alto-falante. `calls/echo.rs` acha o
    atraso desse eco e o subtrai; as frases que mesmo assim só repetem o que o Mac
    tocava são descartadas (`own_voice.rs`). Com fone, nada é alterado.
  - **O arquivo** é estéreo, com você um pouco à esquerda e os outros à direita
    (`calls/tracks.rs`). Guarda o microfone como foi ouvido, com o eco.
  - Se ninguém fala no som do Mac, vale só o microfone, separado por voz como
    antes. Se alguém fala, todos os que estão no seu microfone saem como **Você**.
  - O log diz o volume médio de cada um (`microphone at … dB, computer at … dB`)
    e quantas frases do microfone eram eco (`The user said …`).
- **Mudo:** a sua voz só é gravada quando há certeza de que você **não** está no
  mudo. O Vozerio lê, pela permissão de Acessibilidade, o nome do botão de
  microfone do app (nunca aperta nada), 4 vezes por segundo, e só grava os
  trechos em que duas leituras seguidas disseram "aberto". Na dúvida, grava
  silêncio no lugar da sua voz; a dos outros continua. Os nomes reconhecidos, em
  português e inglês, estão em `calls/voice.rs`:
  - Zoom (menu Reunião), Google Meet, Teams e Slack: lê o mudo. No navegador, a
    aba da chamada precisa ser a que está à frente na janela dela.
  - Se passar 10 segundos sem conseguir ler o mudo, o aviso volta para a tela,
    toca o som e mostra **Gravar minha voz**. Se a gravação acabar assim, ele diz
    que a sua voz ficou de fora. O log tem o motivo em `Can't tell if the user is
muted`.
  - WhatsApp, FaceTime e outros: o botão se chama só "Mudo" ou "Silenciar", que
    pode ser outra coisa. A sua voz começa desligada, e **Gravar minha voz** no
    aviso liga; aí o mudo do app não é respeitado.
  - **Gravar agora**, sem chamada: não há mudo para seguir, então grava a sua voz.
- **Parar:** pelo botão, ou sozinho 15 segundos depois que o app solta o
  microfone. Se o app solta o microfone porque você está no mudo, a gravação
  segue enquanto a janela da chamada estiver à vista e com som; em outra aba,
  por até 5 minutos. A gravação entra no Histórico como arquivo, fica até você apagar
  (~230 MB por hora) e é separada por voz. Se o Vozerio fechar no meio, o que foi
  gravado é recuperado na próxima vez que abrir.
- **Requisitos:** macOS 14.2 ou mais novo. Na primeira gravação o macOS pede a
  permissão de gravar o áudio do sistema; sem ela, só o seu microfone é gravado,
  e o aviso do fim diz isso.
- **Avise os participantes** de que a conversa será gravada.
- Em desenvolvimento, `HANDY_FORK_FAKE_CALL=zoom bun run tauri dev` finge uma
  chamada, para ver o aviso.
- O workflow **Fork Mac Check** compila e testa esta parte num Mac do GitHub.
  Roda só à mão, para não gastar minutos do GitHub.

## Backup e sincronia

Fica em **Painel > Backup e sincronia**. São duas chaves, desligadas de fábrica
e separadas em cada computador.

**Backup diário.** Uma vez por dia o Vozerio salva uma pasta `Handy-backup-<data>`
com transcrições, pessoas, etiquetas, resumos, tarefas e configurações. Guarda os 7
últimos e mais um por semana das 4 semanas anteriores. Cada cópia é conferida
antes de valer. Ficam de fora as gravações, que são grandes, e as chaves de API.
Para voltar a um backup, use **Importar dados…** e escolha a pasta: as gravações
e as chaves que estão no computador continuam lá.

**Sincronia.** O que você transcreve em um computador aparece no outro: texto,
falas, nomes das pessoas, vozes conhecidas, etiquetas, resumos e tarefas. Palavras
personalizadas e prompts novos também passam, mas um que já existe nunca é
trocado nem removido.

- **Pasta:** a mesma nos dois. Com a mesma conta do iCloud, use a sugerida
  (iCloud Drive > Handy > Sincronia). Com contas diferentes, qualquer pasta que os
  dois enxerguem: uma pasta compartilhada do iCloud, Google Drive, Dropbox.
- **Só receber:** o computador recebe, mas não envia as próprias conversas. Serve
  para um computador do trabalho cujas conversas não podem sair dele.
- **Gravações:** a chave **Incluir as gravações** copia o áudio de arquivos e
  chamadas. Vem desligada porque uma hora de chamada ocupa uns 230 MB. O áudio dos
  ditados não vai, porque o Vozerio apaga os antigos.
- **Apagar:** apagar uma conversa (botão **Apagar** na transcrição, ou no
  Histórico) apaga nos outros também. O texto sai dos arquivos de sincronia de cada
  computador cerca de um dia depois, com o Vozerio aberto, e dos backups quando eles
  vencem.
- **Conversas recebidas** aparecem no Painel, em Transcrições e em Participantes,
  mas não no Histórico, que é só deste computador.
- Os computadores não precisam estar ligados ao mesmo tempo. O Vozerio confere a
  pasta a cada 10 segundos.
- **Importar dados desliga a sincronia.** Senão, uma conversa que você quis
  recuperar seria apagada de novo.
- Os arquivos da pasta não têm criptografia própria: quem abre a pasta lê os
  textos.

**Por que não perde conversas.** Cada computador só escreve na própria subpasta e
nunca muda um arquivo pronto, então a nuvem não tem o que misturar. Cada mudança
(um nome, uma etiqueta, um resumo) viaja separada. Se os dois mudarem a mesma
coisa, vale a última. Só o que você apagou de propósito é apagado: um banco
perdido ou antigo não apaga nada nos outros. Se a pasta for esvaziada, ela é
preenchida de novo.

Tela: [backup e sincronia](docs/fork/sincronia.png).

## Nuvem

A aba mostra, para cada tarefa (transcrição, limpeza dos ditados, resumos e
Perguntar), se ela roda no computador ou em qual serviço, com qual modelo e o que é
enviado. Lê as mesmas configurações que as tarefas usam. Uma tarefa ligada que não
pode funcionar, como um resumo num provedor sem chave, aparece com o motivo, e a aba
ganha um ponto na barra lateral. O mesmo selo aparece no Pós-processamento, em
Perguntar e na escolha de quem escreve os resumos.

O áudio nunca vai para um serviço de IA. As pastas de backup, sincronia e iPhone, que
podem estar numa nuvem, aparecem à parte.

**Contas em vez de chaves.** Só entram serviços cujas regras deixam outro app fazer
isso. Conferido em 23/12/2026:

| Serviço    | Situação                                                                                                                                                                                                        |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| ChatGPT    | Permitido para apps de código aberto que rodam no computador da pessoa, com plano Plus ou Pro ([OpenAI](https://developers.openai.com/siwc/token-sharing-open-source)). É uma prévia, e gasta o limite do plano |
| OpenRouter | Permitido ([OpenRouter](https://openrouter.ai/docs/guides/overview/auth/oauth)). Cria uma chave só do Vozerio, paga com créditos                                                                                |
| Claude     | Proibido: a Anthropic não deixa outros apps oferecerem o login do Claude nem usarem os planos ([regras](https://code.claude.com/docs/en/legal-and-compliance)). Use uma chave de API                            |
| Gemini     | Proibido: usar o login do Gemini CLI em outro programa pode suspender a conta ([regras](https://github.com/google-gemini/gemini-cli/blob/HEAD/docs/resources/tos-privacy.md)). Use uma chave de API             |
| Grok       | A xAI só anunciou para apps parceiros, como o [OpenCode](https://grok.com/news/grok-opencode)                                                                                                                   |

- O acesso ao ChatGPT fica em `chatgpt.json`, na pasta de dados do app, legível só pelo
  seu usuário, como as chaves de API. Não entra em exportação, backup nem sincronia:
  cada computador conecta a própria conta.
- **Desconectar** apaga o acesso daqui e pede à OpenAI para encerrá-lo. O OpenRouter não
  tem esse pedido: apague a chave no site dele.
- Os resumos continuam pedindo a sua autorização antes de enviar qualquer conversa.

Tela: [Nuvem](docs/fork/nuvem.png).

## Slack e agentes

Em **Nuvem > Slack e agentes** você conecta os lugares que recebem resumos, decisões e
tarefas. Eles aparecem em **Compartilhar**, e cada envio é um clique: nada vai sozinho, e
só vai o texto que está na tela.

- **Slack:** um _incoming webhook_, que publica num canal só. O botão **Criar no Slack**
  abre a página do Slack com o app já preenchido; ele só pode publicar, não lê nada.
  Para outro canal, crie outro webhook. A empresa pode exigir um administrador
  ([Slack](https://docs.slack.dev/messaging/sending-messages-using-incoming-webhooks/)).
- **Agente:** qualquer endereço que receba um POST em JSON
  (`{"source": "Vozerio", "title": …, "text": …}`), com uma chave opcional no cabeçalho
  `Authorization: Bearer`. O [Grok Bot](https://docs.grok.com/grok-bot/routine-triggers)
  recebe assim, numa rotina com o gatilho Webhook. O Vozerio não lê a resposta do agente.

Quem tem o endereço consegue publicar lá. Por isso ele fica em `destinations.json`, na
pasta de dados do app, legível só pelo seu usuário, fora de exportação, backup, sincronia
e registro. **Remover** apaga daqui; para cancelar o endereço, apague-o no serviço.

Se o serviço não responder, o Vozerio não tenta de novo sozinho, porque a mensagem
poderia sair duas vezes.

Tela: [enviar](docs/fork/enviar.png).

## Usar com o iPhone

Fica em **Painel > iPhone**. São duas chaves, desligadas de fábrica:

- **Transcrever gravações do iPhone**: o Vozerio olha uma pasta do iCloud Drive a
  cada 15 segundos (sugestão: `Handy/Gravações`), transcreve cada áudio novo e
  separa as vozes, um por vez. Nunca move nem apaga o original.
- **Salvar transcrições para o iPhone**: cada arquivo transcrito ou gravação com
  vozes separadas vira um `.txt` em `Handy/Transcrições`, com data, título e
  nomes das pessoas no nome do arquivo. Os ditados só entram se a terceira
  chave for ligada (um arquivo por dia).

No iPhone: Gravador > ⋯ na gravação > **Salvar em Arquivos** > iCloud Drive >
Handy > Gravações.

Regras que vale saber:

- O Mac precisa estar ligado, com o Vozerio aberto e um modelo escolhido.
- Arquivo editado no iPhone não é sobrescrito; arquivo apagado lá não volta;
  apagar a transcrição no Histórico do Vozerio apaga a cópia (se não foi editada).
- Áudio que o Vozerio não lê é convertido pelo `afconvert` do próprio macOS.
- As pastas ficam em `iphone.json`, fora da exportação de dados: ligue em um
  Mac só, senão os dois transcrevem o mesmo áudio.

## Mover a barra de gravação

- **Arraste** a barra por qualquer parte dela, menos os botões. A posição fica salva.
- **Duplo clique** nela, ou escolher de novo Topo ou Base nas configurações,
  devolve a barra ao lugar padrão.
- Com mais de uma tela, a barra continua aparecendo na tela em que está o
  cursor, no mesmo ponto relativo. Por isso desconectar um monitor não a perde.
- Na metade de cima da tela o texto ao vivo abre para baixo; na de baixo, para
  cima. A barra nunca sai da tela.
- No Linux com Wayland o sistema não deixa escolher a posição, então não há
  arrasto.
- A posição fica em `overlay_position.json`, fora da exportação de dados.

## Parar pela barra de gravação

O botão redondo e colorido, à esquerda da barra, para a gravação e segue para a
transcrição, como o atalho. Vale para qualquer gravação de ditado, também a que
começou com pós-processamento. O **X**, à direita, continua **descartando** a
gravação. O botão fica cinza até o microfone começar a captar.

## Texto ao vivo

- **Clique na barra** enquanto grava: abre uma janela com o texto da gravação.
  Em cinza, o que ainda pode mudar; em preto, o que já está pronto. Numa
  chamada, use **Ver o texto** no aviso. O **–** minimiza a janela sem
  parar a gravação; **Mostrar o texto ao vivo**, no menu do ícone do Vozerio,
  traz de volta.
- **Final rápido:** a gravação é transcrita em pedaços de cerca de 30 segundos
  enquanto acontece. Ao parar, falta só o último pedaço, e não a reunião
  inteira. Se o computador não acompanhar, a janela mostra o atraso, e o resto
  termina depois de parar.
- **Não perde a reunião:** depois de 30 segundos, o áudio de um ditado também é
  gravado no disco, a cada 5 segundos. Se o Vozerio fechar no meio, a gravação
  aparece no Histórico como **Gravação recuperada** quando ele abrir de novo.
- **Cancelar** (Esc ou o X) uma gravação com 2 minutos ou mais de fala não a
  apaga: ela vai para o Histórico, sem colar o texto. As curtas são descartadas,
  como antes.
- **Atalho ou aviso de chamada:** pelo atalho, o Vozerio grava só o microfone. Com
  fone de ouvido, a voz dos outros não entra. Pelo aviso de chamada, ele grava
  também o som do Mac.
- **Desligar:** Avançado > **Transcrever Durante a Gravação**. Ligado, gasta mais
  bateria enquanto grava.
- Os pedaços ficam na tabela `live_pieces` do `dashboard.db`, e a separação de
  vozes os aproveita em vez de transcrever de novo.

## Ocultar no compartilhamento de tela

- O texto ao vivo, o cartão da chamada e a barra de gravação continuam na sua tela,
  mas ficam fora do compartilhamento, da gravação de tela e das capturas. Vem
  ligado.
- **Desligar:** o olho no topo da janela do texto ao vivo, ou Avançado >
  **Ocultar no Compartilhamento de Tela**. Vale na hora, mesmo no meio de um
  compartilhamento. Desligue também para tirar uma captura dessas janelas.
- A **janela principal** do Vozerio não é ocultada.
- Quem esconde é o sistema (`sharingType` no macOS, `SetWindowDisplayAffinity` no
  Windows). O Linux não tem isso, e a opção não aparece nele. Antes de uma reunião
  importante, confira com um compartilhamento de teste: um app pode capturar a tela
  de outro jeito.

## Animação da barra de gravação

Em **Avançado > Animação da Gravação** há seis opções: Barras (a original),
Onda, Espectro, Esfera, Pontos e Brilho. Cada uma tem um movimento para quando o
Vozerio escuta, que segue o volume da voz, e outro para quando processa. A escolha
vale a partir da próxima gravação e fica só neste computador. Para criar outra,
acrescente o nome em `ANIMATIONS` (`src/fork/overlay/look.ts`), os dois desenhos
em `animations.tsx` e o texto em `src/fork/i18n.ts`.

**Cores da Animação** tem o Azul da marca e três combinações de duas cores: Oceano, Pôr
do sol e Aurora. Cada uma tem um par para o tema claro e outro para o escuro, em
`src/fork/overlay/colors.css`. O Azul substituiu o Rosa do Handy: quem tinha o
Rosa salvo passa a ver o Azul.

**Palavras da Barra** troca o texto da barra. "Enquanto escuta" aparece ao lado
da animação; "Enquanto processa" entra no lugar de "Transcrevendo...". Várias
palavras separadas por vírgula se revezam a cada 2 segundos, e as longas são
cortadas com reticências. Em branco, fica como no Handy original. O aviso de
modelo carregando sempre aparece. Isso não mexe nas palavras personalizadas da
transcrição.

## Prompts do pós-processamento

Em **Pós-Processamento**, abaixo do editor de prompts do Vozerio:

- **Prompts prontos**, um por finalidade, para ditados em português. **Usar**
  acrescenta o prompt à sua lista e o seleciona; os seus não mudam. Depois ele é
  um prompt comum: dá para editar, renomear e excluir. Os textos ficam em
  `src/fork/prompts/templates/`.
- **Testar o prompt** roda o prompt selecionado num texto, sem colar nada. Usa o
  mesmo provedor do ditado: com um serviço externo, o texto vai para ele.
- **Troca rápida**: ícone do Vozerio > **Prompt**, sem abrir as configurações.
  Aparece com o pós-processamento ligado e pelo menos dois prompts.

Telas: [prompts](docs/fork/prompts.png), [as duas etapas](docs/fork/etapas.png).

**Transcrever ou pós-processar.** O topo da tela explica as duas etapas e mostra
o atalho de cada uma. Na barra de gravação, a segunda etapa aparece como
"Reescrevendo com IA..." (antes, "Processando..."). Chamadas gravadas pelo Vozerio
não passam pelo pós-processamento.

**Nomes** (`src-tauri/src/fork/names.rs`): quando a limpeza troca um nome por uma
grafia parecida, o nome do texto original volta. Contam como nomes as palavras
personalizadas e as palavras de 4 letras ou mais com maiúscula no meio da frase.
Traduções ficam de fora. Um nome que já veio errado da transcrição só se corrige
com as palavras personalizadas.

**Textos longos** (`src-tauri/src/fork/long_text.rs`):

- O tempo máximo é de 1 minuto a cada 3.000 caracteres (uns 3 minutos e meio de
  fala), até 4 minutos.
- Com um modelo neste computador, um texto que falha inteiro é refeito em partes,
  cortadas no fim das frases. Se uma parte falha, sai o texto original. Um prompt
  de e-mail ou ata pode então repetir a saudação ou os títulos em cada parte.
- Com um modelo neste computador, acima de 12.000 caracteres (uns 15 minutos) o
  texto sai na hora, como foi transcrito, com um aviso que indica o Resumo.
- Com um serviço na internet não há limite de tamanho, só o de tempo.

**Apple Intelligence.** O Handy oficial pede a resposta dentro de um campo
estruturado. O fork pede texto simples, põe o ditado entre marcas e usa sempre a
resposta mais provável (o mesmo ditado dá o mesmo resultado).
Medido num MacBook Air com macOS 27.2, em 60 ditados de teste, 20 deles escritos
depois de os prompts estarem prontos:

| Prompt e modo                  | Texto idêntico | Só as palavras | Só os 20 novos | Tempo       |
| ------------------------------ | -------------- | -------------- | -------------- | ----------- |
| Prompt longo, modo do Handy    | 11%            | 47%            | 52%            | 1,7 a 2,6 s |
| Prompt longo, modo do fork     | 38%            | 48%            | 35%            | 1,5 s       |
| **Ditado limpo**, modo do fork | 62%            | 68%            | 60%            | 0,9 s       |

"Só as palavras" ignora maiúsculas e pontuação. O modelo da Apple ainda erra
muito, e às vezes muda o conteúdo: num teste, "quinze de maio" virou 25/05. Nas
autocorreções e em pedidos ditados ("responde só com sim") ele também falha.
Para textos importantes, confira ou use um modelo maior.

O teste é `scripts/fork-prompt-bench/bench.swift` (num Mac com Apple
Intelligence). Mudou um prompt? Rode de novo antes de publicar.

**Outros modelos.** Os mesmos 60 ditados, com o prompt Ditado limpo, em 23/12/2026
(modelos em 4 bits no llama.cpp, no Linux; a linha da Apple é a do teste acima):

| Modelo                      | Arquivo | Só as palavras | Só os 20 novos |
| --------------------------- | ------- | -------------- | -------------- |
| **Gemma 4 E4B**             | 5,0 GB  | 95%            | 90%            |
| Gemma 4 E4B, modo do Custom | 5,0 GB  | 88% a 90%      | 85%            |
| Gemma 4 12B                 | 7,0 GB  | 88%            | 95%            |
| GPT-OSS 20B, modo do Custom | 12,1 GB | 85%            | 85%            |
| Qwen3.5 4B                  | 2,7 GB  | 83%            | 85%            |
| Qwen3.5 9B                  | 5,7 GB  | 83%            | 85%            |
| Gemma 4 E2B                 | 3,1 GB  | 75%            | 70%            |
| Ministral 3 8B              | 5,2 GB  | 75%            | 85%            |
| Apple Intelligence          | nenhum  | 68%            | 60%            |
| LFM3 1.7B                   | 1,1 GB  | 33%            | 30%            |

"Modo do Custom" é o pedido que o Handy faz ao provedor Custom, que é o do Ollama
e do LM Studio: uma mensagem só, com a variação normal do modelo. As outras
linhas usam o modo do fork para a Apple. São 60 ditados: diferenças de 2 ou 3
acertos não querem dizer nada. Os tempos no Mac não foram medidos.

`python3 scripts/fork-prompt-bench/bench.py <endereço> <modelo>` faz o teste em
qualquer servidor compatível com a OpenAI, no modo do Custom, e mede o tempo.

## Sugestões

Ficam todas em **Painel > Sugestões**, que só aparece quando há alguma, e também onde
cada uma se usa. O ✓ aceita, o ✕ recusa (com **Desfazer** logo em seguida), e nada muda
sem você aceitar. Cada sugestão mostra o motivo e, se foi algo dito, o trecho para ouvir.

| Sugestão                   | De onde vem                                                                                                                                                                                            | Também em                                    |
| -------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | -------------------------------------------- |
| Nome de uma voz            | A pessoa disse ("aqui é a Marina"), foi chamada pelo nome (com três vozes ou mais, pelo menos duas vezes) ou a voz parece a de alguém que você já nomeou (só no Mac)                                   | Transcrições > Pessoas e Participantes       |
| Responsável por uma tarefa | Na conversa, alguém se ofereceu ("eu envio o contrato"), aceitou um pedido ("pode deixar") ou foi citado ("a Marina vai enviar"). Só para tarefas abertas sem responsável, e só com vozes que têm nome | Tarefas                                      |
| Incluir uma palavra        | Um nome que saiu escrito de mais de um jeito ("Vozerio", "Vazeril") nos últimos 180 dias. Nomes de pessoas e etiquetas que você digitou contam como a grafia certa                                     | Avançado, abaixo das Palavras Personalizadas |
| Remover uma palavra        | Repete outra ("Whats App", "WhatsApp"), ou não apareceu em 30 dias e pelo menos 20 transcrições. Os 30 dias contam de quando o Vozerio viu a palavra na lista pela primeira vez                        | Avançado                                     |

- São regras em português e inglês, não um modelo de linguagem: não custam nada, não
  mandam texto para fora e funcionam sem configurar os resumos.
- Na dúvida entre duas pessoas, não sugere ninguém. Por isso muitas vozes e tarefas
  ficam sem sugestão.
- Tirar o nome de uma voz conta como recusa: ele não volta a ser sugerido para ela.
- As recusas valem só neste computador, não passam pela sincronia, e somem quando a
  conversa é apagada.

Tela: [sugestões](docs/fork/sugestoes.png).

## Resumos e etiquetas

Resumir exige um modelo de linguagem, e os resumos vêm **desligados**. Em
**Configurar**, ao lado do botão de resumir, você escolhe quem escreve:

| Opção                                     | Para onde vai o texto                       | Custo                 |
| ----------------------------------------- | ------------------------------------------- | --------------------- |
| Apple Intelligence (chip Apple, macOS 26) | Fica no Mac                                 | Nenhum                |
| Custom com um servidor local (Ollama…)    | Fica no computador                          | Nenhum                |
| OpenAI, Anthropic, Groq, OpenRouter…      | Sai para o serviço escolhido, com sua chave | O que o serviço cobra |

- A chave e o modelo são os mesmos do pós-processamento do Vozerio, mas a escolha
  do provedor é separada: ligar um não liga o outro.
- **Autorização.** Um serviço externo só recebe texto depois que você marca a
  autorização para aquele endereço. A checagem fica em `ai.rs`, junto do envio:
  se o endereço ou o provedor mudar, o app pede de novo. Modelos `-cloud` do
  Ollama contam como externos, mesmo pelo endereço local.
- **Gasto.** Nada roda sem você clicar. O app mostra uma estimativa de tokens
  antes, e cada resumo diz quem o escreveu e se o texto saiu do computador. O
  resumo da semana reaproveita os resumos das conversas; das que não têm, lê só
  os primeiros 1.500 caracteres.
- **Automático (opcional, desligado).** Resume sozinho as conversas novas com
  150 palavras ou mais. Trocar de provedor desliga.
- **Chamadas longas** vão em partes (6 mil caracteres na Apple Intelligence, 9 mil
  num servidor local). Num serviço externo, até 100 mil caracteres vão de uma vez:
  uma reunião de 1h20 cabe inteira. As decisões e tarefas de cada parte são
  juntadas pelo Vozerio, não pelo modelo, que ao juntar perdia itens; ele só
  escreve o texto de abertura. A tela mostra em que parte está.
- Uma parte que o modelo recusa é refeita em duas metades. Se ainda falhar, o
  resumo sai com as outras e avisa quantos trechos ficaram de fora. Se faltar
  metade da conversa, dá erro em vez de um resumo pela metade.
- **Qual modelo usar numa chamada longa.** Medido numa reunião inventada de 1h20
  (67 mil caracteres, 7 decisões e 11 tarefas no meio de conversa fiada), uma vez
  cada. Só conta como acerto o item com data, hora, valor, responsável e
  sentido certos. "A mais" são itens que não são decisão, ou que repetem outro:

  | Modelo                    | Decisões | Tarefas  | A mais | Tempo                  |
  | ------------------------- | -------- | -------- | ------ | ---------------------- |
  | Apple Intelligence, antes | 0 de 7   | 10 de 11 | 28     | 2 min (MacBook Air M4) |
  | Apple Intelligence, agora | 5 de 7   | 11 de 11 | 19     | 1 min (MacBook Air M4) |
  | Gemma 4 E4B, agora        | 7 de 7   | 10 de 11 | 5      | não medido num Mac     |

  Por isso o app sugere um modelo maior antes de resumir uma conversa longa com a
  Apple. Para repetir: `scripts/fork-summary-bench/bench.py`. Os relatórios
  medidos estão em `results/`, e `--score` dá a nota de um deles sem usar modelo.

- O resumo sai no idioma do app. Se a conversa mudar (texto, nomes das vozes),
  ele aparece como desatualizado. Apagar a conversa no Histórico apaga o resumo
  dela e o da semana em que ela está; as etiquetas ficam, com os números.

Etiquetas não usam modelo nenhum e ficam em `dashboard.db`, então vão junto na
exportação de dados para outro computador.

**Compartilhar.** O botão **Compartilhar**, no resumo de uma conversa ou da semana,
mostra o texto que vai sair, com resumo, assuntos, decisões e tarefas, para você
conferir e mudar. Depois:

- **Copiar:** cola formatado em e-mails e documentos, e com `*negrito*` no WhatsApp.
- **Abrir no e-mail:** abre um rascunho no seu app de e-mail, sem destinatário.
- **Salvar arquivo:** um `.txt`.

- **Enviar para:** um canal do Slack ou um agente que você conectou (veja
  [Slack e agentes](#slack-e-agentes)).

A lista filtrada da aba **Tarefas** tem o mesmo botão. Nada sai sem um clique. O que você mudou em **Tarefas** (texto, prazo, feita, fora
da lista) aparece no resumo e no que é compartilhado. O texto da conversa não vai junto.

## Tarefas e decisões

A aba **Tarefas** junta as tarefas e decisões dos resumos de todas as conversas.
Sem resumo, uma conversa não tem tarefas na lista.

- **Conversas sem resumo:** a aba conta as dos últimos 30 dias com 150 palavras
  ou mais e oferece resumir todas, uma por vez, mostrando antes quantos tokens
  lê e para onde o texto vai. Valem o provedor e a autorização dos resumos.
- **Responsável e prazo** saem da frase da tarefa ("Ana envia a arte até sexta").
  Quem calcula a data é o Vozerio, a partir do dia da conversa: "sexta" é a próxima
  sexta; "semana que vem" é a sexta dela; "fim do mês" é o último dia. O que não
  vira data ("quando der") fica sem prazo.
- **Modelos neste computador** leem a conversa uma segunda vez, só atrás de
  decisões e tarefas, porque os pequenos deixam algumas de fora do resumo. O resumo demora
  mais. Com um serviço externo há uma leitura só, para não dobrar o custo.
- **Nomes:** o responsável usa o nome dado à voz. Dar nome à "Pessoa 2" depois do
  resumo já troca o nome na lista.
- **Editar:** marque como feita, mude o texto, o responsável ou o prazo, ou tire da
  lista. Filtros por situação, responsável e etiqueta, busca e **Copiar lista**.
- **Resumir de novo não desfaz o que você mudou.** Um item alterado toma o lugar do
  parecido no resumo novo. Se nenhum se parece, ele continua na lista. Como a
  comparação é pelas palavras, uma tarefa escrita de outro jeito pode aparecer
  repetida.
- **Resumos antigos**, feitos antes desta aba, também entram, mas podem ter menos
  tarefas. Resuma de novo para achar as que faltam.
- Apagar a conversa apaga as tarefas dela. As alterações vão no backup e na
  sincronia; se os dois computadores mudarem a mesma tarefa, vale a última.

Tela: [tarefas](docs/fork/tarefas.png).

## Perguntar às conversas

Na aba **Perguntar**, escreva (ou dite) uma pergunta. A resposta traz números, e
cada número abre a conversa no momento em que aquilo foi dito.

- **Como funciona:** o Vozerio procura os trechos neste computador, por palavras, e
  só esses trechos vão para o modelo. Encontra outras formas da palavra
  ("combinamos", "combinado") e dá valor ao título, às pessoas e às etiquetas da
  conversa. Se faltar uma palavra da pergunta, pede ao modelo sinônimos e procura
  de novo.
- **Quem escreve:** o mesmo modelo dos resumos, com a mesma autorização. Com um
  serviço externo, vão a pergunta e até 20 mil caracteres de trechos (uns 6 mil
  tokens). Com um modelo neste computador, nada sai.
- **Sem modelo**, a aba mostra só os trechos encontrados.
- **Período:** "ontem", "semana passada", "mês passado" e "últimos 10 dias" limitam
  a busca; "na última reunião com o Paulo" olha só essa. A tela diz quando limitou.
- **Limites:** a resposta lê trechos, não conversas inteiras. Para saber tudo o que
  houve numa reunião longa, use o Resumo dela. Os resumos em dia entram na busca.
  Cada pergunta é independente: "e o prazo?" não lembra a anterior.
- Perguntas e respostas não são gravadas: somem ao fechar o Vozerio.

Tela: [perguntar](docs/fork/perguntar.png).

## Puxar atualizações do Handy oficial

```bash
git remote add upstream https://github.com/cjpais/Handy.git   # uma vez
git fetch upstream
git checkout main
git merge upstream/main
# Se houver conflito, quase sempre é em uma das linhas "Fork" acima.
# Em src/bindings.ts, aceite a versão do upstream e rode `bun run tauri dev`
# para regenerar o arquivo.
git push origin main
```

O README do Handy fica em `docs/HANDY.md`. Se o merge der conflito no `README.md`,
fique com o nosso e leve as mudanças para lá.

Este repositório não é um fork do GitHub, então não há botão Sync fork:
use os comandos acima.

## Gerar instaladores

Em **Actions > Fork Release > Run workflow** (ou enviando commits para a
branch `fork-release`), o GitHub compila o app para macOS (chip Apple e Intel) e Windows e
publica os arquivos na página **Releases**.

- A versão é a do Handy oficial com o número da execução no patch
  (0.10.3, execução 7 = 0.10.3007), para cada build ser mais nova que a anterior.
- `src-tauri/tauri.fork.conf.json` é somado ao `tauri.conf.json` só nesse build:
  aponta o atualizador para as Releases deste repositório (assim o app nunca se
  "atualiza" para o Handy oficial e perde o Painel) e tira a assinatura do
  Windows, que usa credenciais do autor original.
- O app de Mac não é notarizado pela Apple: na primeira vez, clique com o botão
  direito no Vozerio > Abrir, ou libere em Ajustes do Sistema > Privacidade e
  Segurança.
- Se faltar uma parte (por exemplo, o GitHub cancelar os jobs de Mac por falta
  de máquinas), a Release fica como rascunho. Veja
  [APRENDIZADOS.md](docs/fork/APRENDIZADOS.md#instaladores-e-versões).
- Atualização automática: veja a seção abaixo.

## Atualização automática

Quando sai uma versão nova em Releases, o Vozerio mostra um aviso com o que
mudou e os botões **Atualizar e reiniciar** e **Depois**. Aceitando, ele
baixa, instala e abre de novo sozinho (`src/fork/update/UpdatePrompt.tsx`).
Ele confere ao abrir e a cada 4 horas, e respeita a opção do Vozerio de procurar
atualizações.

O aviso lista os commits desde a versão anterior (a partir da 0.10.3009).
Para procurar na hora, use **Verificar atualizações** no rodapé ou no menu do
ícone. Já está ligado neste repositório desde a 0.10.3006, que foi a última a
ser instalada à mão.

Como foi ligado, uma vez só (não repita):

1. **Chaves.** O workflow `Fork Keys` (`.github/workflows/fork-keys.yml`)
   cria as chaves dentro do GitHub, sem passar por ninguém: a chave que assina
   as atualizações e um certificado próprio para o app de Mac. Elas saem como
   um arquivo `FORK_KEYS` para baixar na página da execução (some em 1 dia).
2. **Segredo.** Em Settings > Secrets and variables > Actions > New repository
   secret, crie o segredo `FORK_KEYS` e cole o conteúdo inteiro do arquivo.
   Depois apague o arquivo baixado e, na página da execução, o artifact
   (ícone de lixeira). Faça isso antes de deixar o repositório público.
3. **Downloads públicos.** O app baixa a atualização sem login, então as
   Releases precisam estar num repositório público.

Com o segredo, o próximo build de `fork-release` assina tudo e publica o
`latest.json` que o app consulta. O certificado do Mac não é da Apple (o
primeiro uso ainda pede "Abrir" com o botão direito), mas mantém a mesma
identidade do app entre versões, então o macOS **não** pede de novo
Microfone e Acessibilidade a cada atualização. Sem ele, o app é assinado
"ad-hoc" e o macOS trata cada versão como um app novo.

Não gere chaves novas depois que estiver em uso: apps já instalados só aceitam
atualizações assinadas pela chave atual.

O workflow "Main Branch Build" do upstream falha neste repositório porque
depende dos certificados do autor original; pode ser desativado em
Actions > Main Branch Build > Disable workflow.

## Levar o Vozerio para outro computador

Para usar os dois ao mesmo tempo, prefira a [sincronia](#backup-e-sincronia).
Para mudar de computador de uma vez, com gravações e configurações:

1. Instale o Vozerio deste fork no outro computador (página **Releases**).
2. No computador atual: **Painel > Seus dados > Exportar dados…**. Isso cria
   uma pasta `Handy-dados-<data>` com histórico, gravações, registro do Painel e
   configurações (os modelos ficam de fora; o Vozerio baixa de novo).
3. Leve a pasta (AirDrop, pendrive, iCloud Drive) e, no outro computador, use
   **Painel > Seus dados > Importar dados…**. O Vozerio troca os dados e reinicia;
   o que havia antes fica em `backups-before-import/` dentro da pasta de dados
   do app (no Mac, `~/Library/Application Support/com.pais.handy`).

As permissões do macOS (Microfone e Acessibilidade) são por computador: o
Vozerio pede de novo na primeira vez.
