// Fork-only translations, kept out of src/i18n/locales so upstream's
// translation files (and their checks) stay untouched. Missing languages
// fall back to English, like the rest of the app.
import i18n from "@/i18n";

const bundles: Record<string, Record<string, unknown>> = {
  en: {
    sidebar: { dashboard: "Dashboard" },
    fork: {
      dashboard: {
        title: "Dashboard",
        empty:
          "No transcriptions yet in this period. Dictate something and it will show up here.",
        loadError: "Couldn't load the dashboard: {{error}}",
        range: {
          "7d": "7 days",
          "30d": "30 days",
          "90d": "90 days",
          all: "All",
        },
        stats: {
          transcriptions: "Transcriptions",
          words: "Words",
          audio: "Audio time",
          pace: "Speaking pace",
          paceValue: "{{value}} wpm",
          saved: "Time saved",
          savedHint: "Compared with typing at {{wpm}} words per minute",
          activeDays: "Active days",
          avgLength: "Average length",
          avgLengthValue: "{{value}} words",
        },
        charts: {
          perDay: "Words per day",
          perHour: "By time of day",
          dayTooltip: "{{date}}: {{words}} words in {{count}} transcriptions",
          hourTooltip: "{{hour}}h: {{count}} transcriptions, {{words}} words",
        },
        breakdown: {
          title: "Breakdown",
          dictation: "Dictation",
          file: "Files",
          postProcessed: "Post-processed",
          languages: "Languages",
          unknownLanguage: "Unknown",
        },
        recent: {
          title: "Recent transcriptions",
          when: "When",
          kind: "Type",
          duration: "Duration",
          words: "Words",
          pace: "wpm",
          text: "Text",
          deleted: "Deleted from history",
        },
        note: "The dashboard keeps its own log, so it still counts dictations the History tab has already cleaned up.",
      },
    },
  },
  pt: {
    sidebar: { dashboard: "Painel" },
    fork: {
      dashboard: {
        title: "Painel",
        empty:
          "Nenhuma transcrição neste período. Dite algo e ela aparece aqui.",
        loadError: "Não foi possível carregar o painel: {{error}}",
        range: {
          "7d": "7 dias",
          "30d": "30 dias",
          "90d": "90 dias",
          all: "Tudo",
        },
        stats: {
          transcriptions: "Transcrições",
          words: "Palavras",
          audio: "Tempo de áudio",
          pace: "Ritmo de fala",
          paceValue: "{{value}} ppm",
          saved: "Tempo economizado",
          savedHint: "Comparado a digitar {{wpm}} palavras por minuto",
          activeDays: "Dias ativos",
          avgLength: "Tamanho médio",
          avgLengthValue: "{{value}} palavras",
        },
        charts: {
          perDay: "Palavras por dia",
          perHour: "Por horário do dia",
          dayTooltip: "{{date}}: {{words}} palavras em {{count}} transcrições",
          hourTooltip: "{{hour}}h: {{count}} transcrições, {{words}} palavras",
        },
        breakdown: {
          title: "Detalhamento",
          dictation: "Ditado",
          file: "Arquivos",
          postProcessed: "Pós-processadas",
          languages: "Idiomas",
          unknownLanguage: "Desconhecido",
        },
        recent: {
          title: "Transcrições recentes",
          when: "Quando",
          kind: "Tipo",
          duration: "Duração",
          words: "Palavras",
          pace: "ppm",
          text: "Texto",
          deleted: "Apagada do histórico",
        },
        note: "O painel guarda um registro próprio, então continua contando ditados que a aba Histórico já apagou.",
      },
    },
  },
};

for (const [lang, bundle] of Object.entries(bundles)) {
  i18n.addResourceBundle(lang, "translation", bundle, true, false);
}
