<script lang="ts">
  // Every journey, and which ones stand on which.
  //
  // The list beside it can say a journey continues from another; only a
  // picture shows the shape all of them make — a sign-up that four others
  // start from, and the one broken foundation everything above it inherits.
  // Picking a box opens that journey's steps.
  import type { Severity } from "../api/Severity";
  import { onDestroy } from "svelte";
  import Canvas from "../graph/Canvas.svelte";
  import { browserEngine } from "../graph/elk";
  import { around, inChains, journeyId, journeyMap, journeyOf, type Placed, standing } from "./map";

  interface Props {
    walks: Placed[];
    /** The journey being read, to ring on the map. */
    current: string | null;
    onpick: (name: string) => void;
  }

  const { walks, current, onpick }: Props = $props();

  const engine = browserEngine();
  onDestroy(() => engine.dispose());

  /**
   * Whether the journeys in no chain are drawn too. Off by default once there
   * is a chain to show: two hundred unconnected boxes around four connected
   * ones bury the one shape this picture exists for. Never off silently — the
   * caption says how many are left out, and one click draws them.
   */
  let everything = $state(false);
  const chained = $derived(inChains(walks));
  const alone = $derived(walks.length - chained.size);
  const narrowed = $derived(chained.size > 0 && !everything);
  const drawn = $derived(
    journeyMap(narrowed ? walks.filter((entry) => chained.has(entry.walk.name)) : walks),
  );
  const linked = $derived(standing(walks));
  /**
   * What the boxes say and which arrows there are. The canvas lays out again
   * only when the set of ids changes, and a re-walk keeps the ids while it
   * changes a verdict or adds a use between two journeys already drawn;
   * without this the boxes would keep saying what they said before.
   */
  const said = $derived(JSON.stringify([drawn.nodes.map((node) => node.summary), drawn.edges]));
  // A verdict is not a diagnostic, and a journey that is not supported yet is
  // a backlog item rather than an error: the boxes carry no severity badge.
  const NONE = new Map<string, Severity>();
</script>

<div class="map">
  <div class="stage">
    {#key said}
    <Canvas
      {engine}
      view="modules"
      nodes={drawn.nodes}
      edges={drawn.edges}
      severities={NONE}
      selected={current === null ? null : journeyId(current)}
      frame={null}
      trace={current === null ? null : around(drawn, current)}
      onselect={(id) => {
        const name = id === null ? null : journeyOf(id);
        if (name !== null) {
          onpick(name);
        }
      }}
      bare={drawn.nodes.length < 12}
    />
    {/key}
  </div>
  <p class="prose caveat">
    {walks.length} journey{walks.length === 1 ? "" : "s"}
    {#if linked === 0}
      — none stands on another yet. A journey that starts where another
      ended says so with <code>after: TheOtherJourney</code>, one that walks
      another as setup with <code>uses: TheOtherJourney with name as other</code>,
      and either is drawn here with an arrow from it.
    {:else}
      · {linked} stand{linked === 1 ? "s" : ""} on another · pick one to read its
      steps
      {#if alone > 0}
        ·
        {#if narrowed}
          {alone} in no chain {alone === 1 ? "is" : "are"} not drawn
          <button type="button" class="more" onclick={() => (everything = true)}>Draw them too</button>
        {:else}
          <button type="button" class="more" onclick={() => (everything = false)}>
            Only the {chained.size} in a chain
          </button>
        {/if}
      {/if}
    {/if}
  </p>
</div>

<style>
  .map {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100%;
    min-height: 0;
  }
  .stage {
    min-height: 0;
    position: relative;
  }
  .more {
    padding: 0 var(--gap-1);
    font-size: inherit;
    color: var(--behaviour);
    text-decoration: underline;
  }
  .caveat {
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--t-micro);
    color: var(--ink-dim);
    border-top: 1px solid var(--line);
  }
</style>
