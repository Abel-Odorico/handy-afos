import React from "react";
import { useTranslation } from "react-i18next";
import { Cloud, Laptop } from "lucide-react";
import { useOsType } from "@/hooks/useOsType";
import "./i18n";

const SERVICES: Record<string, string> = {
  "api.openai.com": "OpenAI",
  "api.anthropic.com": "Anthropic",
  "openrouter.ai": "OpenRouter",
  "api.groq.com": "Groq",
  "api.cerebras.ai": "Cerebras",
  "api.z.ai": "Z.AI",
  "bedrock-mantle.us-east-1.api.aws": "AWS",
  "ollama.com": "Ollama",
};

/** The company behind an address, or the address itself. */
export const serviceName = (host: string) => SERVICES[host] ?? host;

/**
 * Says at a glance whether something runs on this computer or at a service.
 * `host` is where the text goes: `null` when it stays, `undefined` when the
 * task is off.
 */
export const PlaceBadge: React.FC<{ host: string | null | undefined }> = ({
  host,
}) => {
  const { t } = useTranslation();
  const mac = useOsType() === "macos";
  const base =
    "inline-flex items-center gap-1.5 shrink-0 max-w-full rounded-full border px-2.5 py-0.5 text-xs font-medium";
  if (host === undefined) {
    return (
      <span className={`${base} border-line text-ink-3`}>
        {t("fork.cloud.badge.off")}
      </span>
    );
  }
  const Icon = host ? Cloud : Laptop;
  return (
    <span
      title={host ?? undefined}
      className={`${base} ${
        host
          ? "border-logo-primary/40 bg-logo-primary/10 text-text"
          : "border-line bg-wash text-text"
      }`}
    >
      <Icon className="w-3.5 h-3.5 shrink-0" aria-hidden="true" />
      <span className="truncate">
        {host
          ? t("fork.cloud.badge.cloud", { service: serviceName(host) })
          : t(`fork.cloud.badge.${mac ? "macos" : "computer"}`)}
      </span>
    </span>
  );
};
