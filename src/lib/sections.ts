// The sections of an open project, in the order and the groups the sidebar has them.
import { t } from "../i18n";

/** The route of the hackrom, stage by stage; its maps and its story; what is invented for it; how it looks and sounds. */
export type Section = "route" | "maps" | "story" | "mons" | "things" | "drawings" | "sounds";

/** The first one goes by itself, before them all: it is where a project opens. */
export const GROUPS = [
  { id: "world", sections: ["maps", "story"] },
  { id: "creatures", sections: ["mons", "things"] },
  { id: "look", sections: ["drawings", "sounds"] },
] as const satisfies readonly { id: string; sections: readonly Section[] }[];

export const SECTION_ICON: Record<Section, string> = { route: "🧭", maps: "🗺️", story: "📖", mons: "✨", things: "🎒", drawings: "🎨", sounds: "🎵" };

/** What a section is called: the same in the sidebar, over it and in the guide. */
export const sectionName = (s: Section) => t(`nav.sections.${s}`);
