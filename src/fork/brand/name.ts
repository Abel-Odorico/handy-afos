// The app's name, in one place. Upstream's translations say "Handy" in every
// language, and so do the fork's; they are renamed as they load, so upstream's
// files stay untouched and the next merge brings no conflicts.

export const APP_NAME = "Vozerio";

// Folders on disk keep the old name (see FORK.md), and so must the texts that
// name them.
const UPSTREAM_NAME = /Handy(?!-(?:dados|backup)-)/g;

type Texts = { [key: string]: unknown };

/** The same texts, with this app's name instead of upstream's. */
export const withAppName = <T extends Texts>(texts: T): T =>
  Object.fromEntries(
    Object.entries(texts).map(([key, value]) => [
      key,
      typeof value === "string"
        ? value.replace(UPSTREAM_NAME, APP_NAME)
        : value && typeof value === "object"
          ? withAppName(value as Texts)
          : value,
    ]),
  ) as T;
