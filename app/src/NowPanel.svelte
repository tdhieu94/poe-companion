<script lang="ts">
  import { nodeStats, type GuideStage, type StoredPlan } from "./lib/api";
  import GemLinks from "./GemLinks.svelte";

  let { st, prev, next, plan, level, ontick, account, syncing, syncMsg, onsync, onsettings }: {
    st: GuideStage;
    prev: GuideStage | null;
    next: GuideStage | null;
    plan: StoredPlan | null;
    level: number;
    ontick: (i: number) => void;
    account: string;
    syncing: boolean;
    syncMsg: string;
    onsync: () => void;
    onsettings: () => void;
  } = $props();

  // Next passives not yet taken.
  let todo = $derived(
    plan ? plan.plan.steps.map((s, i) => [i, s] as const).filter(([i]) => !plan!.done[i]).slice(0, 4) : [],
  );
  // First stat line of each upcoming node, e.g. "10% increased Lightning Damage".
  let stats = $state<string[][]>([]);
  $effect(() => {
    const ids = todo.map(([, s]) => s.node_id);
    nodeStats(ids).then((x) => (stats = x));
  });

  let toNotable = $derived.by(() => {
    if (!plan) return null;
    let n = 0;
    for (let i = 0; i < plan.plan.steps.length; i++) {
      if (plan.done[i]) continue;
      n++;
      const s = plan.plan.steps[i];
      if (s.kind === "Notable" || s.kind === "Keystone") return { name: s.name, n };
    }
    return null;
  });

  const enabledGems = (g: GuideStage["gems"][number]) => g.gems.filter((x) => x.enabled).map((x) => x.name);
  let prevNames = $derived(new Set(prev ? prev.gems.flatMap(enabledGems) : []));
  let newGems = $derived(prev ? [...new Set(st.gems.filter((g) => g.enabled).flatMap(enabledGems))].filter((n) => !prevNames.has(n)) : []);

  const SLOT_VI: Record<string, string> = {
    "Body Armour": "Áo giáp", Helmet: "Mũ", Gloves: "Găng tay", Boots: "Giày", "Weapon 1": "Vũ khí",
    "Weapon 2": "Tay trái", Amulet: "Dây chuyền", "Ring 1": "Nhẫn 1", "Ring 2": "Nhẫn 2", Belt: "Thắt lưng",
  };
</script>

{#if st.notes?.length}
  <div class="card tips">
    {#each st.notes as n}<div>• {n}</div>{/each}
  </div>
{/if}
<div class="grid">
  <div class="card">
    <h2>Passive lấy tiếp <em>{account ? "tự đánh dấu khi bạn lấy trong game" : "bấm vòng tròn khi đã lấy"}</em></h2>
    {#each todo as [i, s], k}
      <div class="pas">
        <button class="dot" class:n={s.kind === "Notable" || s.kind === "Keystone"} onclick={() => ontick(i)} title="Đánh dấu đã lấy"></button>
        <div><b>{s.name}</b><small>{[s.kind === "Notable" || s.kind === "Keystone" ? s.kind : "", stats[k]?.[0] ?? ""].filter(Boolean).join(" · ")}</small></div>
      </div>
    {:else}
      <p>Đã lấy hết passive của build.</p>
    {/each}
    {#if toNotable}<div class="note">Còn {toNotable.n} điểm tới <b>{toNotable.name}</b></div>{/if}
    <div class="sync">
      {#if account}
        <button onclick={onsync} disabled={syncing}>{syncing ? "Đang đồng bộ…" : "Đồng bộ với game"}</button>
      {:else}
        <span class="hint">Muốn app tự đánh dấu? Nhập tên tài khoản PoE trong </span><button class="linkbtn" onclick={onsettings}>Cài đặt</button>
      {/if}
      {#if syncMsg}<span class="hint">{syncMsg}</span>{/if}
    </div>
  </div>

  <div class="card">
    <h2>Gem cần gắn {#if newGems.length}<em>mới ở mốc này: {newGems.join(", ")}</em>{/if}</h2>
    <GemLinks groups={st.gems} main={st.main_skill} />
  </div>

  <div class="card span2">
    <h2>Đồ nên tìm <em>đồ đúng gợi ý sẽ nổi bật khi rơi nếu bật bộ lọc poe-companion</em></h2>
    {#if st.gear.length}
      <div class="gear">
        {#each st.gear as g}
          <div class="g">
            <div class="k">{SLOT_VI[g.slot] ?? g.slot}</div>
            {#if g.item.rarity === "Unique"}
              <div class="n u">{g.item.name}</div>
              <div class="m2">Unique · {g.item.base}</div>
            {:else}
              <div class="n">{g.item.base || g.item.name}</div>
              {#each g.item.core.slice(0, 3) as m}<div class="m">{m}</div>{/each}
            {/if}
          </div>
        {/each}
      </div>
    {:else}
      <p>Guide không ghi đồ cho mốc này. Cứ dùng đồ có life + kháng.</p>
    {/if}
  </div>
</div>

{#if next}
  <p class="next">Mốc tiếp theo: <b>{next.stage.title}</b> từ lv {next.stage.from_level} (còn {Math.max(0, next.stage.from_level - level)} cấp).</p>
{/if}

<style>
  .tips { margin-bottom: 12px; border-color: var(--gold-dim); color: #e8dcc0; font-size: 13px; display: grid; gap: 4px; }
  .grid { display: grid; grid-template-columns: 1fr 1.25fr; gap: 14px; }
  .span2 { grid-column: 1 / -1; }
  .pas { display: flex; gap: 10px; align-items: flex-start; padding: 8px 0; border-bottom: 1px solid var(--line); }
  .pas:last-of-type { border: 0; }
  .pas b { display: block; }
  .pas small { color: var(--dim); }
  .dot { width: 22px; height: 22px; padding: 0; border-radius: 50%; border: 2px solid #666; background: none; flex: none; margin-top: 1px; }
  .dot:hover { background: #2a3a2a; border-color: var(--green); }
  .dot.n { border-color: var(--gold); background: #3a2f17; }
  .note { margin-top: 8px; font-size: 13px; color: var(--gold); }
  .sync { margin-top: 12px; display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  .linkbtn { background: none; border: 0; color: #93c5fd; padding: 0; text-decoration: underline; font-size: 12px; }
  .gear { display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 10px; }
  .g { background: var(--panel2); border: 1px solid var(--line); border-radius: 10px; padding: 10px; }
  .k { font-size: 11px; color: var(--dim); text-transform: uppercase; }
  .n { font-weight: 600; margin: 3px 0; }
  .n.u { color: #d9822b; }
  .m { font-size: 12px; color: #e8c56a; }
  .m2 { font-size: 12px; color: var(--dim); }
  .next { color: var(--dim); margin: 14px 0 0; }
</style>
