<script lang="ts">
  import { fmtPrice, openTrade, type PriceResult } from "./lib/api";

  let { r, clickable = true }: { r: PriceResult; clickable?: boolean } = $props();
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
  {:else if r.item.rarity === "Rare" || r.item.rarity === "Magic"}
    <div class="none">Đồ {r.item.rarity.toLowerCase()}: giá tùy các dòng chỉ số, xem trên trang trade.</div>
  {:else}
    <div class="none">poe.ninja chưa có giá cho món này.</div>
  {/if}
  {#if clickable}
    <button onclick={() => openTrade(r.trade_url)}>Xem trên trang trade ↗</button>
  {/if}
</div>

<style>
  .pc { display: grid; gap: 3px; }
  .top { display: flex; gap: 8px; align-items: baseline; flex-wrap: wrap; }
  .nm { font-weight: 700; font-size: 15px; }
  .base { color: #9a978f; font-size: 13px; }
  .detail { color: #9a978f; font-size: 12px; }
  .val { font-size: 26px; font-weight: 700; color: #c8a35a; }
  .val small { font-size: 13px; color: #9a978f; font-weight: 400; }
  .src { color: #8a877f; font-size: 11px; }
  .warn { color: #f59e0b; font-size: 12px; }
  .none { color: #cfcac0; }
  button { justify-self: start; margin-top: 6px; }
</style>
