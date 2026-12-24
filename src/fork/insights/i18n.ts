// Texts of the summaries and tags, next to the ones in ../i18n.ts.
import i18n from "@/i18n";
import { withAppName } from "@/fork/brand/name";

const en = {
  summary: {
    title: "Summary",
    make: "Summarize",
    remake: "Summarize again",
    remove: "Delete summary",
    writing: "Writing the summary…",
    writingHint: "You can keep using Handy meanwhile.",
    none: "No summary yet.",
    topics: "Subjects",
    decisions: "Decisions",
    tasks: "Tasks",
    more: "More options",
    copyFailed: "Couldn't copy.",
    stayed: "stayed on this computer",
    sentTo: "text sent to {{host}}",
    outdated: "The conversation has changed since this summary.",
    check: "Written by a language model; check what matters.",
    cost: "Reads about {{tokens}} tokens",
    costSent: "Sends about {{tokens}} tokens to {{host}}",
  },
  share: {
    action: "Share",
    title: "Share summary",
    hint: "Nothing leaves until you choose. Check the text and say where it goes.",
    text: "Text to share",
    marks:
      "The asterisks turn into bold in WhatsApp and Slack and don't show in e-mails.",
    copy: "Copy",
    copied: "Copied. Paste it in WhatsApp, an e-mail or a document.",
    mail: "Open in e-mail",
    mailOpened: "Draft opened in your mail app. You choose who gets it.",
    mailFailed: "Couldn't open the mail app. Copy the text instead.",
    save: "Save file…",
    subject: "Summary: {{title}}",
    done: "done",
    close: "Close",
  },
  long: {
    part: "Reading part {{part}} of {{parts}}…",
    advice:
      "This is a long conversation. Apple Intelligence finds the essentials, but may list things that weren't decided and miss some that were. A bigger model, such as Gemma 4 in Ollama, gets more right and also runs on this Mac.",
    choose: "Choose another model",
    unread_one:
      "The model couldn't read {{count}} part of this conversation, so nothing here is from it.",
    unread_other:
      "The model couldn't read {{count}} parts of this conversation, so nothing here is from them.",
  },
  week: {
    title: "Week in review",
    subject: "Week of {{days}}",
    description:
      "The week's main subjects, decisions and tasks. Conversations that already have a summary go in by their summary; the others, by how they start.",
    previous: "Previous week",
    next: "Next week",
    make: "Summarize the week",
    empty: "No conversations in this week.",
    none_one: "{{count}} conversation, no summary yet.",
    none_other: "{{count}} conversations, no summary yet.",
    outdated: "The week's conversations have changed since this summary.",
  },
  ai: {
    title: "Who writes the summaries",
    description:
      "Summaries need a language model. Nothing is read or sent until you choose one.",
    change: "Set up",
    off: "Off",
    onThisComputer: "{{name}} (on this computer)",
    goesTo: "{{name}} (sends to {{host}})",
    provider: "Model provider",
    model: "Model",
    key: "API key",
    url: "Address",
    shared: "Same key and model as Handy's post-processing.",
    local: "The text stays on this computer.",
    apple:
      "Free, on this Mac. Needs macOS 26 with Apple Intelligence turned on. Long conversations are read in parts.",
    leaves:
      "With this provider, the text of the conversations you summarize, and the passages found for your questions, leave this computer and go to {{host}}, which may charge for it.",
    allow: "I agree to send my conversations to {{host}}",
    auto: "Summarize new long conversations by itself",
    autoLocal: "From 150 words on. Runs on this computer.",
    autoSent: "From 150 words on. Each one is sent to {{host}} without asking.",
    autoFailed: "The last automatic summary failed: {{error}}",
    error: {
      not_configured: "Choose who writes the summaries first.",
      no_model: "Choose a model.",
      no_key: "Enter the API key.",
      needs_consent: "Allow sending the text first.",
      apple_unavailable:
        "Apple Intelligence isn't available. Turn it on in System Settings (macOS 26 or newer, Apple chip).",
      no_text: "There's no text to summarize.",
      busy: "This summary is already being written.",
      timeout: "The model took too long to answer.",
      too_long: "The text is too long for this model.",
      empty_answer: "The model gave no usable answer. Try again.",
      chatgpt_sign_in: "Connect your ChatGPT account.",
      chatgpt_limit:
        "The limit of your ChatGPT plan for this app was reached. See ChatGPT > Settings > Usage.",
      chatgpt_not_eligible:
        "This ChatGPT account can't use its plan in other apps. It takes a Plus or Pro plan.",
      chatgpt_unavailable: "ChatGPT is unavailable right now. Try again soon.",
      chatgpt_cut: "ChatGPT's answer was cut short. Try again.",
    },
  },
  tags: {
    title: "Tags",
    add: "Add tag…",
    addLabel: "Add a tag (client, project…)",
    remove: "Remove tag {{name}}",
    any: "Any tag",
    untagged: "Without tags",
    filter: "Tag",
    manage: "Manage tags",
    done: "Done",
    rename: "Name of tag {{name}}",
    delete: "Delete",
    deleteConfirm: "Delete from all",
    uses_one: "{{count}} conversation",
    uses_other: "{{count}} conversations",
    taken: "There's already a tag with this name.",
    breakdown: "By tag",
    breakdownHint: "Click a tag to see its conversations.",
  },
};

