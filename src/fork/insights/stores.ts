// What the summaries and tags screens share. Loaded once, reloaded after
// anything that changes them.
import { useEffect, useMemo } from "react";
import { listen } from "@tauri-apps/api/event";
import type { TFunction } from "i18next";
import { create } from "zustand";
import {
  commands,
  type AiStatus,
  type Report,
  type Tag,
  type TagsOverview,
} from "@/bindings";
import { DATA_CHANGED_EVENT } from "../shared/useForkEvents";

/** Sent by src-tauri/src/fork/summaries.rs. */
export const SUMMARIES_CHANGED_EVENT = "fork-summaries-changed";

/** The provider that is Apple Intelligence. */
export const APPLE = "apple_intelligence";

interface Store<T> {
  data: T | null;
  load: () => Promise<void>;
}

const useAiStore = create<Store<AiStatus>>((set) => ({
  data: null,
  load: async () => {
    const r = await commands.forkAiStatus();
    if (r.status === "ok") set({ data: r.data });
  },
}));

const useTagStore = create<Store<TagsOverview>>((set) => ({
  data: null,
  load: async () => {
    const r = await commands.forkTags();
    if (r.status === "ok") set({ data: r.data });
  },
}));

export const refreshAi = () => useAiStore.getState().load();
export const refreshTags = () => useTagStore.getState().load();

export function useAiStatus() {
  const status = useAiStore((s) => s.data);
  useEffect(() => {
    refreshAi();
  }, []);
  return status;
}

const NO_TAGS: Tag[] = [];

/** All tags, and the ones on each conversation. */
export function useTags() {
  const data = useTagStore((s) => s.data);
  useEffect(() => {
    refreshTags();
    const unlisten = listen(DATA_CHANGED_EVENT, refreshTags);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);
  return useMemo(() => {
    const byId = new Map((data?.tags ?? []).map((t) => [t.id, t]));
    const byEntry = new Map<number, Tag[]>();
    for (const { entry_id, tag_id } of data?.entries ?? []) {
      const tag = byId.get(tag_id);
      if (tag) byEntry.set(entry_id, [...(byEntry.get(entry_id) ?? []), tag]);
    }
    for (const list of byEntry.values()) {
      list.sort((a, b) => a.name.localeCompare(b.name));
    }
    return {
      tags: data?.tags ?? NO_TAGS,
      tagsOf: (entryId: number) => byEntry.get(entryId) ?? NO_TAGS,
    };
  }, [data]);
}

const useReportStore = create<Store<Map<number, Report>>>((set) => ({
  data: null,
  load: async () => {
    const r = await commands.forkListSummaries();
    if (r.status === "ok") {
      set({ data: new Map(r.data.map((e) => [e.entry_id, e.report])) });
    }
  },
}));

/** Each summarized conversation's report. */
export function useReports() {
  const reports = useReportStore((s) => s.data);
  useSummariesChanged(useReportStore.getState().load);
  return reports;
}

/** Runs `reload` now and whenever a summary is written or removed. */
export function useSummariesChanged(reload: () => void) {
  useEffect(() => {
    reload();
    const unlisten = listen(SUMMARIES_CHANGED_EVENT, () => reload());
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [reload]);
}

const ERRORS = [
  "not_configured",
  "no_model",
  "no_key",
  "needs_consent",
  "apple_unavailable",
  "no_text",
  "busy",
  "timeout",
  "too_long",
  "empty_answer",
  "chatgpt_sign_in",
  "chatgpt_limit",
  "chatgpt_not_eligible",
  "chatgpt_unavailable",
  "chatgpt_cut",
];

/** A failure in words; a provider's own message is shown as it came. */
export const errorText = (t: TFunction, error: string) =>
  ERRORS.includes(error) ? t(`fork.insights.ai.error.${error}`) : error;

/** Rough tokens in `chars` characters of Portuguese or English. */
export const estimateTokens = (chars: number) =>
  Math.max(100, Math.round(chars / 3.5 / 100) * 100);

/** A report as Markdown, for copying and exports. */
export function reportToMarkdown(t: TFunction, report: Report): string {
  const list = (title: string, items: string[], mark: string) =>
    items.length
      ? `**${title}**\n${items.map((i) => `${mark} ${i}`).join("\n")}`
      : null;
  return [
    report.summary || null,
    report.topics.length
      ? `**${t("fork.insights.summary.topics")}:** ${report.topics.join(", ")}`
      : null,
    list(t("fork.insights.summary.decisions"), report.decisions, "-"),
    list(t("fork.insights.summary.tasks"), report.tasks, "- [ ]"),
  ]
    .filter(Boolean)
    .join("\n\n");
}
