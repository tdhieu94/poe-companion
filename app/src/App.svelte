<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import {
    addBuildLink, clientTxtStatus, getGuide, getSettings, listCharacters,
    type BuildPage, type Character, type ClientTxtStatus, type FilterStatus, type Settings,
  } from "./lib/api";
  import BuildPicker from "./BuildPicker.svelte";
  import BuildView from "./BuildView.svelte";
  import SettingsPage from "./Settings.svelte";
  import PricePage from "./PricePage.svelte";
  import { watchPrices } from "./lib/priceHistory.svelte";

  type Page = BuildPage | "build" | "settings" | "price";

  let characters = $state<Character[]>([]);
  let current = $state("");
  let hasBuild = $state<boolean | null>(null);
  let page = $state<Page>("now");
  let status = $state<ClientTxtStatus | null>(null);
  let settings = $state<Settings | null>(null);
  let filterNote = $state("");
  let loadError = $state("");
  let tick = $state(0);

  let me = $derived(characters.find((c) => c[0] === current) ?? null);

  async function loadCharacters(prefer?: string) {
    characters = await listCharacters();
    if (prefer) current = prefer;
    if (!current || !characters.some((c) => c[0] === current)) current = characters[0]?.[0] ?? "";
    await checkBuild();
  }

  async function checkBuild() {
    hasBuild = current ? (await getGuide(current)) !== null : null;
    if (hasBuild === false && page !== "settings") page = "build";
    if (hasBuild && page === "build") page = "now";
  }

  async function refreshStatus() {
    status = await clientTxtStatus();
    settings = await getSettings();
  }

  async function load() {
    try {
      await refreshStatus();
      await loadCharacters();
      loadError = "";
    } catch (e) {
      loadError = String(e);
    }
  }

  function go(p: Page) {
    page = p;
    if (p === "settings") refreshStatus();
  }

  let showGuide = $state(localStorage.getItem("guideSeen") !== "1");
  function hideGuide() {
    localStorage.setItem("guideSeen", "1");
    showGuide = false;
  }

  listen<string>("character-seen", async () => {
    const had = characters.length;
    characters = await listCharacters();
    if (!current || !had) await loadCharacters();
    tick++;
  });
  watchPrices();

  // A build picked with the gold button in the poe.ninja window.
  listen<string>("build-chosen", async (e) => {
    await loadCharacters(e.payload);
    await checkBuild();
    page = "now";
    tick++;
  });
  // A PoB code copied anywhere else (a guide, pobb.in…): offer to use it.
  let copiedBuild = $state("");
  let copiedBusy = $state(false);
  let copiedError = $state("");
  listen<{ code: string }>("pob-copied", (e) => {
    copiedBuild = e.payload.code;
    copiedError = "";
  });
  async function useCopied() {
    copiedBusy = true;
    copiedError = "";
    try {
      await addBuildLink(copiedBuild, current);
      copiedBuild = "";
      await checkBuild();
      page = "now";
      tick++;
    } catch (x) {
      copiedError = String(x);
    }
    copiedBusy = false;
  }
  listen<FilterStatus>("filter-updated", (e) => (filterNote = `cập nhật mốc ${e.payload.stage}`));

  const NAV: [Page, string, string][] = [
    ["now", "★", "Bây giờ làm gì"],
    ["passive", "◈", "Cây passive"],
    ["gem", "●", "Gem & link"],
    ["gear", "⛨", "Trang bị & jewel"],
    ["filter", "✦", "Bộ lọc đồ"],
    ["price", "¤", "Tra giá"],
    ["build", "⇄", "Đổi build"],
    ["settings", "⚙", "Cài đặt"],
  ];

  load();
</script>

