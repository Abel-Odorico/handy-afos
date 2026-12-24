// Texts that name both this app and Handy, so they skip `withAppName`.
import i18n from "@/i18n";

const en = {
  author: {
    title: "Made by",
    description: "Who makes Vozerio, starting from Handy",
    site: "Website",
    github: "GitHub",
  },
  pix: {
    title: "Contribute with Pix",
    description:
      "Help Vozerio's development with any amount, from a Brazilian bank",
    receiver: "Goes to {{holder}}, {{bank}}",
    copy: "Copy Pix Key",
    copied: "Copied",
    copyFailed: "Couldn't Copy",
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
    site: "Site",
    github: "GitHub",
  },
  pix: {
    title: "Colabore com um Pix",
    description: "Ajude o desenvolvimento do Vozerio com o valor que quiser",
    receiver: "Em nome de {{holder}}, {{bank}}",
    copy: "Copiar chave Pix",
    copied: "Copiada",
    copyFailed: "Não foi possível copiar",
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
