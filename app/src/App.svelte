<script lang="ts">
  import {
    clientTxtStatus, getActivePlan, getSettings, importBuild, setSettings, setStepDone, treeSvg,
    type ClientTxtStatus, type Settings, type StoredPlan,
  } from "./lib/api";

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

  async function load() {
    settings = await getSettings();
    pathInput = settings.client_txt ?? "";
    await refresh();
  }

  async function savePath() {
    if (!settings) return;
    settings = { ...settings, client_txt: pathInput.trim() || null };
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

  load();
</script>

<main>
  <h1>POE Companion</h1>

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
    <h2>Tạo kế hoạch từ Path of Building</h2>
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
</style>