<div class="app">
  <aside>
    <div class="logo">⚔ POE COMPANION</div>

    <div class="char">
      {#if me}
        <div class="name">{me[0]}</div>
        <div class="cls">{me[1]}</div>
        <div class="lv">{me[2]} <small>cấp</small></div>
      {:else}
        <div class="cls">Chưa thấy nhân vật. Vào game và lên 1 cấp, hoặc thêm tay trong Cài đặt.</div>
      {/if}
      {#if characters.length > 1}
        <select bind:value={current} onchange={() => checkBuild()}>
          {#each characters as [name, cls, lvl]}<option value={name}>{name} ({cls}, {lvl})</option>{/each}
        </select>
      {/if}
    </div>

    <nav>
      {#each NAV as [k, icon, label]}
        <button
          class:on={page === k}
          disabled={!current && k !== "settings" && k !== "price"}
          onclick={() => go(k)}
          title={!hasBuild && k !== "build" && k !== "settings" ? "Chọn build trước" : ""}
        ><span>{icon}</span>{label}</button>
      {/each}
    </nav>

    <div class="status">
      {#if status}
        <div class={status.exists ? "ok" : "bad"}>● {status.exists ? "Đang đọc log game" : "Chưa thấy log game"}</div>
      {/if}
      {#if settings}
        <div class={settings.account_name ? "ok" : "off"}>● {settings.account_name ? `Tự đánh dấu passive (${settings.account_name})` : "Chưa bật tự đánh dấu passive"}</div>
        <div class={settings.filter_on ? "ok" : "off"}>● Bộ lọc đồ: {settings.filter_on ? filterNote || "đang bật" : "chưa bật"}</div>
      {/if}
      <div>Overlay trong game: <kbd>Ctrl+Shift+O</kbd></div>
      <button class="help" onclick={() => (showGuide = true)}>? Hướng dẫn</button>
    </div>
  </aside>

  <main>
    {#if copiedBuild && current}
      <div class="card copied">
        <span>Bạn vừa chép một build Path of Building. Dùng build này cho <b>{current}</b>?</span>
        <button class="primary" onclick={useCopied} disabled={copiedBusy}>{copiedBusy ? "Đang tạo hướng dẫn…" : "Dùng build này"}</button>
        <button onclick={() => (copiedBuild = "")}>Bỏ qua</button>
        {#if copiedError}<div class="bad">{copiedError}</div>{/if}
      </div>
    {/if}
    {#if loadError}<p class="bad">Lỗi khi tải: {loadError} <button onclick={load}>Thử lại</button></p>{/if}

    {#if showGuide}
      <div class="card welcome">
        <h2>Dùng app trong 3 bước</h2>
        <ol>
          <li><b>Chọn build</b> cho nhân vật (app tự nhận nhân vật từ log game).</li>
          <li>Xem <b>Bây giờ làm gì</b>: passive lấy tiếp, gem gắn vào món nào, đồ nên tìm.</li>
          <li><b>Vào game</b> (Display Mode: Windowed Fullscreen). Bấm <kbd>Ctrl+Shift+O</kbd> để mở bảng hướng dẫn ngay trên màn hình; bật <b>Bộ lọc đồ</b> để đồ gợi ý nổi bật khi rơi.</li>
        </ol>
        <button class="primary" onclick={hideGuide}>Đã hiểu</button>
      </div>
    {/if}

    {#if page === "price"}
      <PricePage />
    {:else if page === "settings"}
      <SettingsPage {current} onchanged={(n) => { loadCharacters(n); refreshStatus(); tick++; }} onguide={() => (showGuide = true)} />
    {:else if !current}
      <div class="card">
        <h2>Chưa có nhân vật</h2>
        <p>Vào game và lên 1 cấp để app tự nhận nhân vật, hoặc thêm tay trong <button class="linkbtn" onclick={() => go("settings")}>Cài đặt</button>.</p>
        {#if status && !status.exists}<p class="bad">App chưa thấy file log của game. Kiểm tra đường dẫn trong Cài đặt.</p>{/if}
      </div>
    {:else if page === "build" || !hasBuild}
      <BuildPicker character={current} onchosen={async () => { await checkBuild(); page = "now"; }} />
    {:else}
      <BuildView character={current} page={page as BuildPage} {tick} onpick={() => go("build")} onsettings={() => go("settings")} />
    {/if}
  </main>
</div>

<style>
  .copied { display: flex; gap: 10px; align-items: center; flex-wrap: wrap; border-color: var(--gold-dim); margin-bottom: 14px; }
  .copied span { flex: 1; }
  .app { display: grid; grid-template-columns: 240px 1fr; min-height: 100vh; background: linear-gradient(to right, var(--panel) 239px, var(--line) 239px, var(--line) 240px, transparent 240px); }
  aside {
    background: var(--panel); border-right: 1px solid var(--line); padding: 16px 12px;
    display: flex; flex-direction: column; gap: 14px; position: sticky; top: 0; height: 100vh; box-sizing: border-box;
  }
  .logo { font-weight: 700; color: var(--gold); letter-spacing: 0.5px; font-size: 15px; }
  .char { background: var(--panel2); border: 1px solid var(--line); border-radius: 10px; padding: 12px; }
  .name { font-size: 16px; font-weight: 600; word-break: break-all; }
  .cls { color: var(--dim); font-size: 12px; }
  .lv { font-size: 30px; font-weight: 700; color: var(--gold); line-height: 1.1; margin-top: 6px; }
  .lv small { font-size: 13px; color: var(--dim); font-weight: 400; }
  .char select { margin-top: 8px; width: 100%; }
  nav { display: grid; gap: 2px; }
  nav button { display: flex; gap: 10px; align-items: center; padding: 9px 10px; border-radius: 8px; background: none; border: 0; text-align: left; }
  nav button:hover:not(:disabled) { background: var(--panel2); }
  nav button.on { background: var(--gold-bg); color: var(--gold); box-shadow: inset 3px 0 0 var(--gold); }
  nav span { width: 18px; text-align: center; }
  .status { margin-top: auto; font-size: 12px; color: var(--dim); display: grid; gap: 5px; }
  .status .off { color: #6b6962; }
  .help { margin-top: 6px; font-size: 12px; padding: 5px 8px; }
  main { padding: 18px 24px; min-width: 0; }
  .welcome { margin-bottom: 14px; border-color: #2f6b55; background: #14241f; }
  .welcome ol { margin: 0 0 10px; padding-left: 20px; }
  .welcome li { margin: 4px 0; }
  .linkbtn { background: none; border: 0; color: #93c5fd; padding: 0; text-decoration: underline; }
</style>
