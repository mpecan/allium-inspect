<script lang="ts">
  import { onDestroy, untrack } from "svelte";

  import type { Severity } from "./lib/api/Severity";
  import { affordable } from "./lib/graph/budget";
  import Canvas from "./lib/graph/Canvas.svelte";
  import { browserEngine } from "./lib/graph/elk";
  import Focus from "./lib/graph/Focus.svelte";
  import Refusal from "./lib/graph/Refusal.svelte";
  import {
    carriesAChain,
    isMeaningful,
    chain,
    neighbourhood,
    origins,
    type Trace,
  } from "./lib/graph/trace";
  import { reportOn } from "./lib/graph/modules";
  import { inView, isModuleNode, ownerOf, project } from "./lib/graph/views";
  import Inspector from "./lib/panels/Inspector.svelte";
  import ModulePanel from "./lib/panels/ModulePanel.svelte";
  import SourceStrip from "./lib/panels/SourceStrip.svelte";
  import Rail from "./lib/Rail.svelte";
  import Reports from "./lib/Reports.svelte";
  import Journeys from "./lib/journeys/Journeys.svelte";
  import Simulator from "./lib/sim/Simulator.svelte";
  import {
    ApiError,
    InspectClient,
    type JourneyReport,
    type ModuleSource,
    type Mode,
    type Outline,
    StaleAnswer,
    type ViewKind,
  } from "./lib/client";
  import {
    DetailCache,
    refused,
    settle,
    settleModule,
    type Answer,
    type DetailState,
    type ModuleAnswer,
    type ModuleState,
  } from "./lib/detail";
  import type { Span } from "./lib/api/Span";
  import { move, standing, type Trouble } from "./lib/reload";
  import { stillAsked, type AskedSpan } from "./lib/panels/source";
  import { isPublished, publishedFetcher, shippedEngine } from "./lib/published";
  import {
    fieldLinks,
    positionOf,
    reportedAgainst,
    unattributed,
    worstByNode,
  } from "./lib/spec";

  // A page written by `--export` has no server; the same client then reads the
  // files beside it and asks the engine for what they cannot hold.
  const client = isPublished()
    ? new InspectClient(publishedFetcher(document.baseURI, shippedEngine(document.baseURI)))
    : new InspectClient();

  /** How often to ask the server whether anything changed, in milliseconds. */
  const EVERY = 1000;

  /**
   * The outline the canvas is drawn from. A construct's full detail is not in
   * it; that is asked for per module on selection, through `cache`.
   */
  let graph = $state.raw<Outline | null>(null);
  let failure = $state<string | null>(null);
  let mode = $state<Mode>("domain");
  // The last graph view chosen, so leaving the simulator returns you to it.
  let view = $state<ViewKind>("domain");
  let selectedId = $state<string | null>(null);
  /** Whether the canvas rings each file. Experimental; off by default. */
  let grouped = $state(false);
  /**
   * The heaviest each view has been drawn after the reader said to draw it
   * anyway. Here rather than in the canvas, which is dropped whenever the
   * simulator or the journeys are open: a consent should outlive a detour.
   */
  let allowed = $state.raw<Map<ViewKind, number>>(new Map());
  /**
   * The canvas's layout engine, a worker kept for the life of the page rather
   * than started again each time the canvas remounts. See `graph/engine.ts`.
   */
  const engine = browserEngine();
  onDestroy(() => engine.dispose());
  let hidden = $state.raw<Set<string>>(new Set());
  let traceMode = $state<"off" | "forward" | "backward" | "near">("off");
  let sourceOpen = $state(false);
  /**
   * A span the reader asked to see in place of the declaration — an
   * obligation's expression. See `stillAsked` for when it stops applying.
   */
  let spanAsked = $state.raw<AskedSpan | null>(null);
  // The construct the reader double-clicked, shown on its own. Null is the
  // ordinary state: the canvas behind it never moves.
  let focused = $state<string | null>(null);
  let reportsOpen = $state(false);
  /**
   * What the canvas should frame next.
   *
   * `ids: null` means everything drawn. The counter is what makes asking twice
   * work: framing the same set again is a thing a reader does — click the same
   * trace button after panning away — and identity alone would not notice.
   */
  let frame = $state.raw<{ ids: string[] | null; nth: number } | null>(null);
  let framings = 0;

  function frameOn(ids: string[] | null) {
    framings += 1;
    frame = { ids, nth: framings };
  }
  let sources = $state.raw<Map<string, ModuleSource>>(new Map());

  /**
   * The journey report, refetched with the graph.
   *
   * A journey's verdicts are facts about a particular version of the spec, so a
   * report that survived a reload would be the most confident kind of wrong.
   */
  let report = $state.raw<JourneyReport | null>(null);
  let reportFailure = $state.raw<string | null>(null);

  /** Set by a refused answer: the next poll compares digests and may load. */
  let reloadWanted = false;
  /** Wake the poll now. Replaced by the poll's effect while it runs. */
  let wake: () => void = () => {};

  /** What the last poll said about the spec, for the banner. */
  let trouble = $state.raw<Trouble | null>(null);
  /** The revision the graph on screen came from. */
  let shown: number | null = null;

  /** Fetch the outline, and remember which revision it is. */
  async function load(revision: number, signal: AbortSignal) {
    try {
      graph = await client.outline(signal);
      shown = revision;
      void loadJourneys(signal);
      failure = null;
      // Source is fetched per module on demand and cached; a new revision makes
      // every cached file a file that may no longer say that.
      sources = new Map();
    } catch (error: unknown) {
      if (error instanceof DOMException && error.name === "AbortError") {
        return;
      }
      failure =
        error instanceof ApiError ? error.message : "Could not load the specification.";
    }
  }

  /** Fetch the journey report, which is allowed to fail on its own. */
  async function loadJourneys(signal: AbortSignal) {
    try {
      report = await client.journeys(signal);
      reportFailure = null;
    } catch (error: unknown) {
      if (error instanceof DOMException && error.name === "AbortError") {
        return;
      }
      // Deliberately not `failure`. The graph is fine and every other view
      // works; only this one has nothing to show.
      reportFailure = "Could not load the journeys.";
    }
  }

  /**
   * Ask once a second whether the answer has changed.
   *
   * See `lib/reload.ts` for why this is a poll. The first answer loads the
   * graph; every one after it only does so when the revision has moved.
   */
  $effect(() => {
    const controller = new AbortController();
    let timer = 0;
    let asking = false;

    const ask = async () => {
      asking = true;
      try {
        const health = await client.health(controller.signal);
        const state = standing(shown, health);
        trouble = state.trouble;
        const wanted = reloadWanted;
        reloadWanted = false;
        const next = move(state, graph?.digest ?? null, health, wanted);
        if (next.load) {
          await load(state.revision, controller.signal);
        }
        if (next.refresh) {
          // The spec on screen is still the spec: keep it, and every detail
          // and source read from it. Only the journeys may have changed.
          shown = state.revision;
          void loadJourneys(controller.signal);
        }
        if (next.retry) {
          // Refused, and yet the server is at the version on screen: it was
          // re-read and came back to the same text. Ask again.
          retries += 1;
          moduleRetries += 1;
        }
      } catch (error: unknown) {
        if (error instanceof DOMException && error.name === "AbortError") {
          return;
        }
        // The server has gone away — stopped, or the machine slept. The graph
        // on screen is still worth reading, so this says so and keeps asking.
        trouble = {
          headline: "Lost the server.",
          detail: "It may have stopped. This is the last graph it sent.",
          showingOlder: true,
        };
      }
      asking = false;
      if (!controller.signal.aborted) {
        timer = window.setTimeout(() => void ask(), EVERY);
      }
    };
    void ask();

    // An answer was refused as belonging to another version. The poll is the
    // only thing that loads, so it is woken rather than bypassed; one already
    // in flight sees the flag when it is done.
    wake = () => {
      reloadWanted = true;
      if (!asking) {
        clearTimeout(timer);
        void ask();
      }
    };

    return () => {
      controller.abort();
      clearTimeout(timer);
      wake = () => {};
    };
  });

  const nodes = $derived(graph?.nodes ?? []);
  const edges = $derived(graph?.edges ?? []);
  const modules = $derived(graph?.modules ?? []);

  const visible = $derived(project(view, nodes, edges, hidden));
  const visibleNodes = $derived(visible.nodes);
  const visibleEdges = $derived(visible.edges);

  /** Whether the view may be drawn without asking. See `graph/budget.ts`. */
  const heft = $derived(visibleNodes.length + visibleEdges.length);
  const drawing = $derived(affordable(heft, allowed.get(view) ?? 0));

  const severities = $derived<Map<string, Severity>>(
    graph ? worstByNode(graph) : new Map(),
  );

  const selected = $derived(nodes.find((node) => node.id === selectedId) ?? null);

  /**
   * The file behind a selected module box, if that is what was selected.
   *
   * A module node is synthesised for the canvas and is not in the graph, so
   * `selected` above cannot find it — which is why picking one used to say
   * "nothing selected" about a box the reader had just clicked.
   */
  const selectedModuleReport = $derived.by(() => {
    if (selectedId === null || !isModuleNode(selectedId) || graph === null) {
      return null;
    }
    const name = selectedId.slice(0, -"::module".length);
    return graph.modules.some((module) => module.name === name)
      ? reportOn(name, graph.nodes, graph.edges)
      : null;
  });

  const trace = $derived.by<Trace | null>(() => {
    if (!selectedId || traceMode === "off") {
      return null;
    }
    const walked =
      traceMode === "forward"
        ? chain(visibleEdges, selectedId)
        : traceMode === "backward"
          ? origins(visibleEdges, selectedId)
          : neighbourhood(visibleEdges, selectedId);

    // A trace of one node is the selection itself. Dimming three hundred boxes
    // to highlight the one already highlighted tells the reader nothing and
    // costs them the context — so the canvas stays as it was and the rail says
    // there was nothing to follow.
    return isMeaningful(walked) ? walked : null;
  });

  /**
   * Whether this view holds a chain at all.
   *
   * Asked of the edges actually on screen rather than of the view's name, so a
   * spec set with no rules in it answers the same way the domain view does —
   * and neither can drift from `views.ts` deciding what a view draws.
   */
  const chainable = $derived(carriesAChain(visibleEdges));

  const traceIsEmpty = $derived(
    selectedId !== null && traceMode !== "off" && trace === null,
  );

  /**
   * Everything the reader has not switched off.
   *
   * The pop-up asks about a construct rather than about the current view, so it
   * gets the whole spec set less the hidden modules — a module checkbox is a
   * deliberate "not this", and a view is only a way of looking.
   */
  const present = $derived(nodes.filter((node) => !hidden.has(node.module)));
  const between = $derived.by(() => {
    const shown = new Set(present.map((node) => node.id));
    return edges.filter((edge) => shown.has(edge.from) && shown.has(edge.to));
  });

  /** What no construct carries, and therefore has nowhere else to be read. */
  const loose = $derived(unattributed(graph?.diagnostics ?? []));
  const findings = $derived(graph?.findings ?? []);

  /**
   * The highlighted set, as a value rather than an object identity.
   *
   * `trace` is rebuilt whenever anything it reads changes, so comparing the
   * objects would re-frame the canvas on every render. What matters is which
   * constructs are lit.
   */
  const highlighted = $derived(trace ? [...trace.nodes].sort().join("\u0000") : "");
  let wasHighlighting = false;

  /**
   * Frame what a highlight reached, and frame everything again when it lifts.
   *
   * Lighting twelve of three hundred constructs says where they are and not
   * what they are: at the scale the three hundred need, the answer is twelve
   * slightly brighter specks. Ordinary selection does not move the picture —
   * only asking a question about it does.
   */
  $effect(() => {
    const lit = highlighted;
    untrack(() => {
      if (lit !== "") {
        wasHighlighting = true;
        frameOn(lit.split("\u0000"));
      } else if (wasHighlighting) {
        wasHighlighting = false;
        frameOn(null);
      }
    });
  });

  /** Where the selected construct's fields point, and what writes them. */
  const links = $derived(fieldLinks(edges, selected));

  const focusedNode = $derived(
    focused === null ? null : (nodes.find((node) => node.id === focused) ?? null),
  );

  const selectedModule = $derived(
    selected ? modules.find((module) => module.name === selected.module) : undefined,
  );
  const selectedSource = $derived(
    selected ? (sources.get(selected.module)?.text ?? "") : "",
  );
  /** What the source strip shows: an asked-for span, or the declaration. */
  const strip = $derived.by(() => {
    const wanted = stillAsked(spanAsked, selectedId, graph?.digest ?? null);
    const module = wanted?.module ?? selected?.module ?? null;
    return {
      module,
      path: modules.find((candidate) => candidate.name === module)?.path ?? "no selection",
      text: module === null ? "" : (sources.get(module)?.text ?? ""),
      span: wanted ? wanted.span : (selected?.span ?? null),
    };
  });

  /** Show `span` of `module` in the source strip, for the current selection. */
  function showSpan(module: string, span: Span) {
    spanAsked = { for: selectedId, digest: graph?.digest ?? null, module, span };
  }
  const selectedPosition = $derived(
    selected && selectedSource ? positionOf(selectedSource, selected.span) : null,
  );

  // Source is fetched per module, on demand and once. Sending every spec file
  // with the graph would multiply the payload for text the reader may never
  // open, and re-fetching on every selection would flicker the strip.
  //
  // Asked for at the outline's digest, and kept only if the outline on screen
  // is still that one when it arrives: a reload in between empties `sources`,
  // and old text written into the new map would highlight a span of one file
  // in the text of another version of it.
  $effect(() => {
    const module = strip.module;
    const digest = graph?.digest;
    if (!module || !digest || sources.has(module)) {
      return;
    }
    void client
      .source(module, digest)
      .then((loaded) => {
        // The server answers 200 only at the digest asked for (a 409
        // otherwise, caught below), so the outline on screen moving is the
        // one thing left to check.
        if (graph?.digest !== digest) {
          return;
        }
        sources = new Map(sources).set(module, loaded);
      })
      .catch((error: unknown) => {
        if (error instanceof StaleAnswer && graph?.digest === digest) {
          wake();
        }
        /* Otherwise the strip falls back to showing nothing; the graph is still usable. */
      });
  });

  /**
   * One outline's module details. A new outline is a new cache, so nothing
   * read from the previous version can be served from it.
   */
  const cache = $derived(
    graph ? new DetailCache(graph.digest, (module, digest) => client.detail(module, digest)) : null,
  );
  /** Bumped to ask for the selected construct's detail again. */
  let retries = $state(0);
  /** Refusals in a row; see `refused` in `lib/detail.ts`. */
  let refusals = 0;
  let detailState = $state.raw<DetailState>({ kind: "idle" });

  /** Apply what came back for a selection, judged as it arrives. */
  function answered(answer: Answer, module: string, qualified: string) {
    const outcome = settle({ digest: graph?.digest ?? null, selected: selectedId }, answer, qualified);
    if (outcome === null) {
      return;
    }
    if (outcome.reloadWanted) {
      cache?.evict(module);
      refusals += 1;
      const next = refused(refusals);
      detailState = next.state;
      if (next.reload) {
        wake();
      }
      return;
    }
    if (outcome.state.kind === "ready") {
      refusals = 0;
    }
    detailState = outcome.state;
  }

  // The selected construct's detail: at once when its module has already
  // been read, and otherwise "reading" until the answer is in.
  $effect(() => {
    const node = selected;
    const reading = cache;
    void retries;
    if (!node || !reading) {
      detailState = { kind: "idle" };
      return;
    }
    const asked = reading.digest;
    const ready = reading.peek(node.module);
    if (ready) {
      untrack(() => answered({ id: node.id, asked, detail: ready }, node.module, node.qualified));
      return;
    }
    detailState = { kind: "loading" };
    void reading.get(node.module).then(
      (detail) => answered({ id: node.id, asked, detail }, node.module, node.qualified),
      (error: unknown) => answered({ id: node.id, asked, error }, node.module, node.qualified),
    );
  });

  // A module box's detail, for the obligations that name none of its
  // constructs. The same cache and the same arrival rules as a construct's.
  let moduleRetries = $state(0);
  let moduleState = $state.raw<ModuleState>({ kind: "idle" });
  const reportedModule = $derived(selectedModuleReport?.module ?? null);

  function moduleAnswered(answer: ModuleAnswer) {
    const outcome = settleModule(
      { digest: graph?.digest ?? null, module: reportedModule },
      answer,
    );
    if (outcome === null) {
      return;
    }
    if (outcome.reloadWanted) {
      cache?.evict(answer.module);
      refusals += 1;
      const next = refused(refusals);
      moduleState = next.state.kind === "failed" ? next.state : { kind: "stale" };
      if (next.reload) {
        wake();
      }
      return;
    }
    if (outcome.state.kind === "ready") {
      refusals = 0;
    }
    moduleState = outcome.state;
  }

  $effect(() => {
    const module = reportedModule;
    const reading = cache;
    void moduleRetries;
    if (module === null || !reading) {
      moduleState = { kind: "idle" };
      return;
    }
    const asked = reading.digest;
    const ready = reading.peek(module);
    if (ready) {
      untrack(() => moduleAnswered({ module, asked, detail: ready }));
      return;
    }
    moduleState = { kind: "loading" };
    void reading.get(module).then(
      (detail) => moduleAnswered({ module, asked, detail }),
      (error: unknown) => moduleAnswered({ module, asked, error }),
    );
  });

  function toggleModule(name: string) {
    const next = new Set(hidden);
    if (next.has(name)) {
      next.delete(name);
    } else {
      next.add(name);
    }
    hidden = next;
  }

  /** Switch mode, remembering it as the view when it is one. */
  function choose(next: Mode) {
    mode = next;
    if (next !== "simulate" && next !== "journeys") {
      view = next;
    }
  }

  function select(id: string | null) {
    // A state pill on the lifecycle canvas stands for its entity: the state is
    // a value inside a transition list, not a construct with source of its own.
    selectedId = id === null ? null : ownerOf(id);
    if (id === null) {
      traceMode = "off";
    }
  }

  /** The views a graph node could be drawn in, in the order the rail lists them. */
  const VIEWS: ViewKind[] = ["domain", "flow", "lifecycle", "chain"];

  /**
   * Show `id`, wherever it is.
   *
   * A search result can name a construct in a hidden module, or one this view
   * does not draw, or one laid out well off the screen. Selecting it and
   * leaving all three in the way would look like nothing happened, so each is
   * cleared in turn before the canvas is asked to move to it.
   */
  function find(id: string) {
    const node = nodes.find((candidate) => candidate.id === id);
    if (!node) {
      return;
    }
    if (hidden.has(node.module)) {
      const next = new Set(hidden);
      next.delete(node.module);
      hidden = next;
    }
    if (mode === "simulate" || !inView(node, view)) {
      const home = VIEWS.find((candidate) => inView(node, candidate));
      if (home) {
        choose(home);
      }
    }
    select(id);
    frameOn([id]);
  }

  /**
   * Show the construct a finding names.
   *
   * The analyser reports names, not ids, and two modules can both declare a
   * `Device` — so the finding's own module breaks the tie before falling back
   * to whichever one there is. It goes through `find` rather than selecting
   * directly, because a construct in a switched-off module or in a view that
   * does not draw its kind would otherwise be selected invisibly.
   */
  function selectByName(name: string, module?: string) {
    const candidates = nodes.filter((node) => node.name === name);
    const match = candidates.find((node) => node.module === module) ?? candidates[0];
    if (match) {
      find(match.id);
    }
  }
