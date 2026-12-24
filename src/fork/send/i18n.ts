// Texts for sending to Slack and agents: the Cloud tab and the Share dialog.
import i18n from "@/i18n";

const en = {
  title: "Slack and agents",
  description:
    "Send summaries, decisions and tasks from the Share button. Nothing is sent until you press Send, and only the text you see goes.",
  none: "Nothing connected yet.",
  add: { slack: "Connect Slack channel", agent: "Connect agent" },
  kind: { slack: "Slack", agent: "Agent" },
  slack: {
    steps: [
      "Open Slack with the button below, choose your workspace and create the app. Your company may ask for an administrator's approval.",
      "Under “Install App”, install it and choose the channel that gets the messages.",
      "Under “Incoming Webhooks”, copy the address and paste it here. For another channel, add one more there.",
    ],
    open: "Create in Slack",
    name: "Channel",
    namePlaceholder: "#sales",
    url: "Webhook address",
  },
  agent: {
    steps: [
      "In the agent, create a routine or automation started by a webhook, and say there what to do with the text. In Grok Bot, it's a routine with the Webhook trigger.",
      "Copy the address and the key it shows, and paste them here.",
    ],
    name: "Name",
    namePlaceholder: "Grok Bot",
    url: "Webhook address",
    key: "Key, if there is one",
  },
  secret:
    "Whoever has the address can post there. It stays on this computer, out of backups and sync.",
  save: "Connect",
  cancel: "Cancel",
  remove: "Remove",
  removeName: "Remove {{name}}",
  removed:
    "Removed from this computer. To cancel the address too, delete it at the service.",
  to: "Send to",
  sending: "Sending…",
  sent: "Sent to {{name}}.",
  connect: "Connect Slack or an agent",
  error: {
    bad_url: "This isn't a valid address. It starts with https://.",
    bad_slack_url:
      "This isn't a Slack webhook address. It starts with https://hooks.slack.com/services/.",
    no_name: "Give it a name.",
    no_text: "There's nothing to send.",
    gone: "{{name}} refused it: the address or the key no longer works. Connect it again in Cloud.",
    archived: "This Slack channel is archived.",
    prohibited: "Your Slack workspace doesn't allow posting in this channel.",
    too_long: "The text is too long to send. Shorten it.",
    too_many: "Too many messages in a row. Wait a minute and try again.",
    offline: "No connection to {{name}}. Nothing was sent.",
    unsure:
      "{{name}} didn't answer. The message may have arrived: check there before sending again.",
    other: "{{name}} didn't accept it ({{error}}).",
  },
};

const pt: typeof en = {
  title: "Slack e agentes",
  description:
    "Envie resumos, decisões e tarefas pelo botão Compartilhar. Nada sai até você clicar em enviar, e só vai o texto que você vê.",
  none: "Nada conectado ainda.",
  add: { slack: "Conectar canal do Slack", agent: "Conectar agente" },
  kind: { slack: "Slack", agent: "Agente" },
  slack: {
    steps: [
      "Abra o Slack pelo botão abaixo, escolha o workspace e crie o app. A sua empresa pode exigir a aprovação de um administrador.",
      "Em “Install App”, instale e escolha o canal que vai receber as mensagens.",
      "Em “Incoming Webhooks”, copie o endereço e cole aqui. Para outro canal, crie mais um lá.",
    ],
    open: "Criar no Slack",
    name: "Canal",
    namePlaceholder: "#vendas",
    url: "Endereço do webhook",
  },
  agent: {
    steps: [
      "No agente, crie uma rotina ou automação que começa por webhook e diga nela o que fazer com o texto. No Grok Bot, é uma rotina com o gatilho Webhook.",
      "Copie o endereço e a chave que ele mostra e cole aqui.",
    ],
    name: "Nome",
    namePlaceholder: "Grok Bot",
    url: "Endereço do webhook",
    key: "Chave, se houver",
  },
  secret:
    "Quem tem o endereço consegue publicar lá. Ele fica neste computador, fora do backup e da sincronia.",
  save: "Conectar",
  cancel: "Cancelar",
  remove: "Remover",
  removeName: "Remover {{name}}",
  removed:
    "Removido deste computador. Para cancelar o endereço também, apague-o no serviço.",
  to: "Enviar para",
  sending: "Enviando…",
  sent: "Enviado para {{name}}.",
  connect: "Conectar Slack ou um agente",
  error: {
    bad_url: "Este endereço não é válido. Ele começa com https://.",
    bad_slack_url:
      "Este não é um endereço de webhook do Slack. Ele começa com https://hooks.slack.com/services/.",
    no_name: "Dê um nome.",
    no_text: "Não há nada para enviar.",
    gone: "{{name}} recusou: o endereço ou a chave não vale mais. Conecte de novo em Nuvem.",
    archived: "Este canal do Slack está arquivado.",
    prohibited: "O seu workspace do Slack não deixa publicar neste canal.",
    too_long: "O texto é longo demais para enviar. Encurte.",
    too_many: "Muitas mensagens seguidas. Espere um minuto e tente de novo.",
    offline: "Sem conexão com {{name}}. Nada foi enviado.",
    unsure:
      "{{name}} não respondeu. A mensagem pode ter chegado: confira lá antes de enviar de novo.",
    other: "{{name}} não aceitou ({{error}}).",
  },
};

for (const [lang, send] of Object.entries({ en, pt })) {
  i18n.addResourceBundle(lang, "translation", { fork: { send } }, true, false);
}
