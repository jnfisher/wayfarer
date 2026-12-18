<script lang="ts">
  // Damage and Combat's first row: "All", one pill per party and one per character in no
  // party, a dot on those fighting now; "Follow Play" and the jump to Play beside them
  // (lib/scope.ts). A double click on a pill shows its character in Play too.
  import { ALL, inCombat, type Scope, type ScopeGroup } from "../lib/scope";
  import type { Names } from "../lib/parties";
  import type { CharacterState } from "../proto";

  let {
    groups,
    scope,
    follow,
    characters,
    names,
    shownId,
    onscope,
    onfollow,
    onplay,
  }: {
    groups: ScopeGroup[];
    /** What is shown now. */
    scope: Scope;
    follow: boolean;
    characters: Record<string, CharacterState> | null;
    names: Names;
    /** The character "Show in Play" goes to: the member shown, or the group's leader. */
    shownId: string | undefined;
    onscope: (s: Scope) => void;
    onfollow: (on: boolean) => void;
    onplay: (id: string) => void;
  } = $props();

  const fighting = $derived(groups.filter((g) => inCombat(g.members, characters)).length);
</script>

<div class="seg groups" role="tablist" aria-label="Whose fights">
  <button
    role="tab"
    aria-selected={scope.group === ALL}
    class:on={scope.group === ALL}
    title={`Every party and character side by side${fighting ? ` (${fighting} fighting now)` : ""}`}
    onclick={() => onscope({ group: ALL })}>All</button
  >
  {#each groups as g (g.key)}
    {@const busy = inCombat(g.members, characters)}
    <button
      role="tab"
      aria-selected={scope.group === g.key}
      class:on={scope.group === g.key}
      data-group={g.key}
      title={`${g.party ? g.members.map((id) => names[id] ?? id).join(", ") : "In no party"}${busy ? " · fighting now" : ""}. Double click to show in Play.`}
      onclick={() => onscope({ group: g.key })}
      ondblclick={() => onplay(g.leader)}
      >{#if busy}<span class="dot" aria-label="fighting now"></span>{/if}{g.label}</button
    >
  {/each}
</div>
<button
  class="toggle"
  class:on={follow}
  aria-pressed={follow}
  title="Follow Play: show the group of the character focused in Play. Off, Damage and Combat keep their own choice."
  onclick={() => onfollow(!follow)}>Follow Play</button
>
{#if shownId}
  <button class="toggle jump" title={`Show ${names[shownId] ?? shownId} in Play`} onclick={() => onplay(shownId)}
    >Play ↗</button
  >
{/if}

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
  .dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: var(--radius-small);
    background: var(--state-fighting);
    margin-right: 6px;
    vertical-align: middle;
  }
  .toggle {
    background: var(--surface-panel);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
    color: var(--text-dim);
    font: inherit;
    padding: 4px 10px;
    cursor: pointer;
  }
  .toggle:hover {
    background: var(--surface-hover);
  }
  .toggle.on {
    color: var(--text-strong);
    border-color: var(--emphasis);
  }
  .jump {
    color: var(--text);
  }
</style>