</script>

<div class="shell" class:troubled={trouble !== null}>
  {#if trouble}
    <!-- Across the top, above everything, because it is a statement about
         whether the rest of the screen can be believed. -->
    <p class="trouble" class:older={trouble.showingOlder} role="status">
      <strong>{trouble.headline}</strong>
      {#if trouble.detail}<span class="detail">{trouble.detail}</span>{/if}
    </p>
  {/if}

  <Rail
    {mode}
    {modules}
    {hidden}
    {traceMode}
    hasSelection={selectedId !== null}
    reports={findings.length + loose.length}
    version={graph?.allium_version ?? ""}
    onmode={choose}
    onmodule={toggleModule}
    onmodules={(shown) => {
      hidden = shown ? new Set() : new Set(modules.map((module) => module.name));
    }}
    {grouped}
    ongrouping={() => (grouped = !grouped)}
    ontrace={(mode) => (traceMode = mode)}
    {traceIsEmpty}
    {chainable}
    {nodes}
    {client}
    digest={graph?.digest ?? null}
    onstale={() => wake()}
    onfind={find}
    onreports={() => (reportsOpen = true)}
  />

  {#if reportsOpen}
    <Reports
      {findings}
      {loose}
      onselect={(name, module) => {
        reportsOpen = false;
        selectByName(name, module);
      }}
      onclose={() => (reportsOpen = false)}
    />
  {/if}

  {#if mode === "journeys"}
    <div class="stage">
      <Journeys
        {report}
        failure={reportFailure}
        {nodes}
        {edges}
        {severities}
        onshow={(id) => {
          // Back to the graph view last read, then wherever the construct is.
          choose(view);
          find(id);
        }}
      />
    </div>
  {:else if mode === "simulate"}
    <div class="stage">
      <Simulator {client} {hidden} />
    </div>
  {:else}
  <main>
    {#if failure}
      <div class="failure">
        <p class="eyebrow">Not connected</p>
        <p class="prose">{failure}</p>
      </div>
    {:else if !graph}
      <div class="failure">
        <p class="eyebrow">Reading the specification</p>
        <p class="prose">Running allium over the spec set.</p>
      </div>
    {:else if !drawing}
      <Refusal
        nodes={visibleNodes.length}
        edges={visibleEdges.length}
        modules={new Set(visibleNodes.map((node) => node.module)).size}
        onoverview={view === "modules" ? undefined : () => choose("modules")}
        ondraw={() => {
          allowed = new Map(allowed).set(view, heft);
        }}
      />
    {:else}
      <Canvas
        {engine}
        {view}
        {grouped}
        nodes={visibleNodes}
        edges={visibleEdges}
        {severities}
        selected={selectedId}
        {frame}
        {trace}
        onselect={select}
        onopen={(id) => {
          select(id);
          focused = id;
        }}
      />

      {#if focusedNode}
        <Focus
          node={focusedNode}
          nodes={present}
          edges={between}
          {severities}
          onselect={select}
          onopen={(id) => {
            select(id);
            focused = id;
          }}
          onclose={() => (focused = null)}
        />
      {/if}
    {/if}

    <SourceStrip
      path={strip.path}
      text={strip.text}
      span={strip.span}
      open={sourceOpen}
      ontoggle={() => (sourceOpen = !sourceOpen)}
    />
  </main>
  {/if}

  {#if mode !== "simulate" && mode !== "journeys" && selectedModuleReport !== null}
  <ModulePanel
    report={selectedModuleReport}
    path={graph?.modules.find((module) => module.name === selectedModuleReport.module)?.path ?? ""}
    onselect={find}
    detail={moduleState}
    onretry={() => {
      cache?.evict(selectedModuleReport.module);
      refusals = 0;
      moduleRetries += 1;
    }}
    onspan={(span) => showSpan(selectedModuleReport.module, span)}
  />
  {:else if mode !== "simulate" && mode !== "journeys"}
  <Inspector
    node={selected}
    detail={detailState}
    onretry={() => {
      if (selected) {
        cache?.evict(selected.module);
      }
      refusals = 0;
      retries += 1;
    }}
    position={selectedPosition}
    modulePath={selectedModule?.path ?? ""}
    {links}
    nameOf={(id) => nodes.find((node) => node.id === id)?.name ?? id}
    onselect={find}
    onselectByName={selectByName}
    diagnostics={reportedAgainst(graph?.diagnostics ?? [], selected)}
    findings={graph?.findings.filter(
      (finding) =>
        selected !== null &&
        (finding.entities.includes(selected.name) ||
          finding.rules.includes(selected.name)),
    ) ?? []}
    onspan={(span) => {
      if (selected) {
        showSpan(selected.module, span);
      }
    }}
  />
  {/if}
</div>

<style>
  /* A statement about whether the rest of the screen can be believed, so it is
   * above the rest of the screen rather than beside it. Two colours, because
   * the two failures ask different things of the reader: amber for a spec that
   * has errors and is still being drawn honestly, red for a graph that is from
   * before the edit and describes a file that no longer exists. */
  .trouble {
    grid-column: 1 / -1;
    display: flex;
    align-items: baseline;
    gap: var(--gap-2);
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--t-small);
    color: var(--ink);
    background: var(--verdict-unknown-fill);
    border-bottom: 1px solid var(--verdict-unknown);
  }
  .trouble.older {
    background: color-mix(in srgb, var(--verdict-false) 22%, var(--ground-panel));
    border-bottom-color: var(--verdict-false);
  }
  .trouble .detail {
    color: var(--ink-dim);
  }

  .shell {
    display: grid;
    grid-template-columns: var(--sidebar) minmax(0, 1fr) var(--inspector);
    height: 100%;
  }
  /* The banner takes a row of its own; without it the three columns are the
   * only row and the grid has nowhere to put it. */
  .shell.troubled {
    grid-template-rows: auto minmax(0, 1fr);
  }

  /* The simulator replaces the canvas and the inspector both, so the shell
   * gives it everything but the rail. */
  .shell:has(.stage) {
    grid-template-columns: var(--sidebar) minmax(0, 1fr);
  }

  .stage {
    min-width: 0;
    min-height: 0;
  }

  main {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    min-width: 0;
  }

  .failure {
    display: grid;
    place-content: center;
    text-align: center;
    gap: var(--gap-2);
    padding: var(--gap-6);
  }

  .failure .prose {
    max-width: 44ch;
  }

  @media (max-width: 1100px) {
    .shell {
      grid-template-columns: var(--sidebar) minmax(0, 1fr);
    }
    .shell :global(.inspector) {
      display: none;
    }
  }
</style>
