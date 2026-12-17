<script lang="ts">
  // A frame of the Command view (C-170): a party, headed by what it is doing and its exp per
  // hour, its members' cards in rank order and those apart from the leader last, dashed; or
  // "On their own" for the characters in no party. Frames wrap; the cards inside one do too.
  import type { Snippet } from "svelte";
  import type { CommandGroup } from "../lib/command";
  import { rate } from "../lib/shell";

  let { group, children }: { group: CommandGroup; children: Snippet } = $props();
</script>

<section class="frame {group.kind}" aria-label={group.kind === "party" ? `Party: ${group.line}` : group.title}>
  <header>
    {#if group.kind === "party"}
      <span class="flag" aria-hidden="true">⚑</span>
    {/if}
    <span class="title">{group.title}</span>
    <!-- The line takes what room there is and adds none: the frame is as wide as its cards. -->
    <span class="line" title={group.line}>{group.line}</span>
    {#if group.kind === "party"}
      <span class="exp" title="The party's exp per hour: its members' run rates summed"
        ><b>{rate(group.expRate)}</b> exp/h</span
      >
    {/if}
  </header>
  <div class="cards">{@render children()}</div>
</section>

<style>
  .frame {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 8px 8px;
    font-family: var(--font-ui);
    font-size: var(--size-small);
    border: var(--border-panel) var(--line);
    border-radius: var(--radius);
  }
  .frame.party {
    border-color: var(--state-party);
    background: var(--surface-inset);
  }
  .frame.alone {
    border-style: dashed;
  }
  header {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
    white-space: nowrap;
  }
  .flag,
  .title {
    color: var(--state-party);
    font-weight: 600;
  }
  .alone .title {
    color: var(--text);
  }
  .line {
    flex: 1 1 0;
    width: 0;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text);
  }
  .exp {
    color: var(--text-dim);
  }
  .exp b {
    font-family: var(--font-mono);
    color: var(--text-strong);
  }
  .cards {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
