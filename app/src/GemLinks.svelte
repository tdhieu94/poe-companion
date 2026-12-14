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
    <div class="grp" class:main={g.gems.some((x) => x.name === main)}>
      <div class="where">
        <b>{g.slot ? (SLOT_VI[g.slot] ?? g.slot) : "Món bất kỳ có đủ lỗ"}</b>
        · {g.gems.length} lỗ nối liền{#if !compact} ({need(g.gems)}){/if}
        {#if gi === 0 && main}<span class="tag">skill chính</span>{/if}
      </div>
      <div class="row">
        {#each g.gems as gem, i}
          {#if i > 0}<span class="bar"></span>{/if}
          <span class="sock {colours[gem.name] ?? 'W'}" title={gem.name}></span>
        {/each}
      </div>
      <ol class="names">
        {#each g.gems as gem}
          <li class={colours[gem.name] ?? "W"}>{gem.name}{#if gem.name === main} ★{/if}{#if !compact} <small>lv {gem.level}{gem.quality ? `, ${gem.quality}%` : ""}</small>{/if}</li>
        {/each}
      </ol>
    </div>
  {:else}
    <p>Mốc này không có gem.</p>
  {/each}
</div>

<style>
  .grp { margin: 0 0 10px; padding: 6px 8px; border-left: 3px solid #555; background: rgba(255, 255, 255, 0.04); border-radius: 4px; }
  .grp.main { border-left-color: #f59e0b; }
  .where { margin-bottom: 4px; }
  .tag { margin-left: 6px; font-size: 0.8em; background: #92400e; color: #fff; padding: 0 5px; border-radius: 3px; }
  .row { display: flex; align-items: center; margin: 4px 0; }
  .sock { width: 16px; height: 16px; border-radius: 50%; border: 2px solid #222; box-shadow: 0 0 0 1px #888; }
  .bar { width: 12px; height: 5px; background: #c8b27a; }
  .R { --c: #e5484d; } .G { --c: #46a758; } .B { --c: #3e63dd; } .W { --c: #ddd; }
  .sock { background: var(--c); }
  .names { margin: 2px 0 0; padding-left: 20px; }
  .names li::marker { color: var(--c); }
  .names li { color: var(--c); }
  .names small { color: #aaa; }
  .compact .grp { margin-bottom: 6px; padding: 4px 6px; }
  .compact .sock { width: 12px; height: 12px; }
  .compact .bar { width: 8px; height: 4px; }
</style>
