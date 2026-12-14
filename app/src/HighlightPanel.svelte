<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { makeFilter, type FilterStatus } from "./lib/api";

  let { character }: { character: string } = $props();

  let status = $state<FilterStatus | null>(null);
  let error = $state("");
  let copied = $state("");

  async function make() {
    error = "";
    try {
      status = await makeFilter(character);
    } catch (e) {
      error = String(e);
    }
  }

  async function copy(s: string) {
    await navigator.clipboard.writeText(s);
    copied = s;
    setTimeout(() => (copied = ""), 1500);
  }

  // The app rewrites the filter by itself when you reach a new stage.
  listen<FilterStatus>("filter-updated", (e) => (status = e.payload));
</script>

<div class="card">
  <h3>Làm nổi bật đồ gợi ý trong game</h3>
  <p class="hint">
    App tạo bộ lọc đồ <code>poe-companion</code>: đồ, unique và gem đúng gợi ý của mốc hiện tại sẽ có chữ to, viền màu,
    cột sáng và tiếng báo khi rơi ra. Bộ lọc bạn đang dùng vẫn giữ nguyên, app chỉ thêm phần nổi bật lên trên.
  </p>
  <button onclick={make}>{status ? "Cập nhật bộ lọc" : "Tạo bộ lọc"}</button>
  {#if error}<p class="bad">{error}</p>{/if}
  {#if status}
    <p class="ok">Đã ghi cho mốc <b>{status.stage}</b>{status.base ? `, dựa trên bộ lọc "${status.base}"` : ""}.</p>
    {#if !status.base}
      <p class="hint">Không thấy file bộ lọc riêng của bạn (bộ lọc tải từ trang web không có file), nên chỉ có phần nổi bật, đồ khác hiện như mặc định.</p>
    {/if}
    <p class="hint">
      Lần đầu: trong game vào Options → Game → Item Filter, chọn <b>poe-companion</b>. Khi qua mốc mới app tự cập nhật file;
      chọn lại bộ lọc trong Options để game nạp bản mới.
    </p>
    {#if status.search.length}
      <p>Dán vào ô tìm kiếm của rương đồ hoặc cửa hàng NPC để tô sáng đồ gợi ý:</p>
      {#each status.search as s}
        <p class="row"><code>{s}</code> <button onclick={() => copy(s)}>{copied === s ? "Đã chép" : "Chép"}</button></p>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .card { background: #1e1e26; border: 1px solid #333; border-radius: 6px; padding: 10px 12px; margin-top: 10px; }
  .hint { color: #999; font-size: 0.9em; }
  .ok { color: #7c7; }
  .bad { color: #e77; }
  .row { display: flex; gap: 8px; align-items: center; }
  code { background: #111; padding: 2px 5px; border-radius: 3px; }
</style>
