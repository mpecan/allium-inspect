<script lang="ts">
  // A step, or the whole journey, as the route it took through the spec.
  //
  // Opened from a step. It answers the question the list of verdicts cannot:
  // *where in the spec did this go?* — which trigger an act set off, which
  // rules woke and what became of each, what was made. The canvas shows the
  // constructs and how they are joined; the list beside it says how each was
  // touched, because a box cannot say "this rule was refused".
  //
  // A pop-up for the same reason the focus pop-up is one: the journey being
  // read stays where it was underneath.
  import type { Edge } from "../api/Edge";
  import type { OutlineNode } from "../api/OutlineNode";
  import type { Severity } from "../api/Severity";
  import type { Walk } from "../api/Walk";
  import { onDestroy } from "svelte";
  import Canvas from "../graph/Canvas.svelte";
  import { browserEngine } from "../graph/elk";
  import { route, touchesOf, WAY } from "./path";

  interface Props {
    walk: Walk;
    /** The step it was opened from. */
    step: number;
    /** Every construct in the outline, whatever is switched off on the canvas. */
    nodes: OutlineNode[];
    edges: Edge[];
    severities: Map<string, Severity>;
    /** Show a construct on the main canvas. */
    onshow: (id: string) => void;
    onclose: () => void;
  }

  const { walk, step, nodes, edges, severities, onshow, onclose }: Props = $props();

  const engine = browserEngine();
  onDestroy(() => engine.dispose());

  /** The step, or null for every step. */
  let scope = $state<number | null>(null);
  $effect.pre(() => {
    scope = step;
  });
  let panel = $state<HTMLDialogElement | null>(null);
  let picked = $state<string | null>(null);

  const touches = $derived(touchesOf(walk, scope));
  const shown = $derived(route(touches, nodes, edges));
  const heading = $derived(walk.steps.find((s) => s.number === step));

  $effect(() => {
    panel?.showModal();
  });
</script>

<dialog
  bind:this={panel}
  aria-label="The route {walk.title} took through the spec"
  onclose={onclose}
  onclick={(event) => {
    if (event.target === panel) {
      panel?.close();
    }
  }}
>
  <header>
    <div class="what">
      <p class="eyebrow">in the spec</p>
      <h2>{walk.title}</h2>
      {#if scope !== null && heading}
        <p class="address">step {heading.number} · {heading.title}</p>
      {:else}
        <p class="address">every step</p>
      {/if}
    </div>

    <ul class="forms">
      <li>
        <button
          type="button"
          class:current={scope === step}
          aria-current={scope === step ? "true" : undefined}
          onclick={() => (scope = step)}
        >
          This step
        </button>
      </li>
      <li>
        <button
          type="button"
          class:current={scope === null}
          aria-current={scope === null ? "true" : undefined}
          onclick={() => (scope = null)}
        >
          The whole journey
        </button>
      </li>
    </ul>

    <button type="button" class="close" title="Close" onclick={() => panel?.close()}>
      ×
    </button>
  </header>

  <div class="body">
    <div class="stage">
      {#if touches.length > 0 && shown.nodes.length === 0}
        <p class="prose empty">
          Nothing this reached is in the spec on screen — see the list beside
          this.
        </p>
      {:else if shown.nodes.length === 0}
        <p class="prose empty">
          {#if scope === null}
            No step of this journey reached anything in the spec.
          {:else}
            This step reached nothing in the spec: it set nothing off and
            nothing was due. A step that only asserts has no route to draw.
          {/if}
        </p>
      {:else}
        {#key scope}
          <Canvas
            {engine}
            view="flow"
            nodes={shown.nodes}
            edges={shown.edges}
            {severities}
            selected={picked}
            frame={null}
            trace={null}
            onselect={(id) => (picked = id)}
            onopen={(id) => {
              onshow(id);
              panel?.close();
            }}
            bare
          />
        {/key}
      {/if}
    </div>

    <section class="ways" aria-label="How each was touched">
      {#each shown.ways as way (way.how)}
        <h3>{WAY[way.how]}</h3>
        <ul>
          {#each way.nodes as node (node.id)}
            <li>
              <button
                type="button"
                class:picked={picked === node.id}
                title="Show {node.name} on the main canvas"
                onclick={() => {
                  onshow(node.id);
                  panel?.close();
                }}
              >
                <span class="kind">{node.kind}</span>
                {node.name}
              </button>
            </li>
          {/each}
        </ul>
      {/each}
      {#if shown.missing.length > 0}
        <!-- Said rather than dropped: the report and the outline are fetched
             apart, and a reload landing between them can leave the walk
             naming a construct the picture on screen no longer has. -->
        <p class="prose missing" role="status">
          {shown.missing.length} construct{shown.missing.length === 1 ? "" : "s"} this
          walk reached {shown.missing.length === 1 ? "is" : "are"} not in the spec on
          screen: {shown.missing.join(", ")}. The spec may have changed since the
          journeys were walked.
        </p>
      {/if}
    </section>
  </div>

  <p class="prose caveat">
    What the simulator reached when it walked this journey · double-click a
    construct, or pick one from the list, to show it on the main canvas
  </p>
</dialog>

<style>
  dialog {
    width: min(92vw, 1280px);
    height: min(82vh, 820px);
    padding: 0;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr) auto;
    color: var(--ink);
    background: var(--ground-panel);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
  }
  dialog::backdrop {
    background: color-mix(in srgb, var(--ground-canvas) 72%, transparent);
  }

  header {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: start;
    gap: var(--gap-3);
    padding: var(--gap-3);
    border-bottom: 1px solid var(--line);
  }

  h2 {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 500;
    color: var(--behaviour);
  }

  .address {
    margin: 0;
    font-size: var(--t-small);
    color: var(--ink-dim);
  }

  .forms {
    display: flex;
    gap: var(--gap-1);
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .forms button {
    padding: 2px var(--gap-2);
    font-size: var(--t-small);
    color: var(--ink-dim);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .forms button.current {
    color: var(--behaviour);
    border-color: var(--behaviour);
    background: var(--ground-raised);
  }

  .close {
    font-size: 1.1rem;
    line-height: 1;
    padding: 0 var(--gap-2);
    color: var(--ink-dim);
  }
  .close:hover {
    color: var(--ink);
  }

  .body {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 16rem;
    min-height: 0;
  }

  .stage {
    min-height: 0;
    position: relative;
  }

  .ways {
    overflow: auto;
    padding: var(--gap-3);
    border-left: 1px solid var(--line);
    font-size: var(--t-small);
  }
  .ways h3 {
    margin: var(--gap-2) 0 var(--gap-1);
    font-size: var(--t-micro);
    font-weight: normal;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--ink-dim);
  }
  .ways h3:first-child {
    margin-top: 0;
  }
  .ways ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .ways button {
    display: flex;
    gap: var(--gap-1);
    align-items: baseline;
    width: 100%;
    text-align: left;
    padding: 1px 0;
    color: var(--ink);
  }
  .ways button:hover,
  .ways button.picked {
    color: var(--behaviour);
  }
  .kind {
    font-size: var(--t-micro);
    color: var(--ink-dim);
  }
  .missing {
    margin-top: var(--gap-3);
    color: var(--ink-dim);
  }

  .empty {
    padding: var(--gap-4);
    color: var(--ink-dim);
  }

  .caveat {
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--t-micro);
    color: var(--ink-dim);
    border-top: 1px solid var(--line);
  }
</style>
