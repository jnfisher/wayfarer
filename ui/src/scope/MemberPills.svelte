<script lang="ts">
  // Damage and Combat's second row, for a party: its members (and, in Damage, the whole
  // party), a dot on those fighting now. A double click on a name shows it in Play.
  import type { Scope, ScopeGroup } from "../lib/scope";
  import type { Names } from "../lib/parties";
  import type { CharacterState } from "../proto";

  let {
    group,
    selected,
    withParty,
    characters,
    names,
    onscope,
    onplay,
  }: {
    group: ScopeGroup;
    /** The member lit; undefined for the whole party. */
    selected: string | undefined;
    /** A "Party" pill first (Damage); Combat shows one character at a time. */
    withParty: boolean;
    characters: Record<string, CharacterState> | null;
    names: Names;
    onscope: (s: Scope) => void;
    onplay: (id: string) => void;
  } = $props();
</script>

<div class="members">
  <div class="seg" role="tablist" aria-label="Which member">
    {#if withParty}
      <button
        role="tab"
        aria-selected={selected === undefined}
        class:on={selected === undefined}
        title="The whole party"
        onclick={() => onscope({ group: group.key })}>Party</button
      >
    {/if}
    {#each group.members as id (id)}
      {@const busy = !!characters?.[id]?.in_combat}
      <button
        role="tab"
        aria-selected={selected === id}
        class:on={selected === id}
        data-member={id}
        title={`${id === group.leader ? "Leader" : "Follower"}${busy ? " · fighting now" : ""}. Double click to show in Play.`}
        onclick={() => onscope({ group: group.key, member: id })}
        ondblclick={() => onplay(id)}
        >{#if busy}<span class="dot" aria-label="fighting now"></span>{/if}{names[id] ?? id}{#if characters?.[id]?.level !== undefined}<span class="lvl"
            >&nbsp;· L{characters?.[id]?.level}</span
          >{/if}</button
      >
    {/each}
  </div>
</div>

<style>
  .seg {
    display: flex;
    flex-wrap: wrap;
    padding: 2px;
    gap: 2px;
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .seg button {
    background: none;
    border: none;
    color: var(--text);
    font: inherit;
    padding: 3px 10px;
    border-radius: var(--radius-small);
    cursor: pointer;
  }
  .seg button:hover {
    background: var(--surface-hover);
  }
  .seg button.on {
    background: var(--surface-raised);
    color: var(--text-strong);
    font-weight: 600;
  }
  .members {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: -4px;
  }
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: var(--radius-small);
    background: var(--state-fighting);
    margin-right: 6px;
    vertical-align: middle;
  }
  .lvl {
    color: var(--text-dim);
    font-weight: 400;
  }
</style>
