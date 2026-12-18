<script lang="ts">
  // wayfarer's help (C-175): a panel over the view, in the panel's frame (shell/Panel.svelte),
  // with the keys (lib/keys.ts, the one table), the state badges and the files.
  import { BADGE_MEANINGS, FILES_HELP, INPUT_VS_KEYS, KEY_ROWS } from "./lib/keys";

  const groups = [...new Set(KEY_ROWS.map((r) => r.group))];
</script>

<div class="page" aria-label="wayfarer help">
  <h2>Keys</h2>
  {#each groups as group}
    <h3>{group}</h3>
    <table>
      <tbody>
        {#each KEY_ROWS.filter((r) => r.group === group) as row}
          <tr><th scope="row">{row.keys}</th><td>{row.does}</td></tr>
        {/each}
      </tbody>
    </table>
  {/each}

  <h2>Input line and keys mode</h2>
  <p>{INPUT_VS_KEYS}</p>

  <h2>State badges</h2>
  <table>
    <tbody>
      {#each Object.entries(BADGE_MEANINGS) as [state, meaning]}
        <tr><th scope="row" class="badge {state}">{state}</th><td>{meaning}</td></tr>
      {/each}
    </tbody>
  </table>

  <h2>Files</h2>
  <ul>
    {#each FILES_HELP as line}
      <li>{line}</li>
    {/each}
  </ul>
</div>

<style>
  /* The panel's frame has the title and the close button. */
  .page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 16px 16px;
  }
  .page table {
    width: 100%;
  }
  .page th {
    width: 32%;
    white-space: normal;
  }
  .page tr + tr th,
  .page tr + tr td {
    border-top: 1px solid var(--line);
  }
  .page h2 {
    font-family: var(--font-display);
    font-weight: 700;
  }
  h2,
  h3 {
    margin: 1em 0 0;
    font: inherit;
    color: var(--accent);
  }
  h3 {
    color: var(--emphasis);
  }
  table {
    border-collapse: collapse;
  }
  th {
    padding-right: 2ch;
    text-align: left;
    font-weight: normal;
    color: var(--text-strong);
    vertical-align: top;
    white-space: nowrap;
  }
  td {
    vertical-align: top;
  }
  p,
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  th.badge {
    padding: 0 1ch;
    color: var(--text-on-raised);
    background: var(--surface-raised);
  }
  th.badge.connecting {
    background: var(--conn-connecting);
    color: var(--text-on-fill);
  }
  th.badge.connected {
    background: var(--conn-connected);
    color: var(--text-on-fill);
  }
  th.badge.logon {
    background: var(--conn-logon);
    color: var(--text-on-fill);
  }
  th.badge.menu {
    background: var(--conn-menu);
    color: var(--text-on-fill);
  }
  th.badge.realm {
    background: var(--state-good);
    color: var(--text-on-fill);
  }
  th.badge.lost {
    background: var(--state-danger);
    color: var(--text-on-fill);
  }
  th.badge.closed {
    background: var(--state-off);
    color: var(--text);
  }
</style>
