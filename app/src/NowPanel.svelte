<script lang="ts">
  import type { GuideStage, StoredPlan } from "./lib/api";

  let { st, prev, next, plan, level, ontick, account, syncing, syncMsg, onsync, onaccount }: {
    st: GuideStage;
    prev: GuideStage | null;
    next: GuideStage | null;
    plan: StoredPlan | null;
    level: number;
    ontick: (i: number) => void;
    account: string;
    syncing: boolean;
    syncMsg: string;
    onsync: () => void;
    onaccount: (name: string) => void;
  } = $props();

  let accountInput = $state("");

  // Next passives not yet ticked.
  let todo = $derived(
    plan ? plan.plan.steps.map((s, i) => [i, s] as const).filter(([i]) => !plan!.done[i]).slice(0, 3) : [],
  );
  let toNotable = $derived.by(() => {
    if (!plan) return null;
    let n = 0;
    for (let i = 0; i < plan.plan.steps.length; i++) {
      if (plan.done[i]) continue;
      n++;
      const s = plan.plan.steps[i];
      if (s.kind === "Notable" || s.kind === "Keystone") return { name: s.name, n };
    }
    return null;
  });

  const enabledGems = (g: GuideStage["gems"][number]) => g.gems.filter((x) => x.enabled).map((x) => x.name);
  let mainGroup = $derived(st.gems.find((g) => g.gems.some((x) => x.name === st.main_skill)) ?? null);
  let mainGems = $derived(mainGroup ? enabledGems(mainGroup) : []);
  let prevNames = $derived(new Set(prev ? prev.gems.flatMap(enabledGems) : []));
  let newGems = $derived(prev ? [...new Set(st.gems.filter((g) => g.enabled).flatMap(enabledGems))].filter((n) => !prevNames.has(n)) : []);
  let otherGroups = $derived(st.gems.filter((g) => g.enabled && g !== mainGroup && g.gems.length));
</script>

<div class="now">
  <div class="card">
    <h3>1. Passive lấy tiếp</h3>
    {#if todo.length}
      <ol>
        {#each todo as [i, s]}
          <li class={s.kind}>
            <label><input type="checkbox" onchange={() => ontick(i)} /> {s.name}</label>
          </li>
        {/each}
      </ol>
      {#if toNotable}<p class="note">Còn {toNotable.n} điểm tới <b>{toNotable.name}</b>.</p>{/if}
    {:else}
      <p>Đã lấy hết passive của build.</p>
    {/if}
    {#if account}
      <p class="hint">
        App tự đánh dấu điểm bạn đã lấy trong game (đọc hồ sơ công khai của <b>{account}</b>, khoảng 90 giây một lần).
        <button onclick={onsync} disabled={syncing}>{syncing ? "Đang đồng bộ…" : "Đồng bộ ngay"}</button>
      </p>
    {:else}
      <p class="hint">Muốn app tự đánh dấu điểm đã lấy? Nhập tên tài khoản PoE (vd. <code>Ten#1234</code>), và trên pathofexile.com → Privacy Settings bỏ chọn "Hide Characters".</p>
      <p class="row">
        <input bind:value={accountInput} placeholder="Ten#1234" />
        <button onclick={() => onaccount(accountInput)} disabled={!accountInput.includes("#")}>Lưu</button>
      </p>
    {/if}
    {#if syncMsg}<p class="note">{syncMsg}</p>{/if}
  </div>

  <div class="card">
    <h3>2. Gem cần gắn</h3>
    {#if mainGems.length}
      <p>Skill chính: <b>{mainGems[0] === st.main_skill ? mainGems[0] : st.main_skill}</b></p>
      <p class="links">Nối chung một món đồ: {mainGems.join(" + ")}</p>
    {:else}
      <p>Mốc này không có gem.</p>
    {/if}
    {#if newGems.length}<p class="new">Mới ở mốc này: {newGems.join(", ")}</p>{/if}
    {#if otherGroups.length}
      <details>
        <summary>Các nhóm gem khác ({otherGroups.length})</summary>
        {#each otherGroups as g}<div class="links">{enabledGems(g).join(" + ")}</div>{/each}
      </details>
    {/if}
  </div>

  <div class="card wide">
    <h3>3. Đồ nên tìm</h3>
    {#if st.gear.length}
      <table>
        <tbody>
          {#each st.gear as g}
            <tr>
              <td class="slot">{g.slot}</td>
              <td>
                {#if g.item.rarity === "Unique"}<span class="unique">{g.item.name}</span> (unique)
                {:else}<span>{g.item.base || g.item.name}</span>{#if g.item.core.length}: {g.item.core.slice(0, 3).join(" · ")}{/if}
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="hint">Dòng sau dấu ":" là dòng quan trọng nhất (gợi ý tự động). Chi tiết ở tab Trang bị.</p>
    {:else}
      <p>Guide không ghi đồ cho mốc này. Cứ dùng đồ có life + kháng.</p>
    {/if}
  </div>

  {#if next}
    <p class="next">Mốc tiếp theo: <b>{next.stage.title}</b> từ lv {next.stage.from_level} (còn {Math.max(0, next.stage.from_level - level)} cấp).</p>
  {/if}
</div>

<style>
  .now { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; }
  .card { background: #1e1e26; border: 1px solid #333; border-radius: 6px; padding: 10px 12px; }
  .card.wide { grid-column: 1 / -1; }
  h3 { margin: 0 0 6px; font-size: 15px; color: #4ade80; }
  ol { margin: 0; padding-left: 20px; }
  li.Notable, li.Keystone { font-weight: 600; }
  li.Keystone { color: #f0c36b; }
  .note { color: #c9a64a; margin: 6px 0 0; }
  .hint { color: #888; font-size: 12px; margin: 6px 0 0; }
  .links { color: #cbd5e1; }
  .new { color: #f0c36b; }
  .next { grid-column: 1 / -1; color: #aaa; margin: 0; }
  table { border-collapse: collapse; width: 100%; font-size: 13px; }
  td { padding: 3px 6px; border-bottom: 1px solid #2a2a33; vertical-align: top; }
  td.slot { color: #999; white-space: nowrap; width: 110px; }
  .unique { color: #c9802e; font-weight: 600; }
  p { margin: 4px 0; }
</style>
