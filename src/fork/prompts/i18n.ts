// Texts of the ready-made prompts, next to the ones in ../i18n.ts.
import i18n from "@/i18n";

const en = {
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
    timeout: "The model took more than a minute, so Handy gave up.",
  },
};

const pt: typeof en = {
  title: "Prompts prontos",
  description:
    "Um para cada finalidade, para ditados em português. Usar um deles o acrescenta à sua lista; os que você já tem ficam como estão. Também dá para trocar de prompt no menu do ícone do Handy.",
  use: "Usar",
  inUse: "Em uso",
  addFailed: "Não foi possível adicionar o prompt.",
  items: {
    clean: {
      name: "Ditado limpo (curto)",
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
    timeout: "O modelo demorou mais de um minuto, então o Handy desistiu.",
  },
};

i18n.addResourceBundle("en", "translation", { fork: { prompts: en } }, true);
i18n.addResourceBundle("pt", "translation", { fork: { prompts: pt } }, true);
