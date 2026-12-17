<script lang="ts">
  // The new page's roster (C-166, docs/web-ui.md "The new page"): every character, grouped by
  // party with those in none under "On their own"; a small HP bar, exp per hour and one word
  // for what it is doing. A click focuses the character, as Alt+1 to Alt+6 do.
  import type { CharacterState, PartyStatus, SessionInfo } from "../proto";
  import { doingWord, expPerHour, hpFraction, hpTone, rate, rosterGroups } from "../lib/shell";

  let {
    sessions,
    parties,
    characters,
    focused,
    onfocus,
  }: {
    sessions: SessionInfo[];
    parties: PartyStatus[];
    /** The brain's snapshots; null with no brain attached. */
    characters: Record<string, CharacterState> | null;
    focused: number;
    onfocus: (index: number) => void;
  } = $props();

  const groups = $derived(rosterGroups(sessions, parties));
</script>

{#each groups as g (g.leader ?? "")}
  <section aria-label={g.title}>
    <h2 class:party={g.leader !== undefined}>{g.title}</h2>
    <ul>
      {#each g.rows as { info, index } (info.id)}
        {@const c = characters?.[info.id]}
        <li>
          <button
            class="row"
            class:focused={index === focused}
            aria-current={index === focused ? "true" : undefined}
            title="Focus {info.name} (Alt+{index + 1})"
            onclick={() => onfocus(index)}
          >
            <span class="name">
              {#if g.leader === info.id}<span class="star" title="Leader">★</span>{/if}{info.name}
            </span>
            <span class="hp {hpTone(c)}" title={c?.hp !== undefined ? `HP ${c.hp}/${c.hp_max ?? "?"}` : "HP unknown"}>
              <span class="fill" style:width="{hpFraction(c) * 100}%"></span>
            </span>
            <span class="line">{rate(expPerHour(c))} exp/h · {doingWord(info, c)}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
{:else}
  <p class="none">No characters</p>
{/each}

<style>
  section {
    padding: 8px 6px 4px;
  }
  h2 {
    margin: 0 4px 4px;
    font-size: var(--size-small);
    font-weight: 600;
    color: var(--text-dim);
  }
  h2.party {
    color: var(--state-party);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    display: grid;
    grid-template-columns: 1fr 36px;
    align-items: center;
    column-gap: 6px;
    width: 100%;
    margin: 0 0 3px;
    padding: 4px 8px;
    font: inherit;
    text-align: left;
    color: var(--text);
    background: transparent;
    border: var(--border-panel) transparent;
    border-radius: var(--radius);
    cursor: pointer;
  }
  .row:hover {
    background: var(--surface-hover);
  }
  .row.focused {
    background: var(--surface-raised);
    border-color: var(--line-focus);
  }
  .name {
    color: var(--text-strong);
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .star {
    color: var(--state-party);
    margin-right: 0.3em;
  }
  .line {
    grid-column: 1 / -1;
    font-size: var(--size-small);
    color: var(--text-dim);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .hp {
    height: 4px;
    background: var(--surface-inset);
    border-radius: var(--radius-small);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    transition: width 300ms ease;
  }
  .hp.health .fill {
    background: var(--state-health);
  }
  .hp.warning .fill {
    background: var(--state-warning);
  }
  .hp.danger .fill {
    background: var(--state-danger);
  }
  .none {
    margin: 12px;
    color: var(--text-dim);
  }
</style>
