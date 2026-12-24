// Texts that name both this app and Handy, so they skip `withAppName`.
import i18n from "@/i18n";

const en = {
  author: {
    title: "Made by",
    description: "Who makes Vozerio, starting from Handy",
    button: "GitHub Profile",
  },
  source: {
    title: "Source Code",
    description: "The code of this app, open to everyone",
    button: "View on GitHub",
  },
  basedOn: {
    title: "Based on Handy",
    description: "The open source project this app started from",
    details:
      "Vozerio is based on Handy, by CJ Pais, under the MIT license. It is an independent project, not affiliated with or endorsed by Handy or its author.",
    project: "See Handy",
    donate: "Support Handy",
  },
};

const pt: typeof en = {
  author: {
    title: "Feito por",
    description: "Quem faz o Vozerio, a partir do Handy",
    button: "Perfil no GitHub",
  },
  source: {
    title: "Código-fonte",
    description: "O código deste app, aberto para todos",
    button: "Ver no GitHub",
  },
  basedOn: {
    title: "Baseado no Handy",
    description: "O projeto de código aberto do qual este app partiu",
    details:
      "O Vozerio é baseado no Handy, de CJ Pais, sob a licença MIT. É um projeto independente, sem vínculo com o Handy nem apoio do autor.",
    project: "Ver o Handy",
    donate: "Apoiar o Handy",
  },
};

for (const [lang, brand] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(lang, "translation", { fork: { brand } }, true);
}
