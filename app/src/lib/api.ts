import { invoke } from "@tauri-apps/api/core";

export type NodeKind = "Small" | "Notable" | "Keystone" | "JewelSocket" | "Mastery" | "ClassStart" | "AscendancyStart";
export interface PlanStep { node_id: number; name: string; kind: NodeKind; checkpoint: string }
export interface Plan { class_name: string; steps: PlanStep[]; ascendancy_steps: PlanStep[]; warnings: string[] }
export interface StoredPlan { id: number; character: string | null; title: string; plan: Plan; done: boolean[] }
export interface Settings { client_txt: string | null; overlay_x: number; overlay_y: number; hotkey: string; account_name: string; base_filter: string | null; filter_on: boolean }
export interface ClientTxtStatus { path: string; exists: boolean }
export interface LevelUpPayload {
  character: string;
  level: number;
  plan_id: number;
  steps: [number, PlanStep][];
  next_notable: [string, number] | null;
  stage_changed: string | null;
  gems: string[];
}

export const importBuild = (code: string, title: string, character: string | null) =>
  invoke<StoredPlan>("import_build", { code, title, character });
export const getActivePlan = () => invoke<StoredPlan | null>("get_active_plan");
export const setStepDone = (planId: number, index: number, done: boolean) =>
  invoke<void>("set_step_done", { planId, index, done });
export const treeSvg = (planId: number) => invoke<string>("tree_svg", { planId });
export const getSettings = () => invoke<Settings>("get_settings");
export const setSettings = (s: Settings) => invoke<void>("set_settings", { s });
export const clientTxtStatus = () => invoke<ClientTxtStatus>("client_txt_status");
export const nodeStats = (ids: number[]) => invoke<string[][]>("node_stats", { ids });
export const overlayState = () => invoke<LevelUpPayload | null>("overlay_state");

// ---- Build library ----
export type Style = "LeagueStarter" | "Budget" | "Endgame";
export type Defense = "Life" | "EnergyShield" | "Hybrid" | "Ward";
export interface StageRule { name: string; title_match: string; from_level: number; to_level: number }
export interface CatalogEntry {
  id: string; name: string; class: string; ascendancy: string; main_skill: string; style: Style;
  description: string; author: string; guide_url: string; pob_url: string; patch: string; defense: Defense; stages: StageRule[];
}
export interface Stage { title: string; from_level: number; to_level: number }
export interface Gem { name: string; level: number; quality: number; enabled: boolean }
export interface SkillGroup { slot: string | null; label: string | null; enabled: boolean; gems: Gem[]; main_active: number }
export type Rarity = "Normal" | "Magic" | "Rare" | "Unique" | "Relic";
export interface GuideItem { rarity: Rarity; name: string; base: string; core: string[]; support: string[]; implicits: string[] }
export interface GearSlot { slot: string; item: GuideItem }
export interface GuideStage { stage: Stage; gems: SkillGroup[]; main_skill: string | null; gear: GearSlot[]; jewels: GuideItem[] }
export interface BuildGuide { entry_id: string; plan: Plan; stages: GuideStage[] }
export interface GuideView { guide: BuildGuide; stage: number; level: number }
export type Character = [name: string, cls: string, level: number];

export const STYLE_LABEL: Record<Style, string> = { LeagueStarter: "Khởi đầu league", Budget: "Giá rẻ", Endgame: "Cuối game" };

export const listCatalog = () => invoke<CatalogEntry[]>("list_catalog");
export const listCharacters = () => invoke<Character[]>("list_characters");
export const chooseBuild = (character: string, entryId: string) => invoke<BuildGuide>("choose_build", { character, entryId });
export const refreshBuild = (character: string) => invoke<BuildGuide>("refresh_build", { character });
export const getGuide = (character: string) => invoke<GuideView | null>("get_guide", { character });
export const addBuildLink = (link: string, character: string | null = null) =>
  invoke<CatalogEntry>("add_build_link", { link, character });
export const openNinjaBuilds = (cls: string | null = null) => invoke<void>("open_ninja_builds", { class: cls });
export const planFor = (character: string) => invoke<StoredPlan | null>("plan_for", { character });
export const addCharacter = (name: string, cls: string, level: number) => invoke<void>("add_character", { name, class: cls, level });

export interface SyncResult { character: string; ticked: number; unticked: number }
/** Ticks the plan to match the passives taken in game (public profile on pathofexile.com). */
export const syncPassives = (character: string) => invoke<SyncResult>("sync_passives", { character });

export interface FilterStatus { path: string; base: string | null; stage: string; search: string[] }
/** Writes poe-companion.filter (suggested gear highlighted) for the character's current stage. */
export const makeFilter = (character: string) => invoke<FilterStatus>("make_filter", { character });

/** Socket colour per gem: "R" | "G" | "B" | "W" (any). */
export const gemColours = (names: string[]) => invoke<string[]>("gem_colours", { names });
/** The current stage of the build the last-seen character follows, for the overlay. */
export const overlayGuide = () => invoke<GuideStage | null>("overlay_guide");
/** Hides the overlay and gives the mouse back to the game. */
export const closeOverlay = () => invoke<void>("close_overlay");
export const saveOverlayPosition = () => invoke<void>("save_overlay_position");

/** Pages of the main window that show the chosen build. */
export type BuildPage = "now" | "passive" | "gem" | "gear" | "filter";
