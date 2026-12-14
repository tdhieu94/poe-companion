<script lang="ts">
  import {
    addCharacter, clientTxtStatus, getSettings, importBuild, setSettings, syncPassives,
    type ClientTxtStatus,
  } from "./lib/api";

  let { current, onchanged, onguide }: { current: string; onchanged: (name?: string) => void; onguide: () => void } = $props();

  let status = $state<ClientTxtStatus | null>(null);
  let pathInput = $state("");
  let account = $state("");
  let msg = $state<Record<string, string>>({});

  async function load() {
    const s = await getSettings();
    pathInput = s.client_txt ?? "";
    account = s.account_name ?? "";
    status = await clientTxtStatus();
  }

  async function save(patch: Record<string, unknown>, key: string, text: string) {
    // Re-read first so one form never overwrites what another saved.
    await setSettings({ ...(await getSettings()), ...patch });
    msg = { ...msg, [key]: text };
    status = await clientTxtStatus();
  }

  async function saveAccount() {
    await save({ account_name: account.trim() }, "acc", "Đã lưu.");
    if (account.trim() && current) {
      try {
        const r = await syncPassives(current);
        msg = { ...msg, acc: `Đã lưu và đồng bộ: +${r.ticked} điểm đã lấy.` };
      } catch (e) {
        msg = { ...msg, acc: String(e) };
      }
    }
  }

  const CLASSES = ["Marauder", "Duelist", "Ranger", "Shadow", "Witch", "Templar", "Scion"];
  let newName = $state("");
  let newClass = $state("Marauder");
  let newLevel = $state(1);

  async function addManual() {
    try {
      await addCharacter(newName, newClass, Number(newLevel) || 1);
      const name = newName.trim();
      newName = "";
      msg = { ...msg, char: `Đã thêm ${name}.` };
      onchanged(name);
    } catch (e) {
      msg = { ...msg, char: String(e) };
    }
  }

  let code = $state("");
  let title = $state("");
  let forChar = $state("");
  async function importCode() {
    try {
      await importBuild(code, title, forChar.trim() || null);
      code = "";
      msg = { ...msg, pob: "Đã tạo thứ tự passive từ mã PoB." };
      onchanged();
    } catch (e) {
      msg = { ...msg, pob: String(e) };
    }
  }

  load();
</script>

<h1>Cài đặt</h1>
<div class="stack">
  <div class="card">
    <h2>Tài khoản Path of Exile <em>để app tự đánh dấu passive bạn đã lấy</em></h2>
    <div class="row">
      <input bind:value={account} placeholder="Ten#1234" />
      <button class="primary" onclick={saveAccount}>Lưu</button>
    </div>
    <p class="hint">Trên pathofexile.com → Privacy Settings, bỏ chọn "Hide Characters". App chỉ đọc cây passive công khai, khoảng 90 giây một lần.</p>
    {#if msg.acc}<p class="hint">{msg.acc}</p>{/if}
  </div>

  <div class="card">
    <h2>File log của game <em>app đọc file này để biết bạn lên cấp</em></h2>
    {#if status}
      <p class={status.exists ? "ok" : "bad"}>{status.exists ? "● Đã tìm thấy" : "● Không thấy file"}: <code>{status.path}</code></p>
    {/if}
    <div class="row">
      <input bind:value={pathInput} placeholder="Để trống = tự tìm. Ví dụ F:\Program Files (x86)\Grinding Gear Games\Path of Exile\logs\Client.txt" />
      <button onclick={() => save({ client_txt: pathInput.trim() || null }, "log", "Đã lưu.")}>Lưu</button>
    </div>
    {#if msg.log}<p class="hint">{msg.log}</p>{/if}
  </div>

  <div class="card">
    <h2>Tự thêm nhân vật <em>khi app chưa thấy nhân vật trong log</em></h2>
    <div class="three">
      <label>Tên nhân vật (đúng như trong game)<input bind:value={newName} /></label>
      <label>Class<select bind:value={newClass}>{#each CLASSES as c}<option>{c}</option>{/each}</select></label>
      <label>Cấp<input type="number" min="1" max="100" bind:value={newLevel} /></label>
    </div>
    <button onclick={addManual} disabled={!newName.trim()}>Thêm nhân vật</button>
    {#if msg.char}<p class="hint">{msg.char}</p>{/if}
  </div>

  <div class="card">
    <h2>Dán mã Path of Building <em>chỉ khi bạn tự có mã PoB riêng</em></h2>
    <label>Mã PoB (Export → Generate)<textarea bind:value={code} rows="3"></textarea></label>
    <div class="three">
      <label>Tên kế hoạch<input bind:value={title} placeholder="vd. Trickster leveling" /></label>
      <label>Cho nhân vật (trống = mọi nhân vật)<input bind:value={forChar} /></label>
    </div>
    <button onclick={importCode} disabled={!code.trim()}>Tạo thứ tự passive</button>
    {#if msg.pob}<p class="hint">{msg.pob}</p>{/if}
  </div>

  <div class="card">
    <h2>Hướng dẫn</h2>
    <button onclick={onguide}>Xem lại hướng dẫn 3 bước</button>
  </div>
</div>

<style>
  h1 { margin: 0 0 14px; font-size: 20px; }
  .three { display: grid; grid-template-columns: 2fr 1fr 1fr; gap: 10px; }
  p { margin: 8px 0 0; }
</style>
