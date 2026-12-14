<script lang="ts">
  import { ago, fmtChaos, fmtPrice, openTrade, rareSearch, type PriceResult, type RareResult, type TradeFilter } from "./lib/api";

  let { r, clickable = true, compact = false }: { r: PriceResult; clickable?: boolean; compact?: boolean } = $props();

  // A re-search with other stat lines replaces the rare's listings here.
  let redone = $state<{ id: number; rare: RareResult } | null>(null);
  let rare = $derived(redone?.id === r.id ? redone.rare : r.rare);
  let filters = $state<TradeFilter[]>([]);
  $effect(() => {
    filters = (rare?.filters ?? []).map((f) => ({ ...f }));
  });
  let searching = $state(false);
  let searchError = $state("");
  let shown = $derived(rare ? rare.listings.slice(0, compact ? 4 : 10) : []);

  async function again() {
    searching = true;
    searchError = "";
    try {
      redone = { id: r.id, rare: await rareSearch(r.text, $state.snapshot(filters)) };
    } catch (e) {
      searchError = String(e);
    }
    searching = false;
  }
  const RARITY_COLOR: Record<string, string> = { Unique: "#d9822b", Rare: "#e8e070", Magic: "#8888ff", Gem: "#1ba29b", Currency: "#c8b27a", "Divination Card": "#9fd3f5" };
  let detail = $derived(
    [
      r.item.links >= 5 ? `${r.item.links} link` : "",
      r.item.gem_level ? `lv ${r.item.gem_level}` : "",
      r.item.quality ? `q${r.item.quality}` : "",
      r.item.map_tier ? `T${r.item.map_tier}` : "",
      r.item.corrupted ? "corrupted" : "",
      r.item.stack && r.item.stack > 1 ? `x${r.item.stack}` : "",
    ].filter(Boolean).join(" · "),
  );
</script>

<div class="pc">
  <div class="top">
    <span class="nm" style="color: {RARITY_COLOR[r.item.rarity] ?? '#e8e6e1'}">{r.item.name}</span>
    {#if r.item.base && r.item.base !== r.item.name}<span class="base">{r.item.base}</span>{/if}
  </div>
  {#if detail}<div class="detail">{detail}</div>{/if}
  {#if r.price}
    <div class="val">{fmtPrice(r.price)}{#if r.price.divine >= 1}<small> ≈ {Math.round(r.price.chaos)}c</small>{/if}</div>
    {#if r.item.stack && r.item.stack > 1}<div class="detail">Cả xấp: {fmtPrice(r.price, true)}</div>{/if}
    <div class="src">poe.ninja · {r.league} · {r.price.matched}{r.price.listings != null ? ` · ${r.price.listings} tin bán` : ""}</div>
    {#if r.price.listings != null && r.price.listings < 5}<div class="warn">Ít tin bán, giá có thể không chuẩn.</div>{/if}
  {:else if r.item.rarity === "Rare"}
    {#if r.rare_pending}
      <div class="none">Đang tìm đồ tương tự trên trang trade…</div>
    {:else if rare}
      {#if rare.estimate != null}
        <div class="val">~{fmtChaos(rare.estimate)}<small> giá đồ tương tự rẻ nhất</small></div>
      {:else if rare.listings.length === 0}
        <div class="none">Không có món nào đang bán giống vậy. Thử tắt bớt dòng chỉ số rồi tìm lại.</div>
      {/if}
      {#if shown.length}
        <table class="ls">
          <tbody>
            {#each shown as l}
              <tr>
                <td class="amt">{l.amount} {l.currency}</td>
                <td class="eq">{l.chaos != null && l.currency !== "chaos" ? `≈ ${fmtChaos(l.chaos)}` : ""}</td>
                {#if !compact}<td class="who">{l.seller}</td>{/if}
                <td class="age">{ago(l.indexed)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
      <div class="src">trang trade · {r.league} · {rare.total} món khớp · {filters.filter((f) => f.enabled).length} dòng chỉ số</div>
      {#if clickable && filters.length}
        <details open={!compact}>
          <summary>Dòng chỉ số dùng để tìm</summary>
          <div class="fl">
            {#each filters as f}
              <label class:off={!f.enabled}>
                <input type="checkbox" bind:checked={f.enabled} />
                <span class="ft">{f.text}</span>
                {#if f.value != null}<input class="min" type="number" bind:value={f.min} title="Tối thiểu" />{/if}
              </label>
            {/each}
          </div>
          <button class="primary" onclick={again} disabled={searching}>{searching ? "Đang tìm…" : "Tìm lại"}</button>
          {#if searchError}<div class="warn">{searchError}</div>{/if}
        </details>
      {/if}
    {:else}
      <div class="none">{r.rare_error ?? "Đồ rare: giá tùy các dòng chỉ số, xem trên trang trade."}</div>
    {/if}
  {:else if r.item.rarity === "Magic"}
    <div class="none">Đồ magic: giá tùy các dòng chỉ số, xem trên trang trade.</div>
  {:else}
    <div class="none">poe.ninja chưa có giá cho món này.</div>
  {/if}
  {#if clickable}
    <button onclick={() => openTrade(rare?.url ?? r.trade_url)}>Xem trên trang trade ↗</button>
  {/if}
</div>

<style>
  .pc { display: grid; gap: 3px; }
  .top { display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .nm { font-weight: 700; font-size: 15px; }
  .base { color: #9a978f; font-size: 13px; }
  .detail { color: #9a978f; font-size: 12px; }
  .val { font-size: 26px; font-weight: 700; color: #c8a35a; }
  .val small { font-size: 13px; color: #9a978f; font-weight: 400; margin-left: 6px; }
  .src { color: #8a877f; font-size: 11px; }
  .warn { color: #f59e0b; font-size: 12px; }
  .none { color: #cfcac0; }
  button { justify-self: start; margin-top: 6px; }
  .ls { border-collapse: collapse; font-size: 13px; margin-top: 2px; justify-self: start; }
  .ls td { padding: 1px 10px 1px 0; }
  .amt { font-weight: 600; color: #e8e6e1; white-space: nowrap; }
  .eq, .age, .who { color: #9a978f; white-space: nowrap; }
  .who { max-width: 140px; overflow: hidden; text-overflow: ellipsis; }
  details { margin-top: 4px; }
  summary { cursor: pointer; color: #c8a35a; font-size: 12px; }
  .fl { display: grid; gap: 2px; margin: 6px 0; }
  .fl label { display: flex; gap: 6px; align-items: center; font-size: 12px; margin: 0; }
  .fl label.off .ft { color: #6f6c66; }
  .fl input[type="checkbox"] { width: auto; }
  .ft { flex: 1; }
  .min { width: 64px; padding: 1px 4px; }
</style>
