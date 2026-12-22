// Ready-made post-processing prompts, one per purpose. They are written in
// Portuguese because they clean up Portuguese dictation. The texts are the
// very files scripts/fork-prompt-bench.swift measures.
import ditadoLimpo from "./templates/ditado-limpo.txt?raw";
import email from "./templates/email.txt?raw";
import whatsapp from "./templates/whatsapp.txt?raw";
import ata from "./templates/ata.txt?raw";
import tarefas from "./templates/tarefas.txt?raw";
import ingles from "./templates/ingles.txt?raw";

export const PROMPT_TEMPLATES = [
  { id: "clean", text: ditadoLimpo.trim() },
  { id: "email", text: email.trim() },
  { id: "chat", text: whatsapp.trim() },
  { id: "minutes", text: ata.trim() },
  { id: "tasks", text: tarefas.trim() },
  { id: "english", text: ingles.trim() },
] as const;
