// The notice for a text left out of post-processing because of its length.
import type { TFunction } from "i18next";
import type { Notice } from "@/bindings";
import "./i18n";

/** Sent by src-tauri/src/fork/long_text.rs. */
const TOO_LONG = "fork:too_long";

/** Replaces what Handy would say; `undefined` for every other notice. */
export const longTextNotice = (notice: Notice, t: TFunction) =>
  notice.detail === TOO_LONG
    ? { explanation: t("fork.prompts.tooLong"), detail: undefined }
    : undefined;
