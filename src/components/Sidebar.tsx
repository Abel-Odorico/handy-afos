import React from "react";
import { useTranslation } from "react-i18next";
import { Cog, FlaskConical, History, Info, Sparkles, Cpu } from "lucide-react";
import { FileText, LayoutDashboard, ListChecks, Users } from "lucide-react"; // Fork
import { Cloud, MessageCircleQuestion, SlidersHorizontal } from "lucide-react"; // Fork
import { DashboardSection } from "../fork/dashboard/DashboardSection"; // Fork
import { TranscriptionsSection } from "../fork/transcriptions/TranscriptionsSection"; // Fork
import { ParticipantsSection } from "../fork/participants/ParticipantsSection"; // Fork
import { TasksSection } from "../fork/tasks/TasksSection"; // Fork
import { AskSection } from "../fork/ask/AskSection"; // Fork
import { CloudSection } from "../fork/cloud/CloudSection"; // Fork
import { CloudAlert } from "../fork/cloud/CloudAlert"; // Fork
import { NAVIGATE_EVENT } from "../fork/shared/navigation"; // Fork
import { UpdatePrompt } from "../fork/update/UpdatePrompt"; // Fork
import HandyTextLogo from "./icons/HandyTextLogo";
import { useSettings } from "../hooks/useSettings";
import {
  GeneralSettings,
  AdvancedSettings,
  HistorySettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
} from "./settings";

export type SidebarSection = keyof typeof SECTIONS_CONFIG;

interface IconProps {
  width?: number | string;
  height?: number | string;
  size?: number | string;
  className?: string;
  [key: string]: any;
}

interface SectionConfig {
  labelKey: string;
  icon: React.ComponentType<IconProps>;
  /** `null` when App renders the section itself (Debug, with its handlers). */
  component: React.ComponentType | null;
  enabled: (settings: any) => boolean;
}

export const SECTIONS_CONFIG = {
  general: {
    labelKey: "sidebar.general",
    icon: SlidersHorizontal, // Fork: the logo above is this app's mark
    component: GeneralSettings,
    enabled: () => true,
  },
  history: {
    labelKey: "sidebar.history",
    icon: History,
    component: HistorySettings,
    enabled: () => true,
  },
  // Fork: Dashboard tab (src/fork/dashboard)
  dashboard: {
    labelKey: "sidebar.dashboard",
    icon: LayoutDashboard,
    component: DashboardSection,
    enabled: () => true,
  },
  transcriptions: {
    labelKey: "sidebar.transcriptions",
    icon: FileText,
    component: TranscriptionsSection,
    enabled: () => true,
  },
  participants: {
    labelKey: "sidebar.participants",
    icon: Users,
    component: ParticipantsSection,
    enabled: () => true,
  },
  tasks: {
    labelKey: "sidebar.tasks",
    icon: ListChecks,
    component: TasksSection,
    enabled: () => true,
  },
  ask: {
    labelKey: "sidebar.ask",
    icon: MessageCircleQuestion,
    component: AskSection,
    enabled: () => true,
  },
  cloud: {
    labelKey: "sidebar.cloud",
    icon: Cloud,
    component: CloudSection,
    enabled: () => true,
  },
  models: {
    labelKey: "sidebar.models",
    icon: Cpu,
    component: ModelsSettings,
    enabled: () => true,
  },
  advanced: {
    labelKey: "sidebar.advanced",
    icon: Cog,
    component: AdvancedSettings,
    enabled: () => true,
  },
  postprocessing: {
    labelKey: "sidebar.postProcessing",
    icon: Sparkles,
    component: PostProcessingSettings,
    enabled: (settings) => settings?.post_process_enabled ?? false,
  },
  debug: {
    labelKey: "sidebar.debug",
    icon: FlaskConical,
    component: null,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: {
    labelKey: "sidebar.about",
    icon: Info,
    component: AboutSettings,
    enabled: () => true,
  },
} as const satisfies Record<string, SectionConfig>;

interface SidebarProps {
  activeSection: SidebarSection;
  onSectionChange: (section: SidebarSection) => void;
}

export const Sidebar: React.FC<SidebarProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();

  // Fork: the fork's tabs open each other (src/fork/shared/navigation.ts).
  React.useEffect(() => {
    const go = (e: Event) =>
      onSectionChange((e as CustomEvent<SidebarSection>).detail);
    window.addEventListener(NAVIGATE_EVENT, go);
    return () => window.removeEventListener(NAVIGATE_EVENT, go);
  }, [onSectionChange]);

  const availableSections = Object.entries(SECTIONS_CONFIG)
    .filter(([_, config]) => config.enabled(settings))
    .map(([id, config]) => ({ id: id as SidebarSection, ...config }));

  return (
    <div className="flex flex-col w-40 h-full border-e border-line items-center px-2">
      <HandyTextLogo width={120} className="m-4 shrink-0" /> {/* Fork */}
      {/* Fork: offers new versions of this fork */}
      <UpdatePrompt />
      {/* Fork: scrolls, and closer rows, for the tabs to fit the window */}
      <div className="flex flex-col w-full items-center gap-1 pt-2 border-t border-line min-h-0 overflow-y-auto">
        {availableSections.map((section) => {
          const Icon = section.icon;
          const isActive = activeSection === section.id;

          return (
            <div
              key={section.id}
              className={`flex gap-2 items-center px-2 py-1.5 shrink-0 w-full rounded-lg cursor-pointer transition-colors ${
                isActive
                  ? "bg-background-ui text-white" // Fork: readable on the brand blue
                  : "hover:bg-line hover:opacity-100 opacity-85"
              }`}
              onClick={() => onSectionChange(section.id)}
            >
              <Icon width={24} height={24} className="shrink-0" />
              <p
                className="text-sm font-medium truncate"
                title={t(section.labelKey)}
              >
                {t(section.labelKey)}
              </p>
              {section.id === "cloud" && <CloudAlert /> /* Fork */}
            </div>
          );
        })}
      </div>
    </div>
  );
};
