<script lang="ts">
  import {
    getGuide, getSettings, listCatalog, planFor, refreshBuild, setSettings, setStepDone, syncPassives, treeSvg,
    type CatalogEntry, type SyncResult, type GuideItem, type GuideView, type StoredPlan,
  } from "./lib/api";

  let { character, tick = 0, onchange }: { character: string; tick?: number; onchange: () => void } = $props();

  import NowPanel from "./NowPanel.svelte";
  import HighlightPanel from "./HighlightPanel.svelte";
  import { listen } from "@tauri-apps/api/event";

  type Tab = "now" | "passive" | "gem" | "gear" | "jewel";
  let view = $state<GuideView | null>(null);
  let entry = $state<CatalogEntry | null>(null);
  let plan = $state<StoredPlan | null>(null);
  let svg = $state("");
  let selected = $state(0);
  let tab = $state<Tab>("now");
  let error = $state("");
  let busy = $state(false);

  let st = $derived(view?.guide.stages[selected]);

  async function load() {
    view = await getGuide(character);
    if (view) {
      selected = view.stage;
      entry = (await listCatalog()).find((e) => e.id === view!.guide.entry_id) ?? null;
    }
    plan = await planFor(character);
    svg = plan ? await treeSvg(plan.id) : "";
  }

  async function refresh() {
    error = "";
    busy = true;
    try {
      await refreshBuild(character);
      await load();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function toggle(i: number, done: boolean) {
    if (!plan) return;
    await setStepDone(plan.id, i, done);
    plan = await planFor(character);
    svg = plan ? await treeSvg(plan.id) : "";
  }

  // ---- Passives taken in game, read from the public profile ----
  let account = $state("");
  let syncing = $state(false);
  let syncMsg = $state("");

  async function saveAccount(name: string) {
    const s = await getSettings();
    await setSettings({ ...s, account_name: name.trim() });
    account = name.trim();
    if (account) await sync();
  }

  async function sync() {
    syncing = true;
    syncMsg = "";
    try {
      const r = await syncPassives(character);
      syncMsg = r.ticked + r.unticked ? `Đã cập nhật: +${r.ticked} điểm đã lấy${r.unticked ? `, bỏ ${r.unticked} điểm đã hoàn` : ""}.` : "Đã khớp với game.";
      await reloadPlan();
    } catch (e) {
      syncMsg = String(e);
    } finally {
      syncing = false;
    }
  }

  async function reloadPlan() {
    plan = await planFor(character);
    svg = plan ? await treeSvg(plan.id) : "";
  }

  getSettings().then((s) => (account = s.account_name ?? ""));
  // The app also syncs on its own every 90 s while you play.
  listen<SyncResult>("passives-synced", (e) => {
    if (e.payload.character === character) reloadPlan();
  });

  $effect(() => {
    character;
    tick;
    load();
  });
</script>

{#snippet item(it: GuideItem)}
  <div class="item {it.rarity}">
    <div class="iname">{it.name}{#if it.base && it.base !== it.name}<span class="base"> · {it.base}</span>{/if}</div>
    {#each it.implicits as m}<div class="impl">{m}</div>{/each}
    {#each it.core as m}<div class="core">{m}</div>{/each}
    {#each it.support as m}<div class="sup">{m}</div>{/each}
  </div>
{/snippet}

{#if !view}
  <p>Đang tải build… (nếu lâu, bấm "Đổi build" để chọn lại)</p>
  <button onclick={onchange}>Đổi build</button>
{:else}
  <section>
    <div class="head">
      <h2>{entry?.name ?? view.guide.entry_id} <small>· {character}, lv {view.level}</small></h2>
      <div class="btns">
        {#if entry}<a href={entry.guide_url} target="_blank" rel="noreferrer">Hướng dẫn gốc</a>{/if}
        <button onclick={refresh} disabled={busy}>{busy ? "Đang tải lại…" : "Tải lại build"}</button>
        <button onclick={onchange}>Đổi build</button>
      </div>
    </div>
    {#if error}<p class="bad">{error}</p>{/if}

    <div class="stages">
      {#each view.guide.stages as s, i}
        <button class="stage" class:now={i === view.stage} class:sel={i === selected} onclick={() => (selected = i)}>
          <div>{s.stage.title}</div>
          <small>Lv {s.stage.from_level}–{s.stage.to_level}</small>
        </button>
      {/each}
    </div>

    <div class="tabs">
      {#each [["now", "Bây giờ làm gì"], ["passive", "Passive"], ["gem", "Gem"], ["gear", "Trang bị"], ["jewel", "Jewel"]] as [k, label]}
        <button class:active={tab === k} onclick={() => (tab = k as Tab)}>{label}</button>
      {/each}
    </div>

    {#if tab === "now" && st}
      {#if selected !== view.stage}<p class="hint">Đang xem mốc khác, không phải mốc hiện tại của bạn.</p>{/if}
      <NowPanel
        {st}
        prev={view.guide.stages[selected - 1] ?? null}
        next={view.guide.stages[selected + 1] ?? null}
        {plan}
        level={view.level}
        ontick={(i) => toggle(i, true)}
        {account}
        {syncing}
        {syncMsg}
        onsync={sync}
        onaccount={saveAccount}
      />
      {#if selected === view.stage}<HighlightPanel {character} />{/if}
    {:else if tab === "passive"}
      {#if plan}
        {#if plan.plan.warnings.length}
          <div class="warn">{#each plan.plan.warnings as w}<div>{w}</div>{/each}</div>
        {/if}
        <div class="cols">
          <ol>
            {#each plan.plan.steps as s, i}
              <li class={s.kind} class:done={plan.done[i]}>
                <label>
                  <input type="checkbox" checked={plan.done[i]} onchange={(e) => toggle(i, e.currentTarget.checked)} />
                  {s.name}
                </label>
                <span class="cp">{s.checkpoint}</span>
              </li>
            {/each}
          </ol>
          <div class="tree">{@html svg}</div>
        </div>
        {#if plan.plan.ascendancy_steps.length}
          <h3>Ascendancy</h3>
          <ol>{#each plan.plan.ascendancy_steps as s}<li class={s.kind}>{s.name}</li>{/each}</ol>
        {/if}
      {:else}
        <p>Chưa có thứ tự passive.</p>
      {/if}
    {:else if tab === "gem" && st}
      {#each st.gems as g}
        <div class="group" class:off={!g.enabled}>
          <div class="slot">{g.label ?? g.slot ?? "Nhóm gem"}{g.enabled ? "" : " (tắt trong PoB)"}</div>
          {#each g.gems as gem}
            <span class="gem" class:main={gem.name === st.main_skill} class:off={!gem.enabled}>{gem.name} <small>{gem.level}/{gem.quality}</small></span>
          {/each}
        </div>
      {:else}<p>Mốc này không có gem.</p>{/each}
    {:else if tab === "gear" && st}
      <p class="hint">Vàng = dòng core, xám = dòng hỗ trợ (gợi ý tự động).</p>
      {#if selected === view.stage}<HighlightPanel {character} />{/if}
      <div class="grid">
        {#each st.gear as g}
          <div><div class="slot">{g.slot}</div>{@render item(g.item)}</div>
        {:else}<p>Mốc này không có trang bị.</p>{/each}
      </div>
    {:else if tab === "jewel" && st}
      <p class="hint">Vàng = dòng core, xám = dòng hỗ trợ (gợi ý tự động).</p>
      {#if selected === view.stage}<HighlightPanel {character} />{/if}
      <div class="grid">
        {#each st.jewels as j}{@render item(j)}{:else}<p>Jewel chỉ có ở mốc cuối của build.</p>{/each}
      </div>
    {/if}
  </section>
{/if}

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap; }
  .btns { display: flex; gap: 8px; align-items: center; }
  a { color: #93c5fd; }
  .bad { color: #f87171; }
  .stages { display: flex; gap: 6px; overflow-x: auto; margin: 10px 0; }
  .stage { background: #222; color: inherit; border: 1px solid #444; border-radius: 4px; padding: 6px 10px; text-align: left; cursor: pointer; }
  .stage.now { border-color: #4ade80; }
  .stage.sel { background: #2d3b2f; }
  .tabs { display: flex; gap: 4px; border-bottom: 1px solid #444; margin-bottom: 10px; }
  .tabs button { background: none; color: #aaa; border: 0; padding: 6px 12px; cursor: pointer; }
  .tabs button.active { color: #fff; border-bottom: 2px solid #4ade80; }
  .group { margin-bottom: 8px; }
  .group.off { opacity: 0.5; }
  .slot { color: #999; font-size: 12px; }
  .gem { display: inline-block; background: #22303a; border-radius: 3px; padding: 2px 6px; margin: 2px; }
  .gem.main { font-weight: 700; background: #1f4a2c; }
  .gem.off { text-decoration: line-through; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  .item { background: #1b1b22; border: 1px solid #333; padding: 6px 8px; border-radius: 4px; font-size: 13px; }
  .iname { font-weight: 600; }
  .item.Unique .iname { color: #c9802e; }
  .item.Rare .iname { color: #e8e070; }
  .item.Magic .iname { color: #8888ff; }
  .base { color: #aaa; font-weight: 400; }
  .impl { color: #8fb3d9; border-bottom: 1px solid #333; }
  .core { color: #f0c36b; }
  .sup { color: #9a9a9a; }
  .hint { color: #999; font-size: 12px; }
  .warn { background: #3b3214; border: 1px solid #a16207; padding: 8px; margin-bottom: 8px; }
  .cols { display: flex; gap: 16px; align-items: flex-start; }
  ol { flex: 1; max-height: 420px; overflow-y: auto; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Keystone { color: #f0c36b; }
  li.Mastery { color: #93c5fd; }
  li.done { opacity: 0.45; }
  .cp { color: #888; font-size: 12px; margin-left: 6px; }
  .tree { flex: 0 0 320px; }
</style>
