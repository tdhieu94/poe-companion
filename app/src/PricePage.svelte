<script lang="ts">
  import { addPrice, prices } from "./lib/priceHistory.svelte";
  import { getSettings, priceCheck, setSettings } from "./lib/api";
  import PriceCard from "./PriceCard.svelte";

  let text = $state("");
  let onCopy = $state(true);
  let league = $state("");

  async function check() {
    prices.pending = true;
    try {
      addPrice(await priceCheck(text));
      text = "";
    } catch (e) {
      prices.error = String(e);
      prices.pending = false;
    }
  }

  async function saveSettings() {
    await setSettings({ ...(await getSettings()), price_on_copy: onCopy, league: league.trim() || null });
  }

  getSettings().then((s) => {
    onCopy = s.price_on_copy ?? true;
    league = s.league ?? "";
  });
</script>

<h1>Tra giá</h1>
<div class="stack">
  <div class="card how">
    <h2>Cách dùng</h2>
    <ol>
      <li>Trong game, di chuột lên món đồ và bấm <kbd>Ctrl+C</kbd> (game tự chép nội dung món đồ).</li>
      <li>Giá hiện ngay trên overlay và ở trang này. Unique, gem, currency, thẻ bài, map… lấy giá từ poe.ninja.</li>
      <li>Đồ rare: app chọn sẵn các dòng chỉ số chính (life, kháng, tốc chạy…), tìm trên trang trade chính thức và hiện các món tương tự rẻ nhất. Bật/tắt dòng hoặc sửa mức tối thiểu rồi bấm <b>Tìm lại</b>.</li>
    </ol>
    <label class="inline"><input type="checkbox" bind:checked={onCopy} onchange={saveSettings} /> Tự tra giá khi bấm Ctrl+C trong game</label>
  </div>

  {#if prices.pending}<div class="card">Đang tra giá… (lần đầu mất vài giây để tải bảng giá)</div>{/if}
  {#if prices.error}<div class="card bad">{prices.error}</div>{/if}

  {#each prices.history as r, i}
    <div class="card" class:latest={i === 0}><PriceCard {r} /></div>
  {:else}
    <div class="card hint">Chưa tra món nào. Vào game bấm Ctrl+C lên một món đồ, hoặc dán nội dung món đồ vào ô bên dưới.</div>
  {/each}

  <div class="card">
    <h2>Dán nội dung món đồ <em>khi không dùng được Ctrl+C trong game</em></h2>
    <textarea bind:value={text} rows="4" placeholder="Item Class: ...&#10;Rarity: ..."></textarea>
    <div class="row" style="margin-top: 8px">
      <button class="primary" onclick={check} disabled={!text.trim() || prices.pending}>Tra giá</button>
      <label class="inline">League (trống = league hiện tại) <input bind:value={league} onchange={saveSettings} placeholder="vd. Covens" /></label>
    </div>
  </div>
</div>

<style>
  h1 { margin: 0 0 14px; font-size: 20px; }
  textarea { width: 100%; }
  .how ol { margin: 0 0 8px; padding-left: 20px; }
  .how li { margin: 4px 0; }
  .inline { display: flex; gap: 8px; align-items: center; margin: 0; }
  .inline input[type="checkbox"] { width: auto; }
  .latest { border-color: var(--gold-dim); }
</style>
