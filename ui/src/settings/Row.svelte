<script lang="ts">
  // One setting in the settings view (C-174): its label, where its value comes from (a badge,
  // with reset where the chosen file sets it), its help on one line (the whole help on hover)
  // and a control that fits it: a stepper for a number, a switch, words side by side or a list.
  import { current, isOwn, numberChange, sectionLabel, sectionOf, show, sourceLabel, stepChange } from "../lib/settings";
  import type { SettingChange, SettingRow } from "../proto";

  let {
    row,
    bad = false,
    why,
    inSection = false,
    onsave,
    onreset,
  }: {
    row: SettingRow;
    /** The number box holds text that is not a whole number in range. */
    bad?: boolean;
    /** Why the last change was not sent (it would cross another line). */
    why?: string;
    /** Say which section it is in (search results). */
    inSection?: boolean;
    /** A change, or `undefined` for text that is no whole number in range. */
    onsave: (row: SettingRow, change: SettingChange | undefined) => void;
    onreset: (row: SettingRow) => void;
  } = $props();

  const value = $derived(current(row));
  const own = $derived(isOwn(row));
  const range = $derived(row.kind.kind === "int" ? `${row.kind.min} to ${row.kind.max}${row.unit ? " " + row.unit : ""}` : "");
  /** Words with up to three options show side by side; more go in a list. */
  const segmented = $derived(row.kind.kind === "choice" && row.kind.options.length <= 3);
  const badge = $derived(own ? "set here" : sourceLabel(row.source));
  const help = $derived(`${row.help}${row.megamud ? `\n\nMegaMud: ${row.megamud}.` : ""}\n\n${row.key}`);
</script>

<div class="row" class:own data-key={row.key} title={help}>
  <div class="words">
    <div class="head">
      <label class="label" for={`set-${row.key}`}>{row.label}</label>
      <span class="badge" data-source={own ? "here" : row.source} title={`Now ${show(row.value)}, from ${sourceLabel(row.source)}`}>{badge}</span>
      {#if own}
        <button class="reset" aria-label={`reset ${row.label}`} title="Take this out of the file: the layer below shows through" onclick={() => onreset(row)}
          >reset</button
        >
      {/if}
      {#if inSection}<span class="where">in {sectionLabel(sectionOf(row))}</span>{/if}
    </div>
    <div class="help" class:why={!!why}>{why ?? row.help}</div>
  </div>
  <div class="control">
    {#if row.kind.kind === "int"}
      <span class="stepper" class:bad={bad || !!why}>
        <button aria-label={`${row.label} down`} tabindex="-1" onclick={() => { const c = stepChange(row, -1); if (c) onsave(row, c); }}>−</button>
        <input
          id={`set-${row.key}`}
          type="text"
          inputmode="numeric"
          size="4"
          value={show(value)}
          title={bad ? `A whole number, ${range}` : range}
          onchange={(e) => onsave(row, numberChange(row, e.currentTarget.value))}
        />
        <button aria-label={`${row.label} up`} tabindex="-1" onclick={() => { const c = stepChange(row, 1); if (c) onsave(row, c); }}>+</button>
      </span>
      <span class="unit">{row.unit}</span>
    {:else if row.kind.kind === "bool"}
      <input
        id={`set-${row.key}`}
        class="switch"
        type="checkbox"
        role="switch"
        checked={value === true}
        onchange={(e) => onsave(row, { key: row.key, value: e.currentTarget.checked })}
      />
    {:else if segmented}
      <span class="seg" role="radiogroup" id={`set-${row.key}`} aria-label={row.label}>
        {#each row.kind.options as o (o)}
          <button role="radio" aria-checked={value === o} class:on={value === o} onclick={() => value !== o && onsave(row, { key: row.key, value: o })}
            >{o}</button
          >
        {/each}
      </span>
    {:else}
      <select id={`set-${row.key}`} value={String(value)} onchange={(e) => onsave(row, { key: row.key, value: e.currentTarget.value })}>
        {#each row.kind.options as o (o)}
          <option value={o}>{o}</option>
        {/each}
      </select>
    {/if}
  </div>
</div>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    height: 48px;
    box-sizing: border-box;
    padding: 4px 12px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-left: 3px solid transparent;
    border-radius: var(--radius);
  }
  .row.own {
    border-left-color: var(--accent);
  }
  .words {
    flex: 1;
    min-width: 0;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 8px;
    white-space: nowrap;
    min-width: 0;
  }
  .label {
    color: var(--text-strong);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .badge,
  .where,
  .reset {
    font-size: var(--size-small);
    color: var(--text-dim);
    flex: none;
  }
  .badge[data-source="here"] {
    color: var(--accent);
    font-weight: 600;
  }
  .badge[data-source="server"] {
    color: var(--state-warning);
  }
  .badge[data-source="mine"],
  .badge[data-source="preset"] {
    color: var(--state-mana);
  }
  .reset {
    background: none;
    border: none;
    padding: 0;
    text-decoration: underline;
    cursor: pointer;
    font-family: inherit;
  }
  .help {
    font-size: var(--size-small);
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .help.why {
    color: var(--state-danger);
  }
  .control {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .stepper {
    display: flex;
    align-items: center;
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    background: var(--surface-inset);
  }
  .stepper.bad {
    border-color: var(--state-danger);
  }
  .stepper button {
    background: none;
    border: none;
    color: var(--text-dim);
    font: inherit;
    width: 22px;
    cursor: pointer;
  }
  .stepper button:hover {
    color: var(--text-strong);
  }
  .stepper input {
    width: 4ch;
    text-align: center;
    font-family: var(--font-mono);
    color: var(--text-strong);
    background: none;
    border: none;
    padding: 3px 0;
  }
  .unit {
    min-width: 3ch;
    font-size: var(--size-small);
    color: var(--text-dim);
  }
  /* A switch drawn as a sliding knob. */
  .switch {
    appearance: none;
    position: relative;
    width: 34px;
    height: 18px;
    margin: 0;
    border-radius: var(--radius);
    background: var(--surface-raised);
    border: var(--border-panel) var(--line);
    cursor: pointer;
  }
  .switch::before {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 12px;
    height: 12px;
    border-radius: var(--radius-small);
    background: var(--text-dim);
    transition: left 0.12s;
  }
  .switch:checked {
    background: var(--accent);
    border-color: var(--accent);
  }
  .switch:checked::before {
    left: 18px;
    background: var(--surface-page);
  }
  .seg {
    display: flex;
    padding: 2px;
    gap: 2px;
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
  }
  .seg button {
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    font-size: var(--size-small);
    padding: 2px 8px;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .seg button.on {
    background: var(--surface-raised);
    color: var(--text-strong);
    font-weight: 600;
  }
  select {
    font: inherit;
    color: var(--text);
    background: var(--surface-inset);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius-small);
    padding: 2px 4px;
  }
</style>
