import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import { Input } from "@/components/ui/Input";
import { ListeningAnimation, WorkingAnimation } from "./animations";
import { ANIMATIONS, COLORS, readLook, saveLook } from "./look";
import type { OverlayAnimation, OverlayColors, OverlayLook } from "./look";
import "../i18n";

const BANDS = 9;
const STEP_MS = 90;
/** Alternates between speaking and processing, this many steps each. */
const PHASE_STEPS = 36;

/** Levels that rise and fall like speech, for the previews. */
const speechAt = (step: number) =>
  Array.from({ length: BANDS }, (_, i) => {
    const phrase = 0.55 + 0.45 * Math.sin(step / 7);
    const syllable = 0.5 + 0.5 * Math.sin(step * 0.9 + i * 1.7);
    return phrase * syllable * (1 - i * 0.06);
  });

const optionClass = (selected: boolean) =>
  `flex flex-col items-center gap-1.5 rounded-lg border p-2 text-xs cursor-pointer transition-colors ${
    selected ? "border-logo-primary bg-wash" : "border-line hover:bg-wash"
  }`;

/** Settings rows for how the recording overlay looks: motion, colors, words. */
export const AnimationPicker: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const [look, setLook] = useState(readLook);
  const [step, setStep] = useState(0);
  const hidden = getSetting("overlay_style") === "none";

  useEffect(() => {
    if (hidden) return;
    const timer = setInterval(() => setStep((s) => s + 1), STEP_MS);
    return () => clearInterval(timer);
  }, [hidden]);

  if (hidden) return null;
  const change = (changes: Partial<OverlayLook>) => {
    const next = { ...look, ...changes };
    saveLook(next);
    setLook(next);
  };
  const listening = step % (PHASE_STEPS * 2) < PHASE_STEPS;
  const levels = speechAt(step);

  const pill = (animation: OverlayAnimation, colors: OverlayColors) => (
    <span
      data-fork-colors={colors}
      className="relative flex h-9 w-full max-w-36 items-center justify-center overflow-hidden rounded-full border border-line bg-background"
    >
      {listening ? (
        <ListeningAnimation animation={animation} levels={levels} ready />
      ) : (
        <WorkingAnimation animation={animation} />
      )}
    </span>
  );

  return (
    <>
      <SettingContainer
        title={t("fork.animation.title")}
        description={t("fork.animation.description")}
        grouped
        layout="stacked"
      >
        <div
          role="radiogroup"
          aria-label={t("fork.animation.title")}
          className="grid grid-cols-3 gap-2"
        >
          {ANIMATIONS.map((animation) => (
            <button
              key={animation}
              type="button"
              role="radio"
              aria-checked={animation === look.animation}
              onClick={() => change({ animation })}
              className={optionClass(animation === look.animation)}
            >
              {pill(animation, look.colors)}
              {t(`fork.animation.options.${animation}`)}
            </button>
          ))}
        </div>
      </SettingContainer>

      <SettingContainer
        title={t("fork.animation.colorsTitle")}
        description={t("fork.animation.colorsDescription")}
        grouped
        layout="stacked"
      >
        <div
          role="radiogroup"
          aria-label={t("fork.animation.colorsTitle")}
          className="grid grid-cols-4 gap-2"
        >
          {COLORS.map((colors) => (
            <button
              key={colors}
              type="button"
              role="radio"
              aria-checked={colors === look.colors}
              onClick={() => change({ colors })}
              className={optionClass(colors === look.colors)}
            >
              {pill(look.animation, colors)}
              {t(`fork.animation.colors.${colors}`)}
            </button>
          ))}
        </div>
      </SettingContainer>

      <SettingContainer
        title={t("fork.animation.wordsTitle")}
        description={t("fork.animation.wordsDescription")}
        grouped
        layout="stacked"
      >
        <div className="grid grid-cols-2 gap-2">
          {(["listening", "working"] as const).map((when) => (
            <label key={when} className="flex flex-col gap-1 text-xs">
              {t(`fork.animation.${when}`)}
              <Input
                type="text"
                variant="compact"
                maxLength={200}
                value={look[when]}
                placeholder={t(`fork.animation.${when}Placeholder`)}
                onChange={(event) => change({ [when]: event.target.value })}
              />
            </label>
          ))}
        </div>
      </SettingContainer>
    </>
  );
};
