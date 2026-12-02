<script module lang="ts">
  /** How long typing has to pause, in milliseconds, before the server is asked. */
  export const PAUSE = 80;
  /**
   * How long to wait, in milliseconds, before asking again after an answer
   * came back from another version of the spec. About one health poll.
   */
  export const AGAIN = 1000;
</script>

<script lang="ts">
  // Finding a construct without knowing where it lives.
  //
  // The list is keyboard-first: the arrows move, Enter opens, Escape gets out.
  // A reader who has just typed six characters has their hands on the keys, and
  // making them reach for the mouse to take the first result is the sort of
  // thing that makes a tool feel like a form.
  //
  // Two lists, searched in two places. Names, kinds and modules are in the
  // outline the browser holds, so they are searched here, synchronously, and
  // still answer with the server gone. The words written in a construct —
  // prose, clauses, located obligation expressions — are not in the outline
  // any more, so the server searches those and they are listed after, under
  // their own heading, saying where each was found.

  import type { Symbol as Found } from "./api/Symbol";
  import type { Symbols } from "./api/Symbols";
  import type { TextSite } from "./api/TextSite";
  import type { OutlineNode } from "./api/OutlineNode";
  import { ApiError, type InspectClient } from "./client";
  import { search, SHOWN } from "./search";

  interface Props {
    nodes: OutlineNode[];
    onpick: (id: string) => void;
    /** The server, for searching text. Without it only names are searched. */
    client?: Pick<InspectClient, "symbols">;
    /** The digest of the outline on screen; an answer at another is dropped. */
    digest?: string | null;
    /** An answer came back from another version of the spec. */
    onstale?: () => void;
  }

  const { nodes, onpick, client, digest = null, onstale }: Props = $props();

  type TextState =
    | { kind: "idle" }
    | { kind: "searching" }
    | { kind: "found"; answer: Symbols }
    | { kind: "unreachable" }
    | { kind: "failed"; message: string };

  let query = $state("");
  let active = $state(0);
  let field = $state<HTMLInputElement | null>(null);
  let text = $state.raw<TextState>({ kind: "idle" });
  /**
   * Bumped to ask again after a stale answer. The digest alone cannot be
   * relied on to do it: a spec saved and then reverted reloads to the digest
   * already on screen, the prop does not change, and the search would wait
   * forever on an answer nobody is asking for.
   */
  let asks = $state(0);

  const matches = $derived(search(nodes, query));
  const shown = $derived(matches.slice(0, SHOWN));
  const textShown: Found[] = $derived(text.kind === "found" ? text.answer.symbols : []);
  /** Every row on offer, names first, for the arrows and Enter. */
  const rows: string[] = $derived([
    ...shown.map((match) => match.node.id),
    ...textShown.map((symbol) => symbol.id),
  ]);

  // A new query is a new list, so the highlight goes back to the top rather
  // than staying on whichever row happens to be in that position now.
  $effect(() => {
    void query;
    active = 0;
  });

  // Ask the server for text matches once typing pauses. The previous request
  // is aborted, and an answer is kept only if it is for the query in the box
  // now and the outline on screen now — the same rule a construct's detail
  // follows, checked when the answer arrives rather than when it was asked.
  $effect(() => {
    const asked = query.trim();
    const at = digest;
    void asks;
    if (!client || asked === "" || at === null) {
      text = { kind: "idle" };
      return;
    }
    text = { kind: "searching" };
    const controller = new AbortController();
    let again = 0;
    const timer = setTimeout(() => {
      client
        .symbols(asked, { scope: "text", limit: SHOWN }, controller.signal)
        .then((answer) => {
          if (controller.signal.aborted || answer.query !== query.trim()) {
            return;
          }
          if (answer.digest !== digest) {
            // Searched in another version of the spec. Its ids may not be on
            // this canvas; the poll fetches the new outline, and a new digest
            // asks again. If none comes — the server went back to the version
            // on screen — this asks again on its own.
            onstale?.();
            again = window.setTimeout(() => (asks += 1), AGAIN);
            return;
          }
          text = { kind: "found", answer };
        })
        .catch((error: unknown) => {
          if (controller.signal.aborted) {
            return;
          }
          text =
            error instanceof ApiError && error.status === 0
              ? { kind: "unreachable" }
              : {
                  kind: "failed",
                  message: error instanceof Error ? error.message : String(error),
                };
        });
    }, PAUSE);
    return () => {
      clearTimeout(timer);
      clearTimeout(again);
      controller.abort();
    };
  });

  /** Where a match was found, in words. */
  const SITES: Record<TextSite, string> = {
    note: "in the note",
    guidance: "in guidance",
    clause: "in a clause",
    condition: "in a condition",
    field: "in a field",
    surface: "in what the surface shows",
    invariant: "in the invariant",
    value: "in a value",
    parameter: "in a parameter",
    obligation: "in an obligation",
  };

  function pick(index: number) {
    const id = rows[index];
    if (id !== undefined) {
      onpick(id);
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      query = "";
      field?.blur();
      return;
    }
    if (rows.length === 0) {
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      active = (active + step + rows.length) % rows.length;
      return;
    }
    if (event.key === "Enter") {
      event.preventDefault();
      pick(active);
    }
  }
</script>

