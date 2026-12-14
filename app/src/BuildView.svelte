<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import {
    getGuide, getSettings, listCatalog, planFor, refreshBuild, setStepDone, syncPassives, treeSvg,
    STYLE_LABEL, type BuildPage as Page, type CatalogEntry, type GuideItem, type GuideView, type StoredPlan, type SyncResult,
  } from "./lib/api";
  import NowPanel from "./NowPanel.svelte";
  import GemLinks from "./GemLinks.svelte";
  import HighlightPanel from "./HighlightPanel.svelte";


  let { character, page, tick = 0, onpick, onsettings }: {
    character: string;
    page: Page;
    tick?: number;
    onpick: () => void;
    onsettings: () => void;
  } = $props();

  let view = $state<GuideView | null>(null);
  let entry = $state<CatalogEntry | null>(null);
  let plan = $state<StoredPlan | null>(null);
  let svg = $state("");
  let selected = $state(0);
  let error = $state("");
  let busy = $state(false);
  let account = $state("");
  let syncing = $state(false);
  let syncMsg = $state("");

  let st = $derived(view?.guide.stages[selected]);
  const SLOT_VI: Record<string, string> = {
    "Body Armour": "Áo giáp", Helmet: "Mũ", Gloves: "Găng tay", Boots: "Giày", "Weapon 1": "Vũ khí",
    "Weapon 2": "Tay trái", Amulet: "Dây chuyền", "Ring 1": "Nhẫn 1", "Ring 2": "Nhẫn 2", Belt: "Thắt lưng",
  };
  let progress = $derived.by(() => {
    if (!view) return 0;
    const n = view.guide.stages.length;
    const s = view.guide.stages[view.stage].stage;
    const span = Math.max(1, s.to_level - s.from_level);
    const inStage = Math.min(1, Math.max(0, (view.level - s.from_level) / span));
    return ((view.stage + inStage) / n) * 100;
  });

  async function load() {
    view = await getGuide(character);
    if (view) {
      selected = view.stage;
      entry = (await listCatalog()).find((e) => e.id === view!.guide.entry_id) ?? null;
    }
    await reloadPlan();
    account = (await getSettings()).account_name ?? "";
  }

  async function reloadPlan() {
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
    await reloadPlan();
  }

  async function sync() {
    syncing = true;
    syncMsg = "";
    try {
      const r = await syncPassives(character);
      syncMsg = r.ticked + r.unticked ? `Đã cập nhật: +${r.ticked} điểm${r.unticked ? `, bỏ ${r.unticked} điểm đã hoàn` : ""}.` : "Đã khớp với game.";
      await reloadPlan();
    } catch (e) {
      syncMsg = String(e);
    } finally {
      syncing = false;
    }
  }

  // The app also syncs by itself every 90 s while you play.
  listen<SyncResult>("passives-synced", (e) => {
    if (e.payload.character === character) reloadPlan();
  });

  $effect(() => {
    character;
    tick;
    load();
  });
</script>

