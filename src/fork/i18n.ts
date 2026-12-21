// Fork-only translations, kept out of src/i18n/locales so upstream's
// translation files (and their checks) stay untouched. Missing languages
// fall back to English, like the rest of the app.
import i18n from "@/i18n";

const bundles: Record<string, Record<string, unknown>> = {
  en: {
    sidebar: { dashboard: "Dashboard" },
    fork: {
      data: {
        title: "Your data",
        description:
          "Take your history, recordings, dashboard and settings to another computer.",
        export: "Export data…",
        import: "Import data…",
        importConfirm: "Import and restart",
        cancel: "Cancel",
        pickExportFolder: "Choose where to save the export",
        pickImportFolder: "Choose a Handy data folder (Handy-dados-…)",
        confirmImport:
          "This replaces this computer's Handy history, recordings, dashboard and settings with the ones in the export, then restarts Handy. The current data is kept in the backups-before-import folder.",
        working: "Working…",
        exported: "Saved {{files}} files ({{size}} MB) to {{path}}",
        howTo:
          "On the other computer: install this Handy, copy the exported folder over (AirDrop, drive or cloud), open the Dashboard and choose Import data. Models are not exported; Handy downloads them again.",
      },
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
      data: {
        title: "Seus dados",
        description:
          "Leve histórico, gravações, painel e configurações para outro computador.",
        export: "Exportar dados…",
        import: "Importar dados…",
        importConfirm: "Importar e reiniciar",
        cancel: "Cancelar",
        pickExportFolder: "Escolha onde salvar a exportação",
        pickImportFolder: "Escolha uma pasta de dados do Handy (Handy-dados-…)",
        confirmImport:
          "Isso substitui o histórico, as gravações, o painel e as configurações do Handy deste computador pelos da exportação e reinicia o Handy. Os dados atuais ficam guardados na pasta backups-before-import.",
        working: "Trabalhando…",
        exported: "{{files}} arquivos ({{size}} MB) salvos em {{path}}",
        howTo:
          "No outro computador: instale este Handy, copie a pasta exportada (AirDrop, pendrive ou nuvem), abra o Painel e escolha Importar dados. Os modelos não vão junto; o Handy baixa de novo.",
      },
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
