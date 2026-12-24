// Texts of the suggestions.
import i18n from "@/i18n";

const en = {
  title: "Suggestions",
  hint: "Found by rules in your transcriptions, on this computer. Nothing changes until you accept.",
  voices: "Who is speaking",
  owners: "Who does each task",
  words: "Custom words",
  isIt: "Voice {{n}}: {{name}}?",
  isItShort: "{{name}}?",
  assign: "Assign to {{name}}?",
  add: "Add “{{word}}”?",
  remove: "Remove “{{word}}”?",
  accept: "Accept",
  acceptItem: "Accept: {{what}}",
  refuse: "Refuse",
  refuseItem: "Refuse: {{what}}",
  listen: "Hear it at {{time}}",
  refused: "Refused: {{what}}",
  undo: "Undo",
  more_one: "{{count}} more after these",
  more_other: "{{count}} more after these",
  reason: {
    introduced: "They said so: “{{quote}}”",
    called: "They were called by this name: “{{quote}}”",
    sounds_like:
      "The voice sounds like the one you named {{name}} in another recording",
    offered: "{{name}} said: “{{quote}}”",
    asked: "{{name}} was asked: “{{quote}}”",
    named: "It was said: “{{quote}}”",
    spelled_one: "Also came out as {{others}} ({{count}} time)",
    spelled_other: "Also came out as {{others}} ({{count}} times)",
    repeated: "Repeats “{{others}}”",
    unused: "Hasn't come up in your transcriptions for over 30 days",
  },
};

const pt: typeof en = {
  title: "Sugestões",
  hint: "Encontradas por regras nas suas transcrições, neste computador. Nada muda até você aceitar.",
  voices: "Quem está falando",
  owners: "Quem faz cada tarefa",
  words: "Palavras personalizadas",
  isIt: "Pessoa {{n}}: {{name}}?",
  isItShort: "{{name}}?",
  assign: "Responsável: {{name}}?",
  add: "Incluir “{{word}}”?",
  remove: "Remover “{{word}}”?",
  accept: "Aceitar",
  acceptItem: "Aceitar: {{what}}",
  refuse: "Recusar",
  refuseItem: "Recusar: {{what}}",
  listen: "Ouvir em {{time}}",
  refused: "Recusada: {{what}}",
  undo: "Desfazer",
  more_one: "Mais {{count}} depois destas",
  more_other: "Mais {{count}} depois destas",
  reason: {
    introduced: "A própria pessoa disse: “{{quote}}”",
    called: "Chamaram por esse nome: “{{quote}}”",
    sounds_like: "A voz parece a que você chamou de {{name}} em outra gravação",
    offered: "{{name}} disse: “{{quote}}”",
    asked: "Pediram a {{name}}: “{{quote}}”",
    named: "Foi dito: “{{quote}}”",
    spelled_one: "Também saiu como {{others}} ({{count}} vez)",
    spelled_other: "Também saiu como {{others}} ({{count}} vezes)",
    repeated: "Repete “{{others}}”",
    unused: "Não aparece nas suas transcrições há mais de 30 dias",
  },
};

for (const [lang, suggest] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(
    lang,
    "translation",
    { fork: { suggest } },
    true,
    false,
  );
}
