<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { nodeStats, overlayState, setStepDone, treeSvg, type LevelUpPayload } from "./lib/api";

  const HIDE_AFTER_MS = 10_000;

  let data = $state<LevelUpPayload | null>(null);
  let stats = $state<string[][]>([]);
  let interactive = $state(false);
  let svg = $state("");
  let timer: ReturnType<typeof setTimeout> | undefined;

  function scheduleHide() {
    clearTimeout(timer);
    if (!interactive) timer = setTimeout(() => getCurrentWindow().hide(), HIDE_AFTER_MS);
  }

  async function show(p: LevelUpPayload) {
    data = p;
    stats = await nodeStats(p.steps.map(([, s]) => s.node_id));
    if (interactive) svg = await treeSvg(p.plan_id);
    scheduleHide();
  }

  /// Re-reads the plan from the app, so the list refills after a ✓ and never
  /// shows a stale or replaced plan.
  async function reload() {
    const p = await overlayState();
    if (p) await show(p);
    else {
      data = null;
      svg = "";
    }
  }

  async function markDone(index: number) {
    if (!data) return;
    await setStepDone(data.plan_id, index, true);
    await reload();
  }

  listen<LevelUpPayload>("level-up", (e) => show(e.payload));
  // Passives taken in game were read from the profile: refresh the list.
  listen("passives-synced", () => {
    if (data) reload();
  });
  listen<string>("no-plan", () => {
    data = null;
    svg = "";
  });
  listen<boolean>("overlay-interactive", async (e) => {
    interactive = e.payload;
    if (interactive) await reload();
    scheduleHide();
  });
</script>

<div class="box" class:interactive>
  {#if data}
    <div class="title">Lv {data.level} → Nên lấy tiếp:</div>
    <ol>
      {#each data.steps as [index, s], k}
        <li class={s.kind}>
          {#if interactive}<button onclick={() => markDone(index)} title="Đã lấy">✓</button>{/if}
          {s.name}
          {#if stats[k]?.[0]}<span class="stat">{stats[k][0]}</span>{/if}
        </li>
      {/each}
    </ol>
    {#if data.stage_changed}
      <div class="stage">
        Sang mốc <b>{data.stage_changed}</b>{#if data.gems.length}: đổi gem → <b>{data.gems[0]}</b>{#if data.gems.length > 1} + {data.gems.slice(1).join(", ")}{/if}{/if}
      </div>
    {/if}
    {#if data.next_notable}
      <div class="foot">Còn {data.next_notable[1]} điểm tới {data.next_notable[0]}</div>
    {/if}
    {#if interactive && svg}<div class="tree">{@html svg}</div>{/if}
  {:else}
    <div class="title">Nhân vật này chưa chọn build. Mở cửa sổ chính để chọn hướng build.</div>
  {/if}
</div>

<style>
  .box { background: rgba(0, 0, 0, 0.75); color: #fff; font: 14px system-ui, sans-serif; padding: 8px 12px; border-radius: 6px; }
  .box.interactive { outline: 1px solid #4ade80; }
  .title { font-weight: 600; margin-bottom: 4px; }
  ol { margin: 0; padding-left: 20px; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Mastery { color: #93c5fd; }
  .stat { display: block; color: #bbb; font-size: 12px; }
  .foot { margin-top: 4px; color: #c9a64a; }
  button { background: #166534; color: #fff; border: 0; border-radius: 3px; margin-right: 4px; cursor: pointer; }
  .tree { margin-top: 6px; }
  .stage { margin-top: 6px; padding: 4px 6px; background: rgba(22, 101, 52, 0.6); border-radius: 4px; }
</style>