{#snippet item(it: GuideItem, slot: string | null)}
  <div class="item {it.rarity}">
    {#if slot}<div class="k">{slot}</div>{/if}
    <div class="iname">{it.name}{#if it.base && it.base !== it.name}<span class="base"> · {it.base}</span>{/if}</div>
    {#each it.implicits as m}<div class="impl">{m}</div>{/each}
    {#each it.core as m}<div class="core">{m}</div>{/each}
    {#each it.support as m}<div class="sup">{m}</div>{/each}
  </div>
{/snippet}

{#if !view}
  <div class="card">
    <p>Đang tải build… Nếu lâu quá, bấm "Đổi build" để chọn lại.</p>
    <button onclick={onpick}>Đổi build</button>
  </div>
{:else}
  <header>
    <h1>{entry?.name ?? view.guide.entry_id}
      {#if entry}<small>{entry.ascendancy || entry.class} · {STYLE_LABEL[entry.style]}</small>{/if}
    </h1>
    <div class="row">
      {#if entry?.guide_url}<a class="btnlink" href={entry.guide_url} target="_blank" rel="noreferrer">Hướng dẫn gốc ↗</a>{/if}
      <button onclick={refresh} disabled={busy} title="Tải lại build từ link gốc">{busy ? "Đang tải…" : "⟳"}</button>
    </div>
  </header>
  {#if error}<p class="bad">{error}</p>{/if}

  {#if page !== "filter"}
    <div class="stages">
      {#each view.guide.stages as s, i}
        <button class="st" class:done={i < view.stage} class:cur={i === view.stage} class:sel={i === selected} onclick={() => (selected = i)}>
          <b>{s.stage.title}</b>
          Lv {s.stage.from_level}–{s.stage.to_level}{i === view.stage ? " · bạn ở đây" : ""}
        </button>
      {/each}
    </div>
    <div class="prog"><i style="width: {progress}%"></i></div>
    {#if selected !== view.stage}
      <p class="other">Đang xem mốc khác. <button class="linkbtn" onclick={() => (selected = view!.stage)}>Quay về mốc của bạn</button></p>
    {/if}
  {/if}

  {#if page === "now" && st}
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
      {onsettings}
    />
  {:else if page === "passive"}
    {#if plan}
      {#if plan.plan.warnings.length}
        <div class="warn">{#each plan.plan.warnings as w}<div>{w}</div>{/each}</div>
      {/if}
      <div class="cols">
        <div class="card list">
          <h2>Thứ tự lấy passive <em>{plan.done.filter(Boolean).length}/{plan.plan.steps.length} điểm</em></h2>
          <ol>
            {#each plan.plan.steps as s, i}
              <li class={s.kind} class:done={plan.done[i]}>
                <label><input type="checkbox" checked={plan.done[i]} onchange={(e) => toggle(i, e.currentTarget.checked)} /> {s.name}</label>
              </li>
            {/each}
          </ol>
          {#if plan.plan.ascendancy_steps.length}
            <h2>Ascendancy</h2>
            <ol>{#each plan.plan.ascendancy_steps as s}<li class={s.kind}>{s.name}</li>{/each}</ol>
          {/if}
        </div>
        <div class="card tree">{@html svg}</div>
      </div>
    {:else}
      <p>Chưa có thứ tự passive.</p>
    {/if}
  {:else if page === "gem" && st}
    <div class="card">
      <h2>Gem & link <em>đỏ = Sức mạnh · xanh lá = Nhanh nhẹn · xanh dương = Trí tuệ</em></h2>
      <p class="hint">Mỗi khung là một món đồ: tìm món có đủ lỗ màu nối liền nhau rồi gắn các gem bên phải vào.</p>
      <GemLinks groups={st.gems} main={st.main_skill} />
    </div>
  {:else if page === "gear" && st}
    <div class="card">
      <h2>Trang bị <em>vàng = dòng quan trọng · xám = dòng phụ</em></h2>
      <div class="items">
        {#each st.gear as g}{@render item(g.item, SLOT_VI[g.slot] ?? g.slot)}{:else}<p>Mốc này không có trang bị.</p>{/each}
      </div>
    </div>
    <div class="card" style="margin-top: 14px">
      <h2>Jewel</h2>
      <div class="items">
        {#each st.jewels as j}{@render item(j, null)}{:else}<p class="hint">Jewel chỉ có ở mốc cuối của build.</p>{/each}
      </div>
    </div>
  {:else if page === "filter"}
    <HighlightPanel {character} />
  {/if}
{/if}

<style>
  header { display: flex; justify-content: space-between; align-items: center; gap: 12px; }
  h1 { margin: 0; font-size: 20px; }
  h1 small { color: var(--dim); font-weight: 400; font-size: 13px; margin-left: 8px; }
  .btnlink { border: 1px solid var(--line); background: var(--panel2); border-radius: 8px; padding: 7px 12px; color: var(--text); text-decoration: none; }
  .stages { display: flex; gap: 6px; margin: 14px 0 6px; overflow-x: auto; }
  .st { flex: 1; min-width: 110px; text-align: left; padding: 8px; border-radius: 8px; background: var(--panel); font-size: 12px; color: var(--dim); }
  .st b { display: block; color: var(--text); font-size: 13px; }
  .st.done { opacity: 0.55; }
  .st.cur { border-color: var(--gold); background: #231f15; }
  .st.cur b { color: var(--gold); }
  .st.sel:not(.cur) { border-color: #5a5a66; background: var(--panel2); opacity: 1; }
  .prog { height: 6px; background: var(--panel2); border-radius: 3px; overflow: hidden; margin-bottom: 16px; }
  .prog i { display: block; height: 100%; background: linear-gradient(90deg, var(--gold-dim), var(--gold)); }
  .other { color: var(--amber); font-size: 13px; margin: -6px 0 12px; }
  .linkbtn { background: none; border: 0; color: #93c5fd; padding: 0; text-decoration: underline; }
  .warn { background: #3b3214; border: 1px solid #a16207; padding: 8px; margin-bottom: 8px; border-radius: 8px; }
  .cols { display: grid; grid-template-columns: 1fr 360px; gap: 14px; align-items: start; }
  .list ol { max-height: 520px; overflow-y: auto; margin: 0; padding-left: 26px; }
  .list li { padding: 2px 0; }
  .list label { display: inline; color: var(--text); font-size: 14px; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Keystone { color: #f0c36b; }
  li.Mastery { color: #93c5fd; }
  li.done { opacity: 0.45; }
  .tree :global(svg) { width: 100%; height: auto; }
  .items { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 10px; }
  .item { background: var(--panel2); border: 1px solid var(--line); padding: 10px; border-radius: 10px; font-size: 13px; }
  .k { font-size: 11px; color: var(--dim); text-transform: uppercase; }
  .iname { font-weight: 600; margin: 2px 0 4px; }
  .item.Unique .iname { color: #d9822b; }
  .item.Rare .iname { color: #e8e070; }
  .item.Magic .iname { color: #8888ff; }
  .base { color: var(--dim); font-weight: 400; }
  .impl { color: #8fb3d9; border-bottom: 1px solid var(--line); padding-bottom: 2px; margin-bottom: 2px; }
  .core { color: #e8c56a; }
  .sup { color: var(--dim); }
</style>
