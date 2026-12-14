<script lang="ts">
  import {
    addCharacter, clientTxtStatus, getActivePlan, getGuide, getSettings, importBuild, listCharacters, setSettings, setStepDone, treeSvg,
    type Character, type ClientTxtStatus, type Settings, type StoredPlan,
  } from "./lib/api";
  import { listen } from "@tauri-apps/api/event";
  import BuildPicker from "./BuildPicker.svelte";
  import BuildDetail from "./BuildDetail.svelte";

  let characters = $state<Character[]>([]);
  let current = $state("");
  let hasBuild = $state<boolean | null>(null);
  let picking = $state(false);

  async function loadCharacters() {
    characters = await listCharacters();
    if (!current || !characters.some((c) => c[0] === current)) current = characters[0]?.[0] ?? "";
    await checkBuild();
  }

  async function checkBuild() {
    picking = false;
    hasBuild = current ? (await getGuide(current)) !== null : null;
  }

  let status = $state<ClientTxtStatus | null>(null);
  let settings = $state<Settings | null>(null);
  let pathInput = $state("");
  let code = $state("");
  let title = $state("");
  let character = $state("");
  let plan = $state<StoredPlan | null>(null);
  let svg = $state("");
  let error = $state("");
  let busy = $state(false);

  async function refresh() {
    status = await clientTxtStatus();
    plan = await getActivePlan();
    svg = plan ? await treeSvg(plan.id) : "";
  }

  let loadError = $state("");

  async function load() {
    try {
      settings = await getSettings();
      pathInput = settings.client_txt ?? "";
      await refresh();
      await loadCharacters();
      loadError = "";
    } catch (e) {
      loadError = String(e);
    }
  }

  async function savePath() {
    // Re-read first: the account name may have been saved elsewhere since.
    settings = { ...(await getSettings()), client_txt: pathInput.trim() || null };
    await setSettings(settings);
    status = await clientTxtStatus();
  }

  async function create() {
    error = "";
    busy = true;
    try {
      await importBuild(code, title, character.trim() || null);
      code = "";
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function toggle(i: number, done: boolean) {
    if (!plan) return;
    await setStepDone(plan.id, i, done);
    await refresh();
  }

  const CLASSES = ["Marauder", "Duelist", "Ranger", "Shadow", "Witch", "Templar", "Scion"];
  let newName = $state("");
  let newClass = $state("Marauder");
  let newLevel = $state(1);
  let addError = $state("");

  async function addManual() {
    addError = "";
    try {
      await addCharacter(newName, newClass, Number(newLevel) || 1);
      current = newName.trim();
      newName = "";
      await loadCharacters();
    } catch (e) {
      addError = String(e);
    }
  }

  let showGuide = $state(localStorage.getItem("guideSeen") !== "1");
  function hideGuide() {
    localStorage.setItem("guideSeen", "1");
    showGuide = false;
  }

  let tick = $state(0);
  listen<string>("character-seen", async () => {
    const had = characters.length;
    characters = await listCharacters();
    if (!current || !had) await loadCharacters();
    tick++;
  });

  load();
</script>

<main>
  <h1>POE Companion <button class="help" onclick={() => (showGuide = true)} title="Hướng dẫn">?</button></h1>

  {#if showGuide}
    <div class="guide">
      <b>Dùng app trong 3 bước</b>
      <ol>
        <li><b>Chọn nhân vật và build</b> ở cửa sổ này (app tự nhận nhân vật từ log game; không thấy thì tự nhập).</li>
        <li><b>Xem tab "Bây giờ làm gì"</b>: passive lấy tiếp, gem cần gắn, đồ nên tìm cho đúng cấp hiện tại.</li>
        <li><b>Vào game chơi bình thường</b> (Display Mode: Windowed Fullscreen). Mỗi lần lên cấp, overlay hiện passive tiếp theo; bấm <b>Ctrl+Shift+O</b> để mở/tắt overlay và bấm ✓ khi đã lấy.</li>
      </ol>
      <button onclick={hideGuide}>Đã hiểu</button>
    </div>
  {/if}

  {#if loadError}<p class="bad">Lỗi khi tải: {loadError} <button onclick={load}>Thử lại</button></p>{/if}

  <section class="who">
    {#if characters.length}
      <label>Nhân vật
        <select bind:value={current} onchange={checkBuild}>
          {#each characters as [name, cls, lvl]}<option value={name}>{name} ({cls}, lv {lvl})</option>{/each}
        </select>
      </label>
      <button onclick={loadCharacters}>Làm mới</button>
    {:else}
      <p>Vào game và lên 1 cấp để app nhận nhân vật. <button onclick={loadCharacters}>Kiểm tra lại</button></p>
    {/if}
    <details class="manual" open={!characters.length}>
      <summary>Tự nhập nhân vật</summary>
      <div class="row">
        <label>Tên nhân vật (đúng như trong game) <input bind:value={newName} /></label>
        <label>Class
          <select bind:value={newClass}>{#each CLASSES as c}<option>{c}</option>{/each}</select>
        </label>
        <label>Cấp <input type="number" min="1" max="100" bind:value={newLevel} /></label>
      </div>
      <button onclick={addManual} disabled={!newName.trim()}>Thêm nhân vật</button>
      {#if addError}<p class="bad">{addError}</p>{/if}
    </details>
    {#if status && !status.exists}<p class="bad">Chưa thấy file log của game. Kiểm tra đường dẫn trong mục "Nâng cao".</p>{/if}
  </section>

  {#if current && hasBuild !== null}
    {#if hasBuild && !picking}
      <BuildDetail character={current} {tick} onchange={() => (picking = true)} />
    {:else}
      {#if hasBuild}<button onclick={() => (picking = false)}>← Quay lại build đang theo</button>{/if}
      <BuildPicker character={current} onchosen={checkBuild} />
    {/if}
  {/if}

  <details class="adv">
  <summary>Nâng cao</summary>
  <section>
    <h2>File log của game</h2>
    <label>Đường dẫn Client.txt (để trống = tự tìm)
      <input bind:value={pathInput} placeholder={status?.path ?? ""} />
    </label>
    <button onclick={savePath}>Lưu</button>
    {#if status}
      <p class={status.exists ? "ok" : "bad"}>
        {status.exists ? "Đã tìm thấy" : "Không thấy file"}: <code>{status.path}</code>
      </p>
    {/if}
  </section>

  <section>
    <h2>Tự dán mã Path of Building</h2>
    <label>Mã PoB (Export → Generate)
      <textarea bind:value={code} rows="4"></textarea>
    </label>
    <div class="row">
      <label>Tên kế hoạch <input bind:value={title} placeholder="vd. Trickster leveling" /></label>
      <label>Tên nhân vật (để trống = mọi nhân vật) <input bind:value={character} /></label>
    </div>
    <button onclick={create} disabled={busy || !code.trim()}>Tạo kế hoạch</button>
    {#if error}<p class="bad">{error}</p>{/if}
  </section>

  {#if plan}
    <section>
      <h2>{plan.title} <small>({plan.plan.class_name}{plan.character ? `, nhân vật ${plan.character}` : ""})</small></h2>
      {#if plan.plan.warnings.length}
        <div class="warn">
          {#each plan.plan.warnings as w}<div>{w}</div>{/each}
        </div>
      {/if}
      <div class="cols">
        <ol>
          {#each plan.plan.steps as s, i}
            <li class={s.kind} class:done={plan.done[i]}>
              <label>
                <input type="checkbox" checked={plan.done[i]} onchange={(e) => toggle(i, e.currentTarget.checked)} />
                {s.name}
              </label>
              <span class="cp">{s.checkpoint}</span>
            </li>
          {/each}
        </ol>
        <div class="tree">{@html svg}</div>
      </div>
      {#if plan.plan.ascendancy_steps.length}
        <h3>Ascendancy</h3>
        <ol>
          {#each plan.plan.ascendancy_steps as s}<li class={s.kind}>{s.name} <span class="cp">{s.checkpoint}</span></li>{/each}
        </ol>
      {/if}
    </section>
  {/if}
  </details>
</main>

<style>
  :global(body) { font-family: system-ui, sans-serif; background: #15151a; color: #e6e6e6; margin: 0; }
  main { padding: 16px 24px; max-width: 1100px; }
  section { margin-bottom: 20px; }
  label { display: block; margin: 6px 0; }
  input:not([type="checkbox"]), textarea { width: 100%; box-sizing: border-box; background: #222; color: inherit; border: 1px solid #444; padding: 6px; }
  .row { display: flex; gap: 12px; }
  .row label { flex: 1; }
  button { padding: 6px 14px; }
  .ok { color: #4ade80; }
  .bad { color: #f87171; }
  .warn { background: #3b3214; border: 1px solid #a16207; padding: 8px; margin-bottom: 8px; }
  .cols { display: flex; gap: 16px; align-items: flex-start; }
  ol { flex: 1; max-height: 420px; overflow-y: auto; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Keystone { color: #f0c36b; }
  li.Mastery { color: #93c5fd; }
  li.done { opacity: 0.45; }
  .cp { color: #888; font-size: 12px; margin-left: 6px; }
  .tree { flex: 0 0 320px; }
  .who { display: flex; gap: 12px; align-items: flex-end; flex-wrap: wrap; }
  .who select { background: #222; color: inherit; border: 1px solid #444; padding: 6px; display: block; min-width: 260px; }
  .manual { flex-basis: 100%; }
  .manual summary { cursor: pointer; color: #aaa; }
  .manual select { background: #222; color: inherit; border: 1px solid #444; padding: 6px; display: block; }
  .guide { background: #16302a; border: 1px solid #2f6b55; border-radius: 6px; padding: 10px 14px; margin-bottom: 16px; }
  .guide ol { margin: 6px 0 8px; padding-left: 20px; }
  .guide li { margin: 4px 0; }
  .help { font-size: 14px; padding: 2px 9px; border-radius: 50%; vertical-align: middle; margin-left: 6px; }
  .adv { margin-top: 24px; border-top: 1px solid #333; padding-top: 8px; }
  .adv summary { cursor: pointer; color: #aaa; }
</style>
