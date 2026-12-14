<script lang="ts">
  import { addBuildLink, chooseBuild, openNinjaBuilds, listCatalog, STYLE_LABEL, type CatalogEntry, type Style } from "./lib/api";

  let { character, onchosen }: { character: string; onchosen: () => void } = $props();

  let entries = $state<CatalogEntry[]>([]);
  let cls = $state("");
  let asc = $state("");
  let skill = $state("");
  let style = $state<"" | Style>("");
  let link = $state("");
  let error = $state("");
  let busy = $state("");

  const uniq = (xs: string[]) => [...new Set(xs.filter(Boolean))].sort();
  let classes = $derived(uniq(entries.map((e) => e.class)));
  let ascs = $derived(uniq(entries.filter((e) => !cls || e.class === cls).map((e) => e.ascendancy)));
  let skills = $derived(uniq(entries.filter((e) => (!cls || e.class === cls) && (!asc || e.ascendancy === asc)).map((e) => e.main_skill)));
  let shown = $derived(
    entries.filter(
      (e) => (!cls || e.class === cls) && (!asc || e.ascendancy === asc) && (!skill || e.main_skill === skill) && (!style || e.style === style),
    ),
  );

  async function load() {
    entries = await listCatalog();
  }

  async function choose(e: CatalogEntry) {
    error = "";
    busy = e.id;
    try {
      await chooseBuild(character, e.id);
      onchosen();
    } catch (x) {
      error = String(x);
    } finally {
      busy = "";
    }
  }

  async function add() {
    error = "";
    busy = "link";
    try {
      await addBuildLink(link, character);
      link = "";
      onchosen();
    } catch (x) {
      error = String(x);
    } finally {
      busy = "";
    }
  }

  load();
</script>

<section>
  <h1>Chọn hướng build cho {character}</h1>
  <p class="hint">Chọn một build, app sẽ hướng dẫn passive, gem, đồ theo từng cấp.</p>
  <div class="ninja">
    <h3>Chọn bất kỳ build nào trên poe.ninja</h3>
    <ol>
      <li>
        <button class="primary" onclick={() => openNinjaBuilds(asc || cls || null, character)}>Mở poe.ninja Builds{asc || cls ? ` (${asc || cls})` : ""}</button>
        (lọc theo Class/Ascendancy nếu bạn chọn ở phần thư viện bên dưới).
      </li>
      <li>Bấm vào một nhân vật bạn thích.</li>
      <li>Bấm nút vàng <b>⚔ Dùng build này cho tool</b> ở góc dưới bên phải. Xong: tool tự tạo hướng dẫn theo cấp cho {character}.</li>
    </ol>
    <details>
      <summary>Có link hoặc mã PoB từ chỗ khác (pobb.in, guide…)?</summary>
      <div class="row">
        <input bind:value={link} placeholder="https://pobb.in/...  hoặc mã PoB" />
        <button onclick={add} disabled={!!busy || !link.trim()}>{busy === "link" ? "Đang tải…" : "Dùng build này"}</button>
      </div>
      <p class="hint">Mẹo: chỉ cần chép mã PoB (Ctrl+C) là tool tự hỏi bạn có muốn dùng không.</p>
    </details>
  </div>

  <h3 class="lib">Hoặc chọn trong thư viện build có sẵn</h3>
  <div class="filters">
    <label>Class
      <select bind:value={cls} onchange={() => { asc = ""; skill = ""; }}>
        <option value="">Tất cả</option>
        {#each classes as c}<option>{c}</option>{/each}
      </select>
    </label>
    <label>Ascendancy
      <select bind:value={asc} onchange={() => (skill = "")}>
        <option value="">Tất cả</option>
        {#each ascs as a}<option>{a}</option>{/each}
      </select>
    </label>
    <label>Skill chính
      <select bind:value={skill}>
        <option value="">Tất cả</option>
        {#each skills as s}<option>{s}</option>{/each}
      </select>
    </label>
    <label>Kiểu chơi
      <select bind:value={style}>
        <option value="">Tất cả</option>
        {#each Object.entries(STYLE_LABEL) as [k, v]}<option value={k}>{v}</option>{/each}
      </select>
    </label>
  </div>

  {#if error}<p class="bad">{error}</p>{/if}

  <div class="cards">
    {#each shown as e (e.id)}
      <div class="card">
        <div class="name">{e.name}</div>
        <div class="meta">{e.class}{e.ascendancy ? ` · ${e.ascendancy}` : ""} · {STYLE_LABEL[e.style]} · {e.defense}</div>
        <p>{e.description}</p>
        <div class="actions">
          <a href={e.guide_url} target="_blank" rel="noreferrer">Hướng dẫn gốc</a>
          <button class="primary" onclick={() => choose(e)} disabled={!!busy}>{busy === e.id ? "Đang tải build…" : "Chọn build này"}</button>
        </div>
      </div>
    {:else}
      <p>Không có build nào khớp bộ lọc.</p>
    {/each}
  </div>

</section>

<style>
  .lib { margin: 18px 0 8px; }
  .filters { display: flex; gap: 12px; flex-wrap: wrap; margin-bottom: 12px; }
  h1 { margin: 0 0 4px; font-size: 20px; }
  select { min-width: 160px; display: block; margin-top: 4px; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(300px, 1fr)); gap: 12px; }
  .card { display: flex; flex-direction: column; }
  .card .actions { margin-top: auto; }
  .name { font-weight: 600; font-size: 16px; color: var(--gold); }
  .meta { color: #aaa; font-size: 12px; margin: 2px 0 6px; }
  .card p { margin: 4px 0 8px; font-size: 13px; }
  .actions { display: flex; justify-content: space-between; align-items: center; }
  a { color: #93c5fd; }
  .bad { color: #f87171; }
  .hint { color: #999; font-size: 12px; }
  .row { display: flex; gap: 8px; }

  .ninja { margin-top: 10px; border-color: var(--gold-dim); background: var(--panel); border: 1px solid var(--line); border-radius: 12px; padding: 14px 16px; }
  .ninja h3 { margin: 0 0 6px; font-size: 15px; }
  .ninja ol { margin: 4px 0 8px; padding-left: 20px; }
  .ninja li { margin: 4px 0; }
</style>
