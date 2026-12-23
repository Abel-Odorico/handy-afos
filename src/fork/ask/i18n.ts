// Texts of the Ask tab, next to the ones in ../i18n.ts.
import i18n from "@/i18n";
import { withAppName } from "@/fork/brand/name";

const en = {
  title: "Ask",
  intro:
    "Ask about what was said in your conversations. Each answer shows which conversation it came from.",
  placeholder: "What did we agree with Marina about the contract?",
  label: "Your question",
  action: "Ask",
  examplesTitle: "Questions that work well",
  examples: {
    decided: "What was decided in the last meeting?",
    week: "What did we talk about last week?",
    yesterday: "What did we agree on yesterday?",
  },
  tip: "Naming a person, a subject or a period helps find the right conversation.",
  local: "The answer is written on this computer; nothing is sent out.",
  sends:
    "Each question sends the passages found, up to about {{tokens}} tokens, to {{host}}.",
  sameModel: "Uses the same model and permission as the summaries.",
  noModel:
    "Without a model, Handy only shows the passages it finds. To get a written answer, choose who writes it.",
  notReady: "For now only the passages are shown: {{problem}}",
  setup: "Set up",
  searching: "Looking through your conversations…",
  writing: "Reading the passages and writing the answer…",
  notFound: "I didn't find the answer in your conversations.",
  notFoundHint:
    "Below is the closest I found. Try other words, a person's name or the period.",
  nothing: "No conversation talks about this. Try other words.",
  passagesOnly: "Passages found",
  sources: "Where it came from",
  uncited:
    "The model didn't say which passages it used. Check the ones it read:",
  others_one: "Another passage read ({{count}})",
  others_other: "Other passages read ({{count}})",
  dictationOf: "Dictation",
  fromSummary: "from the summary",
  open: "Open conversation",
  openAt: "Open at {{time}}",
  onlyDay: "I looked only at {{from}}",
  onlyDays: "I looked only from {{from}} to {{to}}",
  onlyLast: "I looked only at the last meeting",
  missing:
    "Nobody says “{{words}}” in these passages: check that the answer is really about that.",
  check:
    "It read only these passages, not whole conversations; check what matters.",
  copy: "Copy",
  copied: "Copied.",
  copyFailed: "Couldn't copy.",
  retry: "Ask again",
  remove: "Remove this question",
  kept: "Questions and answers disappear when you quit Handy.",
};

const pt: typeof en = {
  title: "Perguntar",
  intro:
    "Pergunte sobre o que foi dito nas suas conversas. Cada resposta mostra de qual conversa veio.",
  placeholder: "O que combinamos com a Marina sobre o contrato?",
  label: "Sua pergunta",
  action: "Perguntar",
  examplesTitle: "Perguntas que funcionam bem",
  examples: {
    decided: "O que foi decidido na última reunião?",
    week: "Sobre o que falamos na semana passada?",
    yesterday: "O que combinamos ontem?",
  },
  tip: "Citar uma pessoa, um assunto ou um período ajuda a achar a conversa certa.",
  local: "A resposta é escrita neste computador; nada é enviado.",
  sends:
    "Cada pergunta envia os trechos encontrados, até cerca de {{tokens}} tokens, para {{host}}.",
  sameModel: "Usa o mesmo modelo e a mesma autorização dos resumos.",
  noModel:
    "Sem um modelo, o Handy só mostra os trechos que encontrar. Para receber uma resposta escrita, escolha quem escreve.",
  notReady: "Por enquanto só aparecem os trechos: {{problem}}",
  setup: "Configurar",
  searching: "Procurando nas suas conversas…",
  writing: "Lendo os trechos e escrevendo a resposta…",
  notFound: "Não encontrei a resposta nas suas conversas.",
  notFoundHint:
    "Abaixo está o mais próximo que achei. Tente outras palavras, o nome de uma pessoa ou o período.",
  nothing: "Nenhuma conversa fala disso. Tente outras palavras.",
  passagesOnly: "Trechos encontrados",
  sources: "De onde veio",
  uncited: "O modelo não disse quais trechos usou. Confira os que ele leu:",
  others_one: "Outro trecho lido ({{count}})",
  others_other: "Outros trechos lidos ({{count}})",
  dictationOf: "Ditado",
  fromSummary: "do resumo",
  open: "Abrir conversa",
  openAt: "Abrir em {{time}}",
  onlyDay: "Procurei só em {{from}}",
  onlyDays: "Procurei só de {{from}} a {{to}}",
  onlyLast: "Procurei só na última reunião",
  missing:
    "Ninguém diz “{{words}}” nestes trechos: confira se a resposta é mesmo sobre isso.",
  check:
    "Leu só estes trechos, não as conversas inteiras; confira o que for importante.",
  copy: "Copiar",
  copied: "Copiado.",
  copyFailed: "Não deu para copiar.",
  retry: "Perguntar de novo",
  remove: "Tirar esta pergunta",
  kept: "As perguntas e respostas somem quando você fecha o Handy.",
};

for (const [lang, ask] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(
    lang,
    "translation",
    withAppName({ sidebar: { ask: ask.title }, fork: { ask } }),
    true,
    false,
  );
}
