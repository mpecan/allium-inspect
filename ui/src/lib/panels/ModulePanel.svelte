<script lang="ts">
  // A file, read from the outside.
  //
  // The inspector answers "what is this construct"; this answers "what is this
  // file to the rest of the set". They are different questions with different
  // shapes, which is why this is not a branch inside `Inspector`: a module has
  // no fields, no clauses and no source span, and every part of that panel
  // would be switched off.
  //
  // The list that matters is `exported`. Allium has no `pub`, so a file's
  // interface is whatever the other files reached for — and unlike everything
  // else in the inspector, that is not readable from the declaration. It is
  // only knowable by looking at every edge in the set, which is precisely the
  // work a person should not be doing by hand.

  //
  // One thing here is asked for rather than computed: the obligations of the
  // module that name none of its constructs. They travel with the module's
  // detail, and until it is here the panel says it is reading rather than
  // implying there are none.

  import type { Obligation } from "../api/Obligation";
  import type { Span } from "../api/Span";
  import type { ModuleState } from "../detail";
  import type { ModuleReport } from "../graph/modules";
  import Obligations from "./Obligations.svelte";

  interface Props {
    report: ModuleReport;
    path: string;
    onselect: (id: string) => void;
    /** The module's detail, or where asking for it has got to. */
    detail: ModuleState;
    /** Ask for the detail again, after a failure. */
    onretry: () => void;
    /** Show this span in the source strip. */
    onspan: (span: Span) => void;
  }

  const { report, path, onselect, detail, onretry, onspan }: Props = $props();

  /** What the obligations are owed by, each name once, in the order given. */
  function owners(obligations: Obligation[]): string[] {
    return [...new Set(obligations.map((obligation) => obligation.construct))];
  }

  const reach = $derived(report.exported.length);
</script>

<aside class="panel" aria-label="About this module">
  <p class="kind">module</p>
  <h2>{report.module}</h2>
  {#if path}
    <p class="address">{path}</p>
  {/if}

  <section>
    <h3>What it holds</h3>
    <ul class="census">
      <li><span>constructs</span><span class="n">{report.held}</span></li>
      <li><span>reached for from outside</span><span class="n">{reach}</span></li>
    </ul>
    <p class="prose">
      {#if reach === 0}
        Nothing outside this file refers to anything in it. It is a leaf: change
        it freely, and nothing else in the set has to know.
      {:else}
        {reach} of its {report.held} constructs are named by another file. Those
        are the ones that cannot change quietly.
      {/if}
    </p>
  </section>

  {#if detail.kind === "ready"}
    {@const unattached = detail.detail.unattached}
    {#if unattached.length > 0}
      <section>
        <h3>Owed by constructs not drawn here</h3>
        <p class="prose">
          {unattached.length} obligation{unattached.length === 1 ? "" : "s"} in this module
          {unattached.length === 1 ? "is" : "are"} owed by {owners(unattached).join(", ")}.
          allium plan derives tests for {owners(unattached).length === 1 ? "it" : "them"}, but this
          tool draws no construct by that name — a contract, for one, is not drawn.
        </p>
        <Obligations obligations={unattached} {onspan} />
      </section>
    {/if}
  {:else if detail.kind === "failed"}
    <section role="alert">
      <p class="prose">Could not read what this module owes: {detail.message}</p>
      <button type="button" class="retry" onclick={onretry}>Retry</button>
    </section>
  {:else if detail.kind !== "idle"}
    <section aria-busy="true">
      <p class="prose">Reading what this module owes…</p>
    </section>
  {/if}

  {#if report.neighbours.length > 0}
    <section>
      <h3>Who it touches</h3>
      <ul class="neighbours">
        {#each report.neighbours as near (near.module)}
          <li>
            <span class="name">{near.module}</span>
            <span class="flows">
              {#if near.out > 0}<span class="out">{near.out} out</span>{/if}
              {#if near.into > 0}<span class="into">{near.into} in</span>{/if}
            </span>
          </li>
        {/each}
      </ul>
      {#if report.neighbours.some((near) => near.out > 0 && near.into > 0)}
        <p class="prose">
          A file listed with both directions is one this module and that one
          each reach into. Two files that need each other are one file that has
          not been split, or a dependency going the wrong way.
        </p>
      {/if}
    </section>
  {/if}

  {#if reach > 0}
    <section>
      <h3>Its surface</h3>
      <p class="prose">
        What the rest of the set reaches for. The spec never declares this —
        it is what the other files happen to name.
      </p>
      <ul class="exported">
        {#each report.exported as item (item.node.id)}
          <li>
            <button type="button" onclick={() => onselect(item.node.id)}>
              <span class="eyebrow">{item.node.kind}</span>
              <span class="name">{item.node.name}</span>
            </button>
            <span class="n">{item.count}</span>
            <span class="by">{item.from.join(", ")}</span>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</aside>

<style>
  .panel {
    border-left: 1px solid var(--line);
    background: var(--ground-panel);
    padding: var(--gap-4) var(--gap-3);
    overflow-y: auto;
    min-height: 0;
  }

  .kind {
    margin: 0;
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    letter-spacing: var(--track-wide);
    text-transform: uppercase;
    color: var(--kind-config);
  }

  h2 {
    margin: 0 0 var(--gap-1);
    font-family: var(--font-mono);
    font-size: var(--t-large);
    font-weight: 500;
    color: var(--ink);
  }

  .address {
    margin: 0 0 var(--gap-4);
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    color: var(--ink-faint);
    overflow-wrap: anywhere;
  }

  section {
    margin-bottom: var(--gap-4);
  }

  h3 {
    margin: 0 0 var(--gap-2);
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    letter-spacing: var(--track-wide);
    text-transform: uppercase;
    color: var(--ink-faint);
    font-weight: 500;
  }

  .prose {
    margin: var(--gap-2) 0 0;
    font-size: var(--t-small);
    color: var(--ink-dim);
  }

  .retry {
    margin-top: var(--gap-2);
    font-size: var(--t-small);
    color: var(--behaviour);
    text-decoration: underline;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 1px;
  }

  .census li,
  .neighbours li {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--gap-2);
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-dim);
    padding: 2px 0;
  }

  .n {
    color: var(--ink);
    font-variant-numeric: tabular-nums;
  }

  .neighbours .name {
    color: var(--ink);
  }

  .flows {
    display: flex;
    gap: var(--gap-2);
  }

  /* Direction is the question this panel is for, so the two are not the same
     colour. Out is what this file depends on; in is what depends on it, and
     only one of those is inside the author's control. */
  .out {
    color: var(--kind-trigger);
  }

  .into {
    color: var(--kind-surface);
  }

  /* Two rows, not three columns. The referrers are a list of module names and
     grow with the set — as one column beside the name they took the width and
     squeezed `Identity` into a single character per line. */
  .exported li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: baseline;
    gap: 0 var(--gap-2);
    padding: var(--gap-1) 0;
  }

  .exported button {
    display: flex;
    align-items: baseline;
    gap: var(--gap-2);
    background: none;
    border: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
    min-width: 0;
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink);
  }

  .exported button:hover .name,
  .exported button:focus-visible .name {
    text-decoration: underline;
  }

  .exported .eyebrow {
    font-size: var(--t-micro);
    text-transform: uppercase;
    letter-spacing: var(--track-wide);
    color: var(--ink-faint);
    flex-shrink: 0;
  }

  .exported .name {
    overflow-wrap: anywhere;
  }

  .by {
    /* Its own row, spanning both columns. */
    grid-column: 1 / -1;
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    color: var(--ink-faint);
    overflow-wrap: anywhere;
  }
</style>
