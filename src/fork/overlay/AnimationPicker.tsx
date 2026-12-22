import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { SettingContainer } from "@/components/ui/SettingContainer";
import { useSettings } from "@/hooks/useSettings";
import {
  ANIMATIONS,
  ListeningAnimation,
  readAnimation,
  saveAnimation,
  WorkingAnimation,
} from "./animations";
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

/** Settings row to choose how the recording overlay moves. */
export const AnimationPicker: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const [selected, setSelected] = useState(readAnimation);
  const [step, setStep] = useState(0);
  const hidden = getSetting("overlay_style") === "none";

  useEffect(() => {
    if (hidden) return;
    const timer = setInterval(() => setStep((s) => s + 1), STEP_MS);
    return () => clearInterval(timer);
  }, [hidden]);

  if (hidden) return null;
  const listening = step % (PHASE_STEPS * 2) < PHASE_STEPS;
  const levels = speechAt(step);

  return (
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
            aria-checked={animation === selected}
            onClick={() => {
              saveAnimation(animation);
              setSelected(animation);
            }}
            className={`flex flex-col items-center gap-1.5 rounded-lg border p-2 text-xs cursor-pointer transition-colors ${
              animation === selected
                ? "border-logo-primary bg-wash"
                : "border-line hover:bg-wash"
            }`}
          >
            <span className="relative flex h-9 w-full max-w-36 items-center justify-center overflow-hidden rounded-full border border-line bg-background">
              {listening ? (
                <ListeningAnimation
                  animation={animation}
                  levels={levels}
                  ready
                />
              ) : (
                <WorkingAnimation animation={animation} />
              )}
            </span>
            {t(`fork.animation.options.${animation}`)}
          </button>
        ))}
      </div>
    </SettingContainer>
  );
};
