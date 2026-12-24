// Texts of the Cloud and accounts tab, and of the badge other screens use.
import i18n from "@/i18n";
import { withAppName } from "@/fork/brand/name";

const en = {
  tab: "Cloud",
  title: "What runs where",
  verdict: {
    none: "Everything runs on this computer.",
    paused: "Nothing goes to the cloud right now.",
    some_one: "{{count}} task sends text to the cloud.",
    some_other: "{{count}} tasks send text to the cloud.",
  },
  audio: "Your audio is never sent to an AI service, only text.",
  badge: {
    macos: "On this Mac",
    computer: "On this computer",
    cloud: "Cloud: {{service}}",
    off: "Off",
  },
  alert: "Something needs setting up",
  task: {
    transcription: {
      name: "Transcription and voices",
      stays: "Audio and text stay on this computer.",
    },
    dictation: {
      name: "Cleaning up dictations",
      off: "Turn on Post Process in Advanced to use it.",
      stays: "The text stays on this computer.",
      leaves:
        "Each dictation made with the post-processing shortcut is sent, with its prompt.",
    },
    summaries: {
      name: "Summaries, decisions and tasks",
      off: "Nobody writes the summaries yet.",
      stays: "The conversations stay on this computer.",
      leaves: "The full text of each conversation you summarize is sent.",
      leavesAuto:
        "The full text of new long conversations is sent by itself, without asking.",
    },
    questions: {
      name: "Ask",
      off: "Without a model, it only shows the passages it finds.",
      stays: "Questions and passages stay on this computer.",
      leaves: "Your question and the passages found for it are sent.",
    },
  },
  blocked: "Doesn't work yet: {{problem}}",
  waiting: "Nothing is sent until you allow it.",
  problem: {
    no_prompt: "Choose a prompt.",
    no_voice_model: "Choose a transcription model.",
  },
  setUp: "Set up",
  close: "Close",
  copies: {
    title: "Copies in folders",
    none: "Backup, sync and the iPhone folder are off: nothing is copied.",
    backup: "Daily backup",
    sync: "Sync between computers",
    syncAudio: "Sync between computers, recordings included",
    iphone: "Transcriptions for the iPhone",
    hint: "If the folder is in iCloud Drive or another cloud service, the copy goes to it too.",
    open: "Change in Dashboard",
  },
  internet:
    "Handy also uses the internet to download models and look for updates. Your conversations don't go along.",
  accounts: {
    title: "Accounts",
    description: "Connect an account instead of typing an API key.",
    chatgpt: {
      name: "ChatGPT",
      about:
        "Uses your Plus or Pro plan, within its limits. No API key needed.",
      connect: "Continue with ChatGPT",
    },
    openrouter: {
      name: "OpenRouter",
      about:
        "One account for models from many companies, paid with OpenRouter credits.",
      connect: "Connect OpenRouter",
    },
    using: "Using ChatGPT plan",
    connected: "Connected",
    connectedAs: "Connected as {{email}}",
    manage: "Manage usage",
    manageKeys: "Manage keys",
    disconnect: "Disconnect",
    another: "Use another account",
    browser: "Finish in the browser that just opened.",
    cancel: "Cancel",
    use: "Use for summaries and Ask",
    notConfirmed: {
      chatgpt:
        "Disconnected here, but OpenAI didn't confirm. To be sure, disconnect it in ChatGPT too: Settings > Security and login.",
      openrouter:
        "The key is gone from this computer. To cancel it, delete it on the OpenRouter site too.",
    },
    others: {
      name: "Claude, Gemini and Grok",
      about:
        "Anthropic and Google don't let other apps use your subscription, and xAI only allows its partners. To use these models here, enter an API key or connect OpenRouter.",
    },
    error: {
      denied: "The connection wasn't allowed in the browser.",
      sign_in_timeout: "It took too long. Try again.",
      no_browser: "Couldn't open the browser.",
      chatgpt_other_account:
        "That's a different ChatGPT account. Choose “Use another account” to switch.",
      chatgpt_plan_not_allowed:
        "ChatGPT signed you in but didn't allow using the plan. It takes a Plus or Pro plan, and the permission in the browser.",
    },
  },
};

