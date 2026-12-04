<script lang="ts">
  // Under one row of Stands on: what that journey stood on, every level down,
  // as each came out *here* — in the world the uses before it left — which is
  // not always how it comes out walked alone.
  //
  // Folded, the way where a ground started is: the row says whether the ground
  // held, and that is what most readers came for. The summary says how many
  // more there are and how many of them did not hold, so a failure two levels
  // down is seen from the top without opening anything — and opening it says
  // where. Each level is indented under the one that named it, with the same
  // mark, name, count and refusal as the row itself.

  import type { Ground } from "../api/Ground";
  import Verdict from "../panels/Verdict.svelte";
  import { type Below, below, failingBelow, moreBelow, stepsHeld, useLabel, wrongBelow } from "./below";
  import { MARK, MEANING } from "./verdicts";

  interface Props {
    ground: Ground;
    /** Open a journey, from the one being read. */
    onopen: (name: string) => void;
  }

  const { ground, onopen }: Props = $props();

  const rows = $derived(below(ground));
  const more = $derived(moreBelow(rows));
  const failing = $derived(failingBelow(rows));
  const wrong = $derived(wrongBelow(rows));
</script>

{#snippet level(rows: Below[])}
  <ul>
    {#each rows as row, at (`${at}:${row.ground.journey}`)}
      <li class:unsound={row.verdict !== "specified"}>
        <Verdict kind={MARK[row.verdict]} label={MEANING[row.verdict]} />
        <div class="use">
          <button
            type="button"
            class="journey-link"
            title="Read {row.ground.title}"
            aria-label={useLabel(row.ground)}
            onclick={() => onopen(row.ground.journey)}
          >
            <code>{row.ground.journey}</code>
          </button>
          {#if row.ground.asked.length > 0}
            <!-- Struck name by name, as on the row itself. -->
            <span class="handed">
              with {#each row.ground.asked as name, index (index)}{#if index > 0}{", "}{/if}<span
                  class:struck={!row.ground.handed.some(
                    (handed) => handed.from === name.from && handed.to === name.to,
                  )}>{name.from} as {name.to}</span
                >{/each}
            </span>
          {/if}
          <span class="whereabouts">{stepsHeld(row.ground)}</span>
          {#if row.above}
            <span class="stops">listed above</span>
          {/if}
          {#each row.ground.refused as why, index (index)}
            <p class="refusal">{why}</p>
          {/each}
        </div>
        {#if row.under.length > 0}
          {@render level(row.under)}
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#if rows.length > 0}
  <!-- Written wrong apart from not holding, as the card above says them: one
       is the journey file's to fix, the other the specification's. -->
  <details class="below" class:unsound={failing > 0} class:wrong={failing === 0 && wrong > 0}>
    <summary>
      stands on {more} more{#if failing > 0}, {failing} of which {failing === 1 ? "does" : "do"} not hold{/if}{#if wrong > 0}, {wrong} written wrong{/if}
    </summary>
    {@render level(rows)}
  </details>
{/if}

<style>
  .below {
    flex-basis: 100%;
    font-size: var(--t-small);
    color: var(--ink-dim);
  }
  .below summary {
    cursor: pointer;
    width: fit-content;
  }
  .below summary:hover {
    color: var(--ink);
  }
  .below.unsound summary {
    color: var(--verdict-false);
  }
  .below.wrong summary {
    color: var(--verdict-miswritten);
  }
  ul {
    margin: var(--gap-1) 0 0;
    padding-left: var(--gap-3);
    list-style: none;
    border-left: 1px solid var(--line-strong);
  }
  li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    column-gap: var(--gap-2);
    align-items: baseline;
    padding: var(--gap-1) 0 0;
  }
  /* A level under a row spans both columns, so it indents from the mark. */
  li > ul {
    grid-column: 1 / -1;
    margin-left: var(--gap-2);
  }
  .use {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: var(--gap-2);
    row-gap: var(--gap-1);
  }
  .journey-link {
    padding: 0;
    color: var(--behaviour);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
  }
  .journey-link:hover {
    text-decoration-color: currentColor;
  }
  /* The same as the row above it says them, so a level reads as a row. */
  .handed,
  .whereabouts {
    font-family: var(--font-mono);
    color: var(--ink-dim);
  }
  li.unsound > .use > .whereabouts {
    color: var(--verdict-unknown);
  }
  .handed .struck {
    text-decoration: line-through;
    text-decoration-color: var(--verdict-false);
  }
  .stops {
    font-style: italic;
  }
  .refusal {
    flex-basis: 100%;
    margin: 0;
    color: var(--verdict-false);
  }
</style>