const pt: typeof en = {
  summary: {
    title: "Resumo",
    make: "Resumir",
    remake: "Resumir de novo",
    remove: "Apagar resumo",
    writing: "Escrevendo o resumo…",
    writingHint: "Você pode continuar usando o Handy enquanto isso.",
    none: "Ainda sem resumo.",
    topics: "Assuntos",
    decisions: "Decisões",
    tasks: "Tarefas",
    more: "Mais opções",
    copyFailed: "Não deu para copiar.",
    stayed: "ficou neste computador",
    sentTo: "texto enviado para {{host}}",
    outdated: "A conversa mudou depois deste resumo.",
    check: "Escrito por um modelo de linguagem; confira o que for importante.",
    cost: "Lê cerca de {{tokens}} tokens",
    costSent: "Envia cerca de {{tokens}} tokens para {{host}}",
  },
  share: {
    action: "Compartilhar",
    title: "Compartilhar resumo",
    hint: "Nada sai até você escolher. Confira o texto e diga para onde ele vai.",
    text: "Texto para compartilhar",
    marks:
      "Os asteriscos viram negrito no WhatsApp e no Slack e não aparecem no e-mail.",
    copy: "Copiar",
    copied: "Copiado. Cole no WhatsApp, num e-mail ou num documento.",
    mail: "Abrir no e-mail",
    mailOpened:
      "Rascunho aberto no seu app de e-mail. Você escolhe quem recebe.",
    mailFailed: "Não deu para abrir o app de e-mail. Copie o texto.",
    save: "Salvar arquivo…",
    subject: "Resumo: {{title}}",
    done: "feita",
    close: "Fechar",
  },
  long: {
    part: "Lendo a parte {{part}} de {{parts}}…",
    advice:
      "Esta conversa é longa. A Apple Intelligence acha o principal, mas pode listar o que não foi decidido e deixar passar o que foi. Um modelo maior, como o Gemma 4 no Ollama, acerta mais e também roda neste Mac.",
    choose: "Escolher outro modelo",
    unread_one:
      "O modelo não conseguiu ler {{count}} trecho desta conversa; nada aqui veio dele.",
    unread_other:
      "O modelo não conseguiu ler {{count}} trechos desta conversa; nada aqui veio deles.",
  },
  week: {
    title: "Resumo da semana",
    subject: "Semana de {{days}}",
    description:
      "Os principais assuntos, decisões e tarefas da semana. Conversas que já têm resumo entram pelo resumo; as outras, pelo começo do texto.",
    previous: "Semana anterior",
    next: "Próxima semana",
    make: "Resumir a semana",
    empty: "Nenhuma conversa nesta semana.",
    none_one: "{{count}} conversa, ainda sem resumo.",
    none_other: "{{count}} conversas, ainda sem resumo.",
    outdated: "As conversas da semana mudaram depois deste resumo.",
  },
  ai: {
    title: "Quem escreve os resumos",
    description:
      "Os resumos precisam de um modelo de linguagem. Nada é lido nem enviado até você escolher um.",
    change: "Configurar",
    off: "Desligado",
    onThisComputer: "{{name}} (neste computador)",
    goesTo: "{{name}} (envia para {{host}})",
    provider: "Provedor do modelo",
    model: "Modelo",
    key: "Chave de API",
    url: "Endereço",
    shared: "A mesma chave e o mesmo modelo do pós-processamento do Handy.",
    local: "O texto fica neste computador.",
    apple:
      "De graça, neste Mac. Precisa do macOS 26 com a Apple Intelligence ligada. Conversas longas são lidas em partes.",
    leaves:
      "Com este provedor, o texto das conversas que você resumir e os trechos encontrados para suas perguntas saem deste computador e vão para {{host}}, que pode cobrar por isso.",
    allow: "Concordo em enviar minhas conversas para {{host}}",
    auto: "Resumir sozinho as conversas novas e longas",
    autoLocal: "A partir de 150 palavras. Roda neste computador.",
    autoSent:
      "A partir de 150 palavras. Cada uma é enviada para {{host}} sem perguntar.",
    autoFailed: "O último resumo automático falhou: {{error}}",
    error: {
      not_configured: "Escolha primeiro quem escreve os resumos.",
      no_model: "Escolha um modelo.",
      no_key: "Preencha a chave de API.",
      needs_consent: "Autorize primeiro o envio do texto.",
      apple_unavailable:
        "A Apple Intelligence não está disponível. Ligue nos Ajustes do Sistema (macOS 26 ou mais novo, chip Apple).",
      no_text: "Não há texto para resumir.",
      busy: "Este resumo já está sendo escrito.",
      timeout: "O modelo demorou demais para responder.",
      too_long: "O texto é longo demais para este modelo.",
      empty_answer:
        "O modelo não deu uma resposta aproveitável. Tente de novo.",
      chatgpt_sign_in: "Conecte a sua conta do ChatGPT.",
      chatgpt_limit:
        "O limite do seu plano do ChatGPT para este app acabou. Veja em ChatGPT > Configurações > Uso.",
      chatgpt_not_eligible:
        "Esta conta do ChatGPT não pode usar o plano em outros apps. É preciso o plano Plus ou Pro.",
      chatgpt_unavailable:
        "O ChatGPT está indisponível agora. Tente de novo daqui a pouco.",
      chatgpt_cut: "A resposta do ChatGPT veio cortada. Tente de novo.",
    },
  },
  tags: {
    title: "Etiquetas",
    add: "Nova etiqueta…",
    addLabel: "Adicionar etiqueta (cliente, projeto…)",
    remove: "Tirar a etiqueta {{name}}",
    any: "Qualquer etiqueta",
    untagged: "Sem etiqueta",
    filter: "Etiqueta",
    manage: "Gerenciar etiquetas",
    done: "Pronto",
    rename: "Nome da etiqueta {{name}}",
    delete: "Apagar",
    deleteConfirm: "Apagar de todas",
    uses_one: "{{count}} conversa",
    uses_other: "{{count}} conversas",
    taken: "Já existe uma etiqueta com esse nome.",
    breakdown: "Por etiqueta",
    breakdownHint: "Clique numa etiqueta para ver as conversas dela.",
  },
};

for (const [lang, insights] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(
    lang,
    "translation",
    withAppName({ fork: { insights } }),
    true,
    false,
  );
}
