import { invoke } from "@tauri-apps/api/core";

export type NodeKind = "Small" | "Notable" | "Keystone" | "JewelSocket" | "Mastery" | "ClassStart" | "AscendancyStart";
export interface PlanStep { node_id: number; name: string; kind: NodeKind; checkpoint: string }
export interface Plan { class_name: string; steps: PlanStep[]; ascendancy_steps: PlanStep[]; warnings: string[] }
export interface StoredPlan { id: number; character: string | null; title: string; plan: Plan; done: boolean[] }
export interface Settings { client_txt: string | null; overlay_x: number; overlay_y: number; hotkey: string }
export interface ClientTxtStatus { path: string; exists: boolean }
export interface LevelUpPayload {
  character: string;
  level: number;
  plan_id: number;
  steps: [number, PlanStep][];
  next_notable: [string, number] | null;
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
