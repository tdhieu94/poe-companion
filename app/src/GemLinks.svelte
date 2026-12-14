<script lang="ts">
  import { gemColours, type SkillGroup } from "./lib/api";

  let { groups, main = null, compact = false }: { groups: SkillGroup[]; main?: string | null; compact?: boolean } = $props();

  const SLOT_VI: Record<string, string> = {
    "Body Armour": "Áo giáp",
    Helmet: "Mũ",
    Gloves: "Găng tay",
    Boots: "Giày",
    "Weapon 1": "Vũ khí (tay phải)",
    "Weapon 2": "Tay trái (khiên / vũ khí 2)",
    "Weapon 1 Swap": "Vũ khí phụ (tay phải)",
    "Weapon 2 Swap": "Vũ khí phụ (tay trái)",
    Amulet: "Dây chuyền",
    "Ring 1": "Nhẫn 1",
    "Ring 2": "Nhẫn 2",
  };
  const COLOUR_VI: Record<string, string> = { R: "đỏ", G: "xanh lá", B: "xanh dương", W: "màu bất kỳ" };

  // Enabled groups with their enabled gems; the main skill's group first.
  let shown = $derived(
    groups
      .filter((g) => g.enabled)
      .map((g) => ({ ...g, gems: g.gems.filter((x) => x.enabled) }))
      .filter((g) => g.gems.length)
      .sort((a, b) => Number(b.gems.some((x) => x.name === main)) - Number(a.gems.some((x) => x.name === main))),
  );

  let colours = $state<Record<string, string>>({});
  $effect(() => {
    const names = [...new Set(shown.flatMap((g) => g.gems.map((x) => x.name)))].filter((n) => !(n in colours));
    if (names.length) gemColours(names).then((cs) => (colours = { ...colours, ...Object.fromEntries(names.map((n, i) => [n, cs[i]])) }));
  });

  function need(gems: { name: string }[]) {
    const n: Record<string, number> = {};
    for (const g of gems) {
      const c = colours[g.name] ?? "W";
      n[c] = (n[c] ?? 0) + 1;
    }
    return Object.entries(n).map(([c, k]) => `${k} ${COLOUR_VI[c]}`).join(", ");
  }
</script>

<div class="links" class:compact>
  {#each shown as g, gi}
    {@const isMain = g.gems.some((x) => x.name === main)}
    {#if compact}
      <div class="grp" class:main={isMain}>
        <div class="where"><b>{g.slot ? (SLOT_VI[g.slot] ?? g.slot) : "Món bất kỳ"}</b> · {g.gems.length} lỗ nối</div>
        <div class="row">
          {#each g.gems as gem, i}
            {#if i > 0}<span class="bar"></span>{/if}
            <span class="sock {colours[gem.name] ?? 'W'}" title={gem.name}></span>
          {/each}
        </div>
        <ol class="names">
          {#each g.gems as gem}<li class={colours[gem.name] ?? "W"}>{gem.name}{#if gem.name === main} ★{/if}</li>{/each}
        </ol>
      </div>
    {:else}
      <div class="item" class:main={isMain}>
        <div class="slotbox">
          <div class="socks" class:one={g.gems.length === 1}>
            {#each g.gems as gem}<span class="sock {colours[gem.name] ?? 'W'}" title={gem.name}></span>{/each}
          </div>
          <div class="slotname">{g.slot ? (SLOT_VI[g.slot] ?? g.slot) : "Món bất kỳ"}</div>
          <div class="slotname">{g.gems.length} lỗ nối</div>
        </div>
        <div>
          {#each g.gems as gem}
            <div class="gm {colours[gem.name] ?? 'W'}" class:mainGem={gem.name === main}>
              <i></i><span>{gem.name}</span>
              {#if gem.name === main}<span class="tag">skill chính</span>{/if}
              <small>lv {gem.level}{gem.quality ? ` · ${gem.quality}%` : ""}</small>
            </div>
          {/each}
          <div class="need">Cần: {need(g.gems)}</div>
        </div>
      </div>
    {/if}
  {:else}
    <p>Mốc này không có gem.</p>
  {/each}
</div>

<style>
  .R { --c: #e5484d; } .G { --c: #46a758; } .B { --c: #3e63dd; } .W { --c: #dddddd; }
  .sock { display: inline-block; width: 18px; height: 18px; border-radius: 50%; border: 2px solid #111; box-shadow: 0 0 0 1px #777; background: var(--c); box-sizing: border-box; }

  /* Full view: one box per item */
  .item { display: grid; grid-template-columns: 84px 1fr; gap: 12px; padding: 10px; background: #1e1e26; border: 1px solid #2b2b35; border-radius: 10px; margin-bottom: 10px; }
  .item.main { border-color: #8a6d33; }
  .slotbox { display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 4px; background: #111; border-radius: 8px; padding: 8px 4px; }
  .socks { display: grid; grid-template-columns: repeat(2, 18px); gap: 6px; margin-bottom: 4px; }
  .socks.one { grid-template-columns: 18px; }
  .slotname { color: #9a978f; font-size: 11px; text-align: center; }
  .gm { display: flex; align-items: center; gap: 8px; padding: 2px 0; }
  .gm i { width: 10px; height: 10px; border-radius: 50%; background: var(--c); flex: none; }
  .gm small { color: #8a877f; margin-left: auto; }
  .gm.mainGem span:first-of-type { color: #c8a35a; font-weight: 600; }
  .tag { font-size: 11px; background: #3a2f17; color: #c8a35a; border-radius: 4px; padding: 1px 6px; }
  .need { color: #8a877f; font-size: 12px; margin-top: 4px; }

  /* Compact (overlay) */
  .grp { margin: 0 0 6px; padding: 4px 6px; border-left: 3px solid #555; background: rgba(255, 255, 255, 0.04); border-radius: 4px; }
  .grp.main { border-left-color: #f59e0b; }
  .row { display: flex; align-items: center; margin: 4px 0; }
  .compact .sock { width: 12px; height: 12px; }
  .bar { width: 8px; height: 4px; background: #c8b27a; }
  .names { margin: 2px 0 0; padding-left: 20px; }
  .names li { color: var(--c); }
</style>
