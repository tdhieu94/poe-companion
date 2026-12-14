<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
  import GemLinks from "./GemLinks.svelte";
  import PriceCard from "./PriceCard.svelte";
  import {
    closeOverlay, nodeStats, overlayGuide, overlayState, saveOverlayPosition, setStepDone, treeSvg,
    type GuideStage, type LevelUpPayload, type PriceResult,
  } from "./lib/api";

  const HIDE_AFTER_MS = 10_000;
  const WIDTH = 380;
  type Tab = "passive" | "gem" | "gear";

  let data = $state<LevelUpPayload | null>(null);
  let guide = $state<GuideStage | null>(null);
  let stats = $state<string[][]>([]);
  let interactive = $state(false);
  let collapsed = $state(localStorage.getItem("overlayCollapsed") === "1");
  let tab = $state<Tab>((localStorage.getItem("overlayTab") as Tab) ?? "passive");
  let showTree = $state(false);
  let svg = $state("");
  let box: HTMLDivElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;
  // Last item copied in game with Ctrl+C, shown on top for a few seconds.
  let price = $state<PriceResult | null>(null);
  let pricePending = $state(false);
  let priceTimer: ReturnType<typeof setTimeout> | undefined;
  const win = getCurrentWindow();

  function scheduleHide() {
    clearTimeout(timer);
    if (!interactive) timer = setTimeout(() => win.hide(), HIDE_AFTER_MS);
  }

  async function show(p: LevelUpPayload) {
    data = p;
    stats = await nodeStats(p.steps.map(([, s]) => s.node_id));
    if (interactive && showTree) svg = await treeSvg(p.plan_id);
    scheduleHide();
  }

  /// Re-reads the plan and build stage from the app.
  async function reload() {
    const p = await overlayState();
    guide = await overlayGuide();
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

  function setTab(t: Tab) {
    tab = t;
    collapsed = false;
    localStorage.setItem("overlayTab", t);
    localStorage.setItem("overlayCollapsed", "0");
  }

  function toggleCollapsed() {
    collapsed = !collapsed;
    localStorage.setItem("overlayCollapsed", collapsed ? "1" : "0");
  }

  async function toggleTree() {
    showTree = !showTree;
    svg = showTree && data ? await treeSvg(data.plan_id) : "";
  }

  // The window is only as tall as what it shows, so it never covers more of the game than needed.
  $effect(() => {
    if (!box) return;
    const ro = new ResizeObserver(() => win.setSize(new LogicalSize(WIDTH, Math.ceil(box!.offsetHeight) + 2)));
    ro.observe(box);
    return () => ro.disconnect();
  });

  let moveTimer: ReturnType<typeof setTimeout> | undefined;
  win.onMoved(() => {
    clearTimeout(moveTimer);
    moveTimer = setTimeout(() => saveOverlayPosition(), 500);
  });

  listen<LevelUpPayload>("level-up", async (e) => {
    guide = await overlayGuide();
    await show(e.payload);
  });
  listen<string>("no-plan", () => {
    data = null;
    guide = null;
    svg = "";
  });
  listen<boolean>("overlay-interactive", async (e) => {
    interactive = e.payload;
    if (interactive) await reload();
    scheduleHide();
  });
  listen("price-pending", () => {
    pricePending = true;
    win.show();
  });
  listen<PriceResult>("price-check", (e) => {
    price = e.payload;
    pricePending = false;
    clearTimeout(priceTimer);
    // Rares get longer to read; while the overlay takes clicks the card
    // stays so the player can change the stat lines.
    const ms = e.payload.item.rarity === "Rare" ? 2 * HIDE_AFTER_MS : HIDE_AFTER_MS;
    priceTimer = setTimeout(function hide() {
      if (interactive) priceTimer = setTimeout(hide, HIDE_AFTER_MS);
      else price = null;
    }, ms);
    scheduleHide();
  });
  listen("price-error", () => (pricePending = false));
  listen("passives-synced", () => {
    if (data) reload();
  });

  const SLOT_VI: Record<string, string> = {
    "Body Armour": "Áo", Helmet: "Mũ", Gloves: "Găng", Boots: "Giày", "Weapon 1": "Vũ khí", "Weapon 2": "Tay trái",
    Amulet: "Dây chuyền", "Ring 1": "Nhẫn 1", "Ring 2": "Nhẫn 2", Belt: "Thắt lưng",
  };
</script>

<div class="box" class:interactive bind:this={box}>
  {#if pricePending && !price}<div class="price">Đang tra giá…</div>{/if}
  {#if price}
    <div class="price">
      <PriceCard r={price} clickable={interactive} compact />
      {#if !interactive}<div class="hint">Bấm Ctrl+Shift+O để mở trang trade.</div>{/if}
    </div>
  {/if}
  {#if interactive}
    <div class="bar">
      <span class="drag" role="presentation" onmousedown={() => win.startDragging()} title="Kéo để di chuyển">⠿ POE</span>
      {#if !collapsed}
        <button class:on={tab === "passive"} onclick={() => setTab("passive")}>Passive</button>
        <button class:on={tab === "gem"} onclick={() => setTab("gem")}>Gem</button>
        <button class:on={tab === "gear"} onclick={() => setTab("gear")}>Đồ</button>
      {:else if data}
        <span class="mini">Lv {data.level} · {data.steps[0]?.[1].name ?? "xong passive"}</span>
      {/if}
      <span class="sp"></span>
      <button onclick={toggleCollapsed} title={collapsed ? "Mở rộng" : "Thu nhỏ"}>{collapsed ? "▢" : "–"}</button>
      <button onclick={() => closeOverlay()} title="Ẩn (Ctrl+Shift+O để mở lại)">×</button>
    </div>
  {/if}

  {#if !(interactive && collapsed) && !(price && !interactive)}
    {#if !data && !guide}
      <div class="title">Nhân vật này chưa chọn build. Mở cửa sổ chính để chọn hướng build.</div>
    {:else if !interactive || tab === "passive"}
      {#if data}
        <div class="title">Lv {data.level} → Nên lấy tiếp:</div>
        <ol>
          {#each data.steps as [index, s], k}
            <li class={s.kind}>
              {#if interactive}<button class="ok" onclick={() => markDone(index)} title="Đã lấy">✓</button>{/if}
              {s.name}
              {#if stats[k]?.[0]}<span class="stat">{stats[k][0]}</span>{/if}
            </li>
          {/each}
        </ol>
        {#if data.next_notable}<div class="foot">Còn {data.next_notable[1]} điểm tới {data.next_notable[0]}</div>{/if}
        {#if !interactive && data.stage_changed && guide}
          <div class="stage">Sang mốc <b>{data.stage_changed}</b>: đổi gem như sau</div>
          <GemLinks groups={guide.gems} main={guide.main_skill} compact />
        {/if}
        {#if interactive}
          <button class="link" onclick={toggleTree}>{showTree ? "Ẩn cây passive" : "Xem cây passive"}</button>
          {#if showTree && svg}<div class="tree">{@html svg}</div>{/if}
        {/if}
      {/if}
    {:else if tab === "gem"}
      {#if guide}
        <div class="title">Gem mốc {guide.stage.title}</div>
        <GemLinks groups={guide.gems} main={guide.main_skill} compact />
      {:else}<div class="title">Chưa có build.</div>{/if}
    {:else if tab === "gear"}
      {#if guide}
        <div class="title">Đồ nên tìm (mốc {guide.stage.title})</div>
        {#each guide.gear as g}
          <div class="gear">
            <span class="slot">{SLOT_VI[g.slot] ?? g.slot}</span>
            {#if g.item.rarity === "Unique"}<span class="unique">{g.item.name}</span>
            {:else}<span>{g.item.base || g.item.name}</span>{/if}
            {#each g.item.core.slice(0, 3) as m}<div class="core">{m}</div>{/each}
          </div>
        {:else}<div>Mốc này không có gợi ý đồ.</div>{/each}
        <div class="hint">Đồ đúng gợi ý sẽ nổi bật khi rơi nếu bạn dùng bộ lọc poe-companion.</div>
      {:else}<div class="title">Chưa có build.</div>{/if}
    {/if}
  {/if}
</div>

<style>
  .box { background: rgba(0, 0, 0, 0.8); color: #fff; font: 14px system-ui, sans-serif; padding: 8px 12px; border-radius: 6px; max-height: 556px; overflow-y: auto; box-sizing: border-box; }
  .box.interactive { outline: 1px solid #4ade80; }
  .bar { display: flex; align-items: center; gap: 4px; margin: -2px 0 6px; }
  .bar .sp { flex: 1; }
  .drag { cursor: move; color: #aaa; padding-right: 6px; user-select: none; }
  .mini { color: #ddd; font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .bar button { background: #333; color: #fff; border: 0; border-radius: 3px; padding: 2px 8px; cursor: pointer; }
  .bar button.on { background: #166534; }
  .title { font-weight: 600; margin-bottom: 4px; }
  ol { margin: 0; padding-left: 20px; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Mastery { color: #93c5fd; }
  .stat { display: block; color: #bbb; font-size: 12px; }
  .foot { margin-top: 4px; color: #c9a64a; }
  button.ok { background: #166534; color: #fff; border: 0; border-radius: 3px; margin-right: 4px; cursor: pointer; }
  button.link { background: none; border: 0; color: #93c5fd; cursor: pointer; padding: 4px 0; }
  .tree { margin-top: 6px; }
  .stage { margin: 6px 0 4px; padding: 4px 6px; background: rgba(22, 101, 52, 0.6); border-radius: 4px; }
  .gear { margin-bottom: 6px; }
  .gear .slot { display: inline-block; min-width: 64px; color: #aaa; }
  .unique { color: #d9822b; }
  .core { color: #e8c56a; font-size: 12px; padding-left: 68px; }
  .hint { color: #999; font-size: 12px; margin-top: 4px; }
  .price { margin: 0 0 8px; padding: 8px 10px; border: 1px solid #8a6d33; border-radius: 6px; background: rgba(42, 36, 24, 0.9); }
</style>
