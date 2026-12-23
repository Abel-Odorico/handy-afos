// Texts of the ready-made prompts, next to the ones in ../i18n.ts.
import i18n from "@/i18n";
import { withAppName } from "@/fork/brand/name";

const en = {
  rewriting: "Rewriting with AI...",
  tooLong:
    "The text is too long for the AI on this computer, so it went out as transcribed. For a meeting, use Summary in Transcriptions.",
  steps: {
    title: "After you stop recording",
    transcribe: {
      name: "Transcribe",
      about: "The audio becomes text, with the words you said. Always happens.",
      shortcut: "{{keys}} does only this.",
    },
    rewrite: {
      name: "Post-process",
      about:
        "An AI reads that text and rewrites it following the prompt you chose below. Optional, and it adds waiting time.",
      shortcut: "{{keys}} does both steps.",
    },
    meetings: {
      name: "In meetings",
      about:
        "Calls recorded by Handy are transcribed and split by person, without this rewriting. For the main points, use Summary. With an AI on this computer, texts over about 15 minutes of speech aren't rewritten either.",
      open: "Open Transcriptions",
    },
  },
  title: "Ready-made prompts",
  description:
    "One per purpose, for dictation in Portuguese. Using one adds it to your list; the ones you have stay as they are. You can also switch prompts from the Handy icon's menu.",
  use: "Use",
  inUse: "In use",
  addFailed: "Couldn't add the prompt.",
  items: {
    clean: {
      name: "Clean dictation",
      about: "Your own words, without the stumbles.",
    },
    email: { name: "Email", about: "With a greeting and a sign-off." },
    chat: { name: "WhatsApp", about: "A light message, the way you speak." },
    minutes: {
      name: "Meeting minutes",
      about: "Participants, subjects, decisions and tasks.",
    },
    tasks: { name: "To-do list", about: "One task per line." },
    english: {
      name: "Translation to English",
      about: "Speak Portuguese, paste English.",
    },
  },
  try: {
    title: "Try the prompt",
    description:
      "Runs the selected prompt, as last saved, on a text. Nothing is pasted.",
    before: "Before",
    placeholder: "Type or dictate here what you would say",
    run: "Try",
    running: "Trying…",
    after: "After",
    took: "{{seconds}} s with “{{prompt}}”",
    failed:
      "The model gave no answer. Check the provider above, or try a shorter text.",
    timeout: "The model took too long, so Handy gave up.",
    tooLong:
      "This text is too long for a model on this computer. Try a shorter part.",
  },
};

const pt: typeof en = {
  rewriting: "Reescrevendo com IA...",
  tooLong:
    "O texto é longo demais para a IA deste computador, então saiu como foi transcrito. Para uma reunião, use o Resumo em Transcrições.",
  steps: {
    title: "Depois que você para de gravar",
    transcribe: {
      name: "Transcrever",
      about:
        "O áudio vira texto, com as palavras que você disse. Sempre acontece.",
      shortcut: "{{keys}} faz só isto.",
    },
    rewrite: {
      name: "Pós-processar",
      about:
        "Uma IA lê esse texto e o reescreve seguindo o prompt escolhido abaixo. É opcional e aumenta a espera.",
      shortcut: "{{keys}} faz as duas etapas.",
    },
    meetings: {
      name: "Em reuniões",
      about:
        "Chamadas gravadas pelo Handy são transcritas e separadas por pessoa, sem essa reescrita. Para os pontos principais, use o Resumo. Com uma IA deste computador, textos de mais de uns 15 minutos de fala também não são reescritos.",
      open: "Abrir Transcrições",
    },
  },
  title: "Prompts prontos",
  description:
    "Um para cada finalidade, para ditados em português. Usar um deles o acrescenta à sua lista; os que você já tem ficam como estão. Também dá para trocar de prompt no menu do ícone do Handy.",
  use: "Usar",
  inUse: "Em uso",
  addFailed: "Não foi possível adicionar o prompt.",
  items: {
    clean: {
      name: "Ditado limpo",
      about: "Suas próprias palavras, sem os tropeços.",
    },
    email: { name: "E-mail", about: "Com saudação e despedida." },
    chat: { name: "WhatsApp", about: "Mensagem leve, do jeito que você fala." },
    minutes: {
      name: "Ata de reunião",
      about: "Participantes, assuntos, decisões e tarefas.",
    },
    tasks: { name: "Lista de tarefas", about: "Uma tarefa por linha." },
    english: {
      name: "Tradução para inglês",
      about: "Fale em português, cole em inglês.",
    },
  },
  try: {
    title: "Testar o prompt",
    description:
      "Roda o prompt selecionado, como foi salvo, num texto. Nada é colado.",
    before: "Antes",
    placeholder: "Digite ou dite aqui o que você falaria",
    run: "Testar",
    running: "Testando…",
    after: "Depois",
    took: "{{seconds}} s com “{{prompt}}”",
    failed:
      "O modelo não respondeu. Confira o provedor acima ou tente um texto menor.",
    timeout: "O modelo demorou demais, então o Handy desistiu.",
    tooLong:
      "Este texto é longo demais para um modelo deste computador. Teste um trecho menor.",
  },
};

i18n.addResourceBundle(
  "en",
  "translation",
  withAppName({ fork: { prompts: en } }),
  true,
);
i18n.addResourceBundle(
  "pt",
  "translation",
  withAppName({ fork: { prompts: pt } }),
  true,
);