const pt: typeof en = {
  tab: "Nuvem",
  title: "O que roda onde",
  verdict: {
    none: "Tudo roda neste computador.",
    paused: "Nada vai para a nuvem agora.",
    some_one: "{{count}} tarefa manda texto para a nuvem.",
    some_other: "{{count}} tarefas mandam texto para a nuvem.",
  },
  audio: "O áudio nunca vai para um serviço de IA, só o texto.",
  badge: {
    macos: "Neste Mac",
    computer: "Neste computador",
    cloud: "Nuvem: {{service}}",
    off: "Desligado",
  },
  alert: "Falta configurar algo",
  task: {
    transcription: {
      name: "Transcrição e vozes",
      stays: "O áudio e o texto ficam neste computador.",
    },
    dictation: {
      name: "Limpeza dos ditados",
      off: "Para usar, ligue o pós-processamento em Avançado.",
      stays: "O texto fica neste computador.",
      leaves:
        "Cada ditado feito com o atalho de pós-processamento é enviado, junto com o prompt.",
    },
    summaries: {
      name: "Resumos, decisões e tarefas",
      off: "Ninguém escreve os resumos ainda.",
      stays: "As conversas ficam neste computador.",
      leaves: "O texto inteiro de cada conversa que você resumir é enviado.",
      leavesAuto:
        "O texto inteiro das conversas novas e longas é enviado sozinho, sem perguntar.",
    },
    questions: {
      name: "Perguntar",
      off: "Sem um modelo, só mostra os trechos encontrados.",
      stays: "As perguntas e os trechos ficam neste computador.",
      leaves: "A sua pergunta e os trechos encontrados para ela são enviados.",
    },
  },
  blocked: "Ainda não funciona: {{problem}}",
  waiting: "Nada é enviado até você autorizar.",
  problem: {
    no_prompt: "Escolha um prompt.",
    no_voice_model: "Escolha um modelo de transcrição.",
  },
  setUp: "Configurar",
  close: "Fechar",
  copies: {
    title: "Cópias em pastas",
    none: "Backup, sincronia e pasta do iPhone estão desligados: nada é copiado.",
    backup: "Backup diário",
    sync: "Sincronia entre computadores",
    syncAudio: "Sincronia entre computadores, com as gravações",
    iphone: "Transcrições para o iPhone",
    hint: "Se a pasta está no iCloud Drive ou em outro serviço de nuvem, a cópia vai para ele também.",
    open: "Mudar no Painel",
  },
  internet:
    "O Handy também usa a internet para baixar modelos e procurar atualizações. Suas conversas não vão junto.",
  accounts: {
    title: "Contas",
    description: "Conecte uma conta em vez de digitar uma chave de API.",
    chatgpt: {
      name: "ChatGPT",
      about:
        "Usa o seu plano Plus ou Pro, dentro do limite dele. Não precisa de chave de API.",
      connect: "Continuar com o ChatGPT",
    },
    openrouter: {
      name: "OpenRouter",
      about:
        "Uma conta só para modelos de várias empresas, paga com créditos do OpenRouter.",
      connect: "Conectar o OpenRouter",
    },
    using: "Usando o plano do ChatGPT",
    connected: "Conectado",
    connectedAs: "Conectado como {{email}}",
    manage: "Gerenciar uso",
    manageKeys: "Gerenciar chaves",
    disconnect: "Desconectar",
    another: "Usar outra conta",
    browser: "Termine no navegador que acabou de abrir.",
    cancel: "Cancelar",
    use: "Usar nos resumos e no Perguntar",
    notConfirmed: {
      chatgpt:
        "Desconectado aqui, mas a OpenAI não confirmou. Para garantir, desconecte também no ChatGPT: Configurações > Segurança e login.",
      openrouter:
        "A chave saiu deste computador. Para cancelá-la, apague-a também no site do OpenRouter.",
    },
    others: {
      name: "Claude, Gemini e Grok",
      about:
        "A Anthropic e o Google não deixam outros apps usarem a sua assinatura, e a xAI só libera para parceiros dela. Para usar esses modelos aqui, preencha uma chave de API ou conecte o OpenRouter.",
    },
    error: {
      denied: "A conexão não foi autorizada no navegador.",
      sign_in_timeout: "Demorou demais. Tente de novo.",
      no_browser: "Não deu para abrir o navegador.",
      chatgpt_other_account:
        "Essa é outra conta do ChatGPT. Para trocar, escolha “Usar outra conta”.",
      chatgpt_plan_not_allowed:
        "O ChatGPT reconheceu você, mas não liberou o uso do plano. É preciso ter o plano Plus ou Pro e dar a permissão no navegador.",
    },
  },
};

for (const [lang, cloud] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(
    lang,
    "translation",
    withAppName({ sidebar: { cloud: cloud.tab }, fork: { cloud } }),
    true,
    false,
  );
}
