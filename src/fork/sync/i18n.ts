// Text of the backup and sync settings, and of deleting a transcription.
import i18n from "@/i18n";
import { withAppName } from "@/fork/brand/name";

const en = {
  title: "Backup and sync",
  description:
    "Keeps a daily copy of your data and the same conversations on all your computers, through a folder of yours.",
  backup: "Daily backup",
  backupHint:
    "Saves a copy of your transcriptions, people, tags, summaries and settings once a day. Recordings and API keys stay out.",
  sync: "Sync with my other computers",
  syncHint:
    "What you transcribe on one shows up on the others. They don't need to be on at the same time.",
  start: {
    question: "What should this computer do?",
    explain:
      "Sending puts the text of all of this computer's conversations in the sync folder, where your other computers read it. If this is a work computer, check that its conversations may leave it. Receiving only sends nothing.",
    both: "Send and receive",
    receive: "Receive only",
  },
  receiveOnly: "Receive only",
  receiveOnlyHint:
    "This computer's conversations stay here. What it already sent stays in the folder.",
  audio: "Include recordings",
  audioHint:
    "Of transcribed files and calls, not of dictations. This computer's take {{size}} in the folder. Turn it on on each computer.",
  audioHintReceive:
    "Copies here the recordings of files and calls that the other computers sent.",
  pick: {
    sync_folder: "Choose the folder that all your computers see",
    backup_folder: "Choose where to keep the backups",
  },
  problem: {
    folder_missing:
      "The folder wasn't found. Check that the cloud drive or disk is on, or choose the folder again. Nothing was lost.",
    newer_version:
      "Another computer has a newer Handy. Update this one to receive its changes.",
    unreadable_file:
      "A file in the sync folder can't be read yet. It may still be arriving; Handy keeps trying.",
    damaged_copy:
      "The backup came out damaged, so it was discarded and the earlier ones were kept. Handy will try again.",
    no_icloud:
      "iCloud Drive is off on this Mac. Turn it on in System Settings, or choose a folder.",
    bad_folder:
      "This folder is part of Handy's own data. Choose one outside it.",
  },
  pausedByImport:
    "Sync was turned off because you imported data. Turning it on brings back the other computers' changes, including what was deleted on them.",
  lastBackup: "Last backup: {{when}}.",
  noBackup: "The first backup is made in a moment.",
  lastSync: "Folder checked: {{when}}.",
  noSync: "Checking the folder…",
  received_one: "{{count}} conversation came from another computer.",
  received_other: "{{count}} conversations came from other computers.",
  waiting_one: "{{count}} file still arriving from the cloud.",
  waiting_other: "{{count}} files still arriving from the cloud.",
  alone:
    "No other computer has sent anything yet. On the other one, turn on sync with this same folder.",
  other: "{{name}}: last change sent {{when}}.",
  now: "Sync and back up now",
  howTo:
    "On each computer, choose the same sync folder: the suggested one, if they use the same iCloud account, or any folder both can see. Deleting a conversation deletes it on all of them; backups keep it until they expire. To restore a backup, use Import data below and choose a Handy-backup folder.",
  delete: {
    action: "Delete",
    confirm: "Delete for good",
    explain:
      "Deletes the text, recording, summary and people of this transcription here and, with sync on, on your other computers. Its numbers stay in the Dashboard.",
  },
};

const pt: typeof en = {
  title: "Backup e sincronia",
  description:
    "Guarda uma cópia diária dos seus dados e mantém as mesmas conversas em todos os seus computadores, por uma pasta sua.",
  backup: "Backup diário",
  backupHint:
    "Salva uma vez por dia uma cópia das transcrições, pessoas, etiquetas, resumos e configurações. As gravações e as chaves de API ficam de fora.",
  sync: "Sincronizar com meus outros computadores",
  syncHint:
    "O que você transcreve em um aparece nos outros. Eles não precisam estar ligados ao mesmo tempo.",
  start: {
    question: "O que este computador deve fazer?",
    explain:
      "Enviar coloca o texto de todas as conversas deste computador na pasta de sincronia, onde os seus outros computadores leem. Se este é um computador do trabalho, confira se as conversas dele podem sair daqui. Só receber não envia nada.",
    both: "Enviar e receber",
    receive: "Só receber",
  },
  receiveOnly: "Só receber",
  receiveOnlyHint:
    "As conversas deste computador ficam só aqui. O que ele já enviou continua na pasta.",
  audio: "Incluir as gravações",
  audioHint:
    "De arquivos transcritos e chamadas, não dos ditados. As deste computador ocupam {{size}} na pasta. Ligue em cada computador.",
  audioHintReceive:
    "Copia para cá as gravações de arquivos e chamadas que os outros computadores enviaram.",
  pick: {
    sync_folder: "Escolha a pasta que todos os seus computadores enxergam",
    backup_folder: "Escolha onde guardar os backups",
  },
  problem: {
    folder_missing:
      "A pasta não foi encontrada. Veja se a nuvem ou o disco está ligado, ou escolha a pasta de novo. Nada foi perdido.",
    newer_version:
      "Outro computador tem um Handy mais novo. Atualize este para receber as mudanças dele.",
    unreadable_file:
      "Um arquivo da pasta de sincronia ainda não pode ser lido. Talvez esteja chegando; o Handy continua tentando.",
    damaged_copy:
      "O backup saiu com defeito, então foi descartado e os anteriores ficaram. O Handy vai tentar de novo.",
    no_icloud:
      "O iCloud Drive está desligado neste Mac. Ligue nos Ajustes do Sistema ou escolha uma pasta.",
    bad_folder:
      "Esta pasta faz parte dos dados do próprio Handy. Escolha uma fora dela.",
  },
  pausedByImport:
    "A sincronia foi desligada porque você importou dados. Ligar de novo traz as mudanças dos outros computadores, inclusive o que foi apagado neles.",
  lastBackup: "Último backup: {{when}}.",
  noBackup: "O primeiro backup sai em instantes.",
  lastSync: "Pasta conferida: {{when}}.",
  noSync: "Conferindo a pasta…",
  received_one: "{{count}} conversa veio de outro computador.",
  received_other: "{{count}} conversas vieram de outros computadores.",
  waiting_one: "{{count}} arquivo ainda chegando da nuvem.",
  waiting_other: "{{count}} arquivos ainda chegando da nuvem.",
  alone:
    "Nenhum outro computador enviou nada ainda. No outro, ligue a sincronia com esta mesma pasta.",
  other: "{{name}}: última mudança enviada em {{when}}.",
  now: "Sincronizar e fazer backup agora",
  howTo:
    "Em cada computador, escolha a mesma pasta de sincronia: a sugerida, se eles usam a mesma conta do iCloud, ou qualquer pasta que os dois enxerguem. Apagar uma conversa apaga em todos; os backups ainda a guardam até vencerem. Para voltar a um backup, use Importar dados, abaixo, e escolha uma pasta Handy-backup.",
  delete: {
    action: "Apagar",
    confirm: "Apagar de vez",
    explain:
      "Apaga o texto, a gravação, o resumo e as pessoas desta transcrição aqui e, com a sincronia ligada, nos seus outros computadores. Os números continuam no Painel.",
  },
};

i18n.addResourceBundle(
  "en",
  "translation",
  withAppName({ fork: { sync: en } }),
  true,
);
i18n.addResourceBundle(
  "pt",
  "translation",
  withAppName({ fork: { sync: pt } }),
  true,
);
