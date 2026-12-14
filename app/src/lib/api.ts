import { invoke } from "@tauri-apps/api/core";

export type NodeKind = "Small" | "Notable" | "Keystone" | "JewelSocket" | "Mastery" | "ClassStart" | "AscendancyStart";
export interface PlanStep { node_id: number; name: string; kind: NodeKind; checkpoint: string }
export interface Plan { class_name: string; steps: PlanStep[]; ascendancy_steps: PlanStep[]; warnings: string[] }
export interface StoredPlan { id: number; character: string | null; title: string; plan: Plan; done: boolean[] }
export interface Settings { client_txt: string | null; overlay_x: number; overlay_y: number; hotkey: string; account_name: string; base_filter: string | null; filter_on: boolean; price_on_copy: boolean; league: string | null }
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
export interface GuideStage { stage: Stage; gems: SkillGroup[]; main_skill: string | null; gear: GearSlot[]; jewels: GuideItem[]; notes?: string[] }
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
export const openNinjaBuilds = (cls: string | null = null, character: string | null = null) =>
  invoke<void>("open_ninja_builds", { class: cls, character });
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

// ---- Price check ----
export interface Item {
  class: string; rarity: string; name: string; base: string; links: number; gem_level: number | null;
  quality: number; corrupted: boolean; map_tier: number | null; stack: number | null; item_level: number | null;
}
export interface Price { chaos: number; divine: number; total_chaos: number; listings: number | null; matched: string }
export interface TradeFilter { id: string; text: string; value: number | null; min: number | null; enabled: boolean }
export interface RareListing { amount: number; currency: string; chaos: number | null; seller: string; indexed: string }
export interface RareResult { filters: TradeFilter[]; listings: RareListing[]; total: number; url: string; estimate: number | null }
export interface PriceResult {
  id: number; text: string; item: Item; price: Price | null; league: string; trade_url: string;
  rare: RareResult | null; rare_pending: boolean; rare_error: string | null;
}
/** Prices item text copied in game with Ctrl+C. */
export const priceCheck = (text: string) => invoke<PriceResult>("price_check", { text });
/** Searches the trade site again for a rare with the chosen stat lines. */
export const rareSearch = (text: string, filters: TradeFilter[]) => invoke<RareResult>("rare_search", { text, filters });
/** "12c" / "1.5c" for a chaos amount. */
export const fmtChaos = (c: number) => (c >= 10 ? `${Math.round(c)}c` : `${c.toFixed(1)}c`);
/** "5 phút" style age of a listing. */
export function ago(iso: string): string {
  const m = Math.max(0, Math.round((Date.now() - Date.parse(iso)) / 60000));
  if (!isFinite(m)) return "";
  if (m < 60) return `${m} phút`;
  if (m < 48 * 60) return `${Math.round(m / 60)} giờ`;
  return `${Math.round(m / 1440)} ngày`;
}
export const openTrade = (url: string) => invoke<void>("open_trade", { url });

/** "12.5c" / "3.2 div" — divines once an item is worth at least one. */
export function fmtPrice(p: Price, total = false): string {
  const c = total ? p.total_chaos : p.chaos;
  const d = total ? p.divine * (p.total_chaos / Math.max(p.chaos, 1e-9)) : p.divine;
  if (d >= 1) return `${d.toFixed(d >= 10 ? 0 : 1)} div`;
  return `${c >= 10 ? Math.round(c) : c.toFixed(1)}c`;
}