<svelte:window
  onkeydown={(event) => {
    // `/` is the search key everywhere a page is mostly reading, and this page
    // is mostly reading. Not while something else already has the keys.
    const target = event.target as HTMLElement | null;
    const typing = target?.tagName === "INPUT" || target?.tagName === "SELECT";
    if (event.key === "/" && !typing && !event.metaKey && !event.ctrlKey) {
      event.preventDefault();
      field?.focus();
    }
  }}
/>

<section class="find">
  <h2><label for="find-construct">Find</label></h2>
  <input
    id="find-construct"
    type="search"
    bind:this={field}
    bind:value={query}
    placeholder={client ? "a name, or words written in it" : "name, kind or module"}
    autocomplete="off"
    spellcheck="false"
    {onkeydown}
  />

  {#if query.trim().length > 0}
    {#if shown.length === 0}
      <p class="prose caveat">
        Nothing in this spec set is called that.
        {#if !client}Search matches a construct's name, its kind, or the module it is in.{/if}
      </p>
    {:else}
      <ul class="results">
        {#each shown as match, index (match.node.id)}
          <li>
            <button
              type="button"
              class:active={index === active}
              onmouseenter={() => (active = index)}
              onclick={() => pick(index)}
            >
              <span class="found">{match.node.name}</span>
              <span class="where">{match.node.kind} · {match.node.module}</span>
            </button>
          </li>
        {/each}
      </ul>
      {#if matches.length > shown.length}
        <p class="address more">
          {shown.length} of {matches.length} — keep typing to narrow it
        </p>
      {/if}
    {/if}

    {#if text.kind === "searching"}
      <p class="prose caveat" aria-busy="true">Searching the words written in it…</p>
    {:else if text.kind === "found" && textShown.length > 0}
      <h3 class="in-text">Found in text</h3>
      <ul class="results text">
        {#each textShown as symbol, index (symbol.id)}
          {@const row = shown.length + index}
          <li>
            <button
              type="button"
              class:active={row === active}
              onmouseenter={() => (active = row)}
              onclick={() => pick(row)}
            >
              <span class="found">{symbol.name}</span>
              <span class="where">{symbol.kind} · {symbol.container}</span>
              {#if symbol.matched.on === "text"}
                <span class="excerpt"
                  ><span class="site">{SITES[symbol.matched.site]}:</span>
                  {#if symbol.matched.excerpt}{symbol.matched.excerpt.clipped_before
                      ? "…"
                      : ""}{symbol.matched.excerpt.before}<mark>{symbol.matched.excerpt.hit}</mark
                    >{symbol.matched.excerpt.after}{symbol.matched.excerpt.clipped_after
                      ? "…"
                      : ""}{/if}</span
                >
              {/if}
            </button>
          </li>
        {/each}
      </ul>
      {#if text.answer.total > textShown.length}
        <p class="address more">
          {text.answer.total - textShown.length} more found in text — keep typing to narrow it
        </p>
      {/if}
    {:else if text.kind === "found" && shown.length === 0}
      <!-- Where it looked, not "the words do not say that": some of what the
           author wrote (a trigger's parameters, a comment inside a clause) is
           not searched, and a flat no would be contradicted by the screen. -->
      <p class="prose caveat">
        Nor does any note, clause, condition, field, surface, invariant, enum value, config parameter
        or located obligation in it.
      </p>
    {:else if text.kind === "unreachable"}
      <p class="prose caveat">
        Names only; searching the words written in the spec needs allium-inspect running.
      </p>
    {:else if text.kind === "failed"}
      <p class="prose caveat">Could not search the words written in the spec: {text.message}</p>
    {/if}
  {/if}
</section>

<style>
  input {
    width: 100%;
    margin-top: var(--gap-1);
    padding: 3px var(--gap-2);
    font: inherit;
    font-size: var(--t-small);
    color: var(--ink);
    background: var(--ground-input);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  input:focus-visible {
    outline: 1px solid var(--behaviour);
    outline-offset: 1px;
  }
  input::placeholder {
    color: var(--ink-faint);
  }

  .results {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0;
  }

  .results button {
    display: block;
    width: 100%;
    text-align: left;
    padding: 2px var(--gap-2);
    border-radius: var(--radius);
    border-left: 2px solid transparent;
  }
  .results button.active {
    background: var(--ground-raised);
    border-left-color: var(--behaviour);
  }

  .found {
    display: block;
    font-size: var(--t-small);
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  /* Two constructs can share a name across modules, so where it lives is part
   * of which one this is rather than decoration. */
  .where {
    display: block;
    font-size: var(--t-micro);
    color: var(--ink-faint);
  }

  .more {
    margin: var(--gap-1) 0 0;
  }

  /* Dim rather than faint, here and on `.site`: at this size faint ink is
   * under 3:1 on the raised ground in the dark theme, and these say why a
   * result is listed at all. */
  .in-text {
    margin: var(--gap-2) 0 0;
    font-size: var(--t-micro);
    font-weight: normal;
    color: var(--ink-dim);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  /* The author's words around the match, so the reader can tell why a rule
   * whose name says nothing of the query is listed at all. */
  .excerpt {
    display: block;
    font-size: var(--t-micro);
    color: var(--ink-dim);
    overflow-wrap: anywhere;
  }
  .excerpt .site {
    font-style: italic;
  }
  .excerpt mark {
    background: none;
    color: var(--ink);
    font-weight: 600;
  }
</style>
