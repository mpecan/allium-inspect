<script lang="ts">
  // What somebody set out to do, and how much of it this spec already does.
  //
  // The one view that is not derived. Every other view is a projection of what
  // the CLI reported; a journey is written by a person, against the spec, and
  // the panel's whole job is to put the two side by side — the intent on the
  // left, the specification's answer on the right, line by line.
  //
  // Read as a backlog rather than as a test run. A step the spec cannot support
  // is the ordinary state of a journey written before the thing it demands, so
  // nothing here is styled as a failure; the gaps are marked as gaps and the
  // summary counts what holds rather than what does not.

  import type { Edge } from "../api/Edge";
  import type { JourneyReport } from "../api/JourneyReport";
  import type { OutlineNode } from "../api/OutlineNode";
  import type { Severity } from "../api/Severity";
  import type { Walk } from "../api/Walk";
  import type { Verdict as VerdictKind } from "../api/Verdict";
  import Verdict from "../panels/Verdict.svelte";
  import SourceStrip from "../panels/SourceStrip.svelte";
  import { spanOfLine } from "../panels/source";
  import Cast from "./Cast.svelte";
  import Evidence from "./Evidence.svelte";
  import JourneyMap from "./JourneyMap.svelte";
  import JourneyPath from "./JourneyPath.svelte";
  import { usedBy } from "./map";
  import StandsBelow from "./StandsBelow.svelte";
  import { asked, refuses, stepsHeld, useLabel, useVerdict, writtenWrongBelow } from "./below";
  import { MARK, MEANING, beneath, needsAttention, ownNotes, tally, worst } from "./verdicts";
  import {
    WORD,
    at as evidenceAt,
    axes as evidenceAxes,
    type Narrowing,
    undeclaredIn,
    summary as evidenceSummary,
    worthShowing,
  } from "./evidence";

  interface Props {
    report: JourneyReport | null;
    failure: string | null;
    /** The spec's outline, for drawing the route a step took through it. */
    nodes?: OutlineNode[];
    edges?: Edge[];
    severities?: Map<string, Severity>;
    /** Show a construct on the main canvas. */
    onshow?: (id: string) => void;
  }

  const {
    report,
    failure,
    nodes = [],
    edges = [],
    severities = new Map(),
    onshow = () => {},
  }: Props = $props();

  /** Whether the middle shows one journey's steps or every journey on a map. */
  let shape = $state<"steps" | "map">("steps");
  /**
   * The step whose route through the spec is open, if one is — and of which
   * journey, so a re-walk that renames or drops it closes the route rather
   * than showing another journey's step under its number.
   */
  let routeOf = $state<{ journey: string; step: number } | null>(null);

  /**
   * The journeys a reader followed a link from, most recent last: following a
   * use to its setup and back is the ordinary way to read one, and without
   * this the way back is finding the first one in the list again.
   */
  let trail = $state<string[]>([]);

  /**
   * Open a journey's steps, from the map or from a link between journeys —
   * `from` the one the link was on, which is where "back" goes.
   */
  function open(name: string, from: string | null = null) {
    if (from !== null && from !== name) {
      trail = [...trail, from];
    }
    pointed = null;
    chosen = name;
    shape = "steps";
  }

  /**
   * Picked from the list or the map: somewhere new, so there is no way back to
   * offer — one left over would skip whatever was read in between.
   */
  function pick(name: string) {
    trail = [];
    pointed = null;
    chosen = name;
  }

  /** Where "back" goes: the last journey followed from that is still here. */
  const behind = $derived(
    [...trail].reverse().find((name) => walks.some((entry) => entry.walk.name === name)) ?? null,
  );

  function back() {
    // Read once, before the trail changes: `behind` is derived from it, so
    // read again after the slice it is whatever was before this one — null,
    // one link deep — and the journey shown fell back to the first listed.
    const to = behind;
    if (to === null) {
      return;
    }
    trail = trail.slice(0, trail.lastIndexOf(to));
    pointed = null;
    chosen = to;
    shape = "steps";
  }

  /**
   * A line the reader asked to see that is not a step's: the `uses:` line a
   * setup was written on. Cleared by picking a step, which points the strip
   * at that step again.
   */
  let pointed = $state<{ journey: string; line: number } | null>(null);

  function point(journey: string, line: number) {
    pointed = { journey, line };
    sourceOpen = true;
  }

  /** Every walk in the report, with the file it came from. */
  const walks = $derived(
    (report?.files ?? []).flatMap((file) =>
      file.walks.map((walk) => ({ walk, file: file.name, path: file.path, text: file.text })),
    ),
  );

  const broken = $derived((report?.files ?? []).filter((file) => file.error !== null));

  let chosen = $state<string | null>(null);
  const current = $derived(
    walks.find((entry) => entry.walk.name === chosen) ?? walks[0] ?? null,
  );

  /**
   * Which step the cast panel is reading, by number rather than index.
   *
   * Null means the end, which is the right default: a reader arrives asking
   * whether the journey worked, and only then asks where it stopped working.
   * Held by number so that switching journeys does not silently point at a
   * different step of a different walk.
   */
  let at = $state<{ journey: string; step: number } | null>(null);
  const stepIndex = $derived.by(() => {
    const steps = current?.walk.steps ?? [];
    const reading = at;
    if (!current || reading === null || reading.journey !== current.walk.name) {
      return steps.length - 1;
    }
    const found = steps.findIndex((step) => step.number === reading.step);
    return found === -1 ? steps.length - 1 : found;
  });

  /**
   * Where the source strip is looking.
   *
   * The line of the step being read, or the journey's own line when the reader
   * has not picked one. A journey is a document somebody wrote, the same as the
   * spec it is written against, and until now it was the one thing in this tool
   * you could not read — you could see what the spec said about a line without
   * ever seeing the line.
   */
  const sourceSpan = $derived.by(() => {
    if (!current) {
      return null;
    }
    const step = current.walk.steps[stepIndex];
    const line =
      pointed?.journey === current.walk.name
        ? pointed.line
        : at?.journey === current.walk.name && step
          ? step.line
          : current.walk.line;
    return spanOfLine(current.text, line);
  });

  let sourceOpen = $state(false);

  function scrub(journey: string, step: number) {
    pointed = null;
    at = at?.journey === journey && at.step === step ? null : { journey, step };
  }

  /**
   * Which picture is open, by image name.
   *
   * Held here rather than per step so that opening one closes the last: two
   * screenshots at full width, of two different steps, is a page nobody can
   * read against the clauses either of them is under.
   */
  let openFrame = $state<string | null>(null);

  /** Where each step of the current walk stands, and what it was shown by. */
  const standings = $derived(report?.evidence);

  /**
   * The questions the evidence can be narrowed by, and the reader's answers.
   *
   * Per journey. This was across the whole report at first, so the controls
   * would not come and go — but a journey can now *declare* its axes, and a
   * declaration belongs to the journey that made it. A set where one journey
   * cares about `platform` should not offer that control on the ones that do
   * not, and the control appearing is now information rather than noise.
   */
  const axes = $derived(current ? evidenceAxes(standings, current.walk.name) : []);
  const odd = $derived(current ? undeclaredIn(standings, current.walk.name) : []);
  let narrowing = $state<Narrowing>({});

  function narrowTo(key: string, value: string) {
    // An empty value is "either", which is the default: showing both a dark and
    // a light picture of one step is the ordinary reading, and the dropdown is
    // for when a reader wants one of them rather than for choosing at all.
    const { [key]: _dropped, ...rest } = narrowing;
    narrowing = value === "" ? rest : { ...rest, [key]: value };
  }

  const shownHere = $derived(
    current
      ? evidenceSummary(
          standings,
          current.walk.name,
          current.walk.steps.map((step) => step.number),
        )
      : [],
  );

  /** Every verdict in a walk, including the ones outside its steps. */
  function verdictsOf(walk: Walk): VerdictKind[] {
    // The notes count. A cast the spec cannot supply makes every step below it
    // meaningless, and leaving them out of the summary put a tick beside a
    // journey whose people do not exist — the panel showed the fault and the
    // heading above it disagreed.
    //
    //
    // What it stands on is not counted here: a setup that held is not one of
    // this journey's lines, and the faults of one that did not are already
    // here — its notes come up into this walk — so counting its verdict too
    // said one fault twice. `verdictOf` is where the setup counts.
    //
    // What came up from a journey below is counted as seen from on top: a line
    // written wrong in that journey's file leaves this one undecided, and does
    // not tell this journey's author to fix it.
    return [
      ...walk.steps.flatMap((step) => step.outcomes.map((outcome) => outcome.verdict)),
      ...ownNotes(walk.notes, walk.carried).map((note) => note.verdict),
      ...walk.carried.map((note) => beneath(note.verdict)),
    ];
  }

  /**
   * How a journey came out, for the list, the heading and the map: its own
   * lines and what it stands on. A journey whose setup did not hold cannot hold
   * either; leaving that out put a tick under a card saying so.
   */
  function verdictOf(walk: Walk): VerdictKind {
    return worst([...verdictsOf(walk), ...walk.ground.map((ground) => beneath(ground.verdict))]);
  }

  function stepVerdict(step: Walk["steps"][number]): VerdictKind {
    return worst(step.outcomes.map((outcome) => outcome.verdict));
  }

  type Standing = Walk["ground"][number];

  /** Whether a name a use asked for was handed over. */
  function wasHanded(ground: Standing, name: Standing["asked"][number]): boolean {
    return ground.handed.some((handed) => handed.from === name.from && handed.to === name.to);
  }

  /** How a journey standing on another uses it, for the other's Used by list. */
  function howUsed(uses: Standing[]): string {
    return uses
      .map((use) => (use.kept ? "after" : use.asked.length === 0 ? "names nothing" : asked(use)))
      .join(" · ");
  }

  /** What a walk was told, grouped by the use that told it, this journey's own last. */
  function toldBy(walk: Walk): { through: string | null; facts: { fact: Walk["stipulated"][number]; at: number }[] }[] {
    const groups: { through: string | null; facts: { fact: Walk["stipulated"][number]; at: number }[] }[] = [];
    walk.stipulated.forEach((fact, at) => {
      const through = fact.through ?? null;
      let group = groups.find((entry) => entry.through === through);
      if (!group) {
        group = { through, facts: [] };
        groups.push(group);
      }
      group.facts.push({ fact, at });
    });
    // This journey's own last: they run after its uses, and one of them can be
    // over a value a use set, which reads wrong above the use it overrides.
    return groups.sort((a, b) => (a.through === null ? 1 : b.through === null ? -1 : 0));
  }

  /** Past this many, Used by folds the rest behind a button. */
  const FOLD = 5;
  /** The journey whose Used by list is unfolded, so it folds again elsewhere. */
  let unfolded = $state<string | null>(null);

  let list = $state<HTMLElement | null>(null);
  // The list follows the reader: a journey opened from a link or the map is
  // brought into view there, or a long list leaves no sign of where they are.
  $effect(() => {
    const name = current?.walk.name;
    if (!name || !list) {
      return;
    }
    const button = [...list.querySelectorAll<HTMLElement>("[data-journey]")].find(
      (element) => element.dataset["journey"] === name,
    );
    // The list's own scroll, not `scrollIntoView`, which scrolls every
    // scrolling ancestor — the page too — and can move away from what was
    // just opened.
    if (!button) {
      return;
    }
    const box = list.getBoundingClientRect();
    const at = button.getBoundingClientRect();
    if (at.top < box.top) {
      list.scrollTop -= box.top - at.top;
    } else if (at.bottom > box.bottom) {
      list.scrollTop += at.bottom - box.bottom;
    }
  });
</script>

<div class="journeys" class:mapped={shape === "map" && walks.length > 0}>
  <aside class="list" aria-label="Journeys" bind:this={list}>
    <h2>Journeys</h2>
    {#if walks.length === 0}
      <p class="prose empty">
        {#if failure}
          {failure}
        {:else}
          None loaded. Start with <code>--journeys &lt;path&gt;</code> pointing at
          a <code>.journey</code> file or a directory of them, and they are
          re-walked every time a spec changes.
        {/if}
      </p>
    {:else}
      <p class="prose count">
        {report?.holding} of {report?.total} hold end to end.
      </p>
      <ul>
        {#each walks as entry (entry.walk.name)}
          {@const verdict = verdictOf(entry.walk)}
          <li>
            <button
              type="button"
              class:current={current?.walk.name === entry.walk.name}
              aria-current={current?.walk.name === entry.walk.name ? "true" : undefined}
              data-journey={entry.walk.name}
              onclick={() => pick(entry.walk.name)}
            >
              <Verdict kind={MARK[verdict]} label={MEANING[verdict]} />
              <!-- The readable name. The identifier is what everything keys
                   on and is one hover away, because an evidence marker spells
                   it and somebody reading a marker has to find it here. -->
              <span class="name" title={entry.walk.name}>{entry.walk.title}</span>
              <span class="file">{entry.file}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}

    {#if broken.length > 0}
      <div class="broken">
        <h3>Would not parse</h3>
        {#each broken as file (file.path)}
          <p class="prose"><strong>{file.name}</strong><br />{file.error}</p>
        {/each}
      </div>
    {/if}
  </aside>

  <section class="walk" aria-label="What the spec says about this journey">
    {#if walks.length > 0}
      <div class="shape" role="group" aria-label="Show">
        <button
          type="button"
          class:current={shape === "steps"}
          aria-pressed={shape === "steps"}
          onclick={() => (shape = "steps")}
        >
          Steps
        </button>
        <button
          type="button"
          class:current={shape === "map"}
          aria-pressed={shape === "map"}
          onclick={() => (shape = "map")}
        >
          Map
        </button>
      </div>
    {/if}
    {#if shape === "map" && walks.length > 0}
      <div class="map-stage">
        <JourneyMap
          walks={walks.map((entry) => ({
            walk: entry.walk,
            file: entry.file,
            verdict: verdictOf(entry.walk),
          }))}
          current={current?.walk.name ?? null}
          onpick={(name) => {
            pick(name);
            shape = "steps";
          }}
        />
      </div>
    {:else if !current}
      <p class="prose placeholder">
        A journey names the people, the acts and the surfaces the spec already
        declares, and says what should be true afterwards. This view walks each
        one through the same simulator the Simulate view uses, and reports which
        steps the specification supports.
      </p>
    {:else}
      {@const walk = current.walk}
      {@const verdict = verdictOf(walk)}
      {#if behind !== null}
        <button type="button" class="back" onclick={back}>
          ← Back to {walks.find((entry) => entry.walk.name === behind)?.walk.title ?? behind}
        </button>
      {/if}
      <header>
        <div class="title">
          <Verdict kind={MARK[verdict]} label={MEANING[verdict]} />
          <h2 title={walk.name}>{walk.title}</h2>
        </div>
      </header>

      {#if walk.goal.length > 0}
        <p class="prose goal">{walk.goal.join(" ")}</p>
      {/if}

      <ul class="tally">
        {#each tally(verdictsOf(walk)) as entry (entry.verdict)}
          <li>
            <Verdict kind={MARK[entry.verdict]} label={MEANING[entry.verdict]} />
            <span class="count">{entry.count}</span>
            <span class="meaning">{MEANING[entry.verdict]}</span>
          </li>
        {/each}
      </ul>

      <!-- A separate line from the tally above it, and separate on purpose.
           That one says what the *specification* supports; this says whether
           anybody has shown the software doing it. Reading either as the other
           gets the wrong answer in both directions. -->
      {#if shownHere.length > 0 || axes.length > 0}
        <div class="evidence-line">
          <ul class="tally evidence-tally">
            {#each shownHere as entry (entry.standing)}
              <li>
                <span class="count">{entry.count}</span>
                <span class="meaning standing-{entry.standing}">{WORD[entry.standing]}</span>
              </li>
            {/each}
          </ul>

          <!-- One control per question the pictures answer. The keys come from
               what the harness wrote, so this is empty until somebody tags
               something and grows a control the day they do. -->
          {#each axes as axis (axis.key)}
            <label class="axis">
              <span>{axis.key}</span>
              <select
                value={narrowing[axis.key] ?? ""}
                onchange={(event) => narrowTo(axis.key, event.currentTarget.value)}
              >
                <option value="">either</option>
                {#each axis.values as value (value)}
                  <!-- A declared value with nothing behind it is still offered.
                       It is what the journey asked for, and hiding it would
                       leave the demand invisible — the reader picks it and is
                       told plainly that nothing has answered it yet. -->
                  <option {value}>
                    {value}{axis.missing.includes(value) ? " — none yet" : ""}
                  </option>
                {/each}
              </select>
            </label>
          {/each}
        </div>
      {/if}

      <!-- Tags outside what this journey asked to be shown. Usually a typo for
           one of them, and a typo here is a second axis nobody meant rather
           than an error anybody sees. -->
      {#if odd.length > 0}
        <ul class="odd-tags">
          {#each odd as tag (tag.image + tag.key)}
            <li>
              <span class="what">{tag.key_undeclared ? "no such tag" : "no such value"}</span>
              <code>{tag.key}={tag.value}</code>
              <span class="where">{tag.image}</span>
            </li>
          {/each}
        </ul>
      {/if}

      {#if walk.ground.length > 0}
        {@const failing = walk.ground.some((ground) => ground.verdict !== "specified")}
        <!-- Not the spec's to answer for: a ground written wrong is fixed in a
             journey file, and saying it is somewhere the specification does
             not support sends the reader to the wrong file. -->
        {@const wrongly = walk.ground.some((ground) => ground.verdict === "miswritten")}
        <!-- Undecided only because a journey under it is written wrong is the
             same fix one floor down, and no more the spec's to answer for. -->
        {@const wrongBeneath = walk.ground.some(
          (ground) => ground.verdict === "undecided" && writtenWrongBelow(ground),
        )}
        {@const short = walk.ground.some(
          (ground) =>
            ground.verdict !== "specified" &&
            ground.verdict !== "miswritten" &&
            !(ground.verdict === "undecided" && writtenWrongBelow(ground)),
        )}
        {@const refused = walk.ground.some((ground) => ground.refused.length > 0)}
        {@const unsound = failing || refused}
        <!-- Where a ground began matters as much as whether it held: one that
             holds only from the position its `given:` set reads just like one
             the spec supports, unless that is said (#65). -->
        {@const given = walk.ground.filter((ground) => (ground.given?.length ?? 0) > 0).length}
        <!-- Before everything, because everything below is answered in a world
             this journey did not make. A list of lines cannot be given for the
             end state of another journey — it is a world — so what is given is
             the thing that decides whether any of this means anything. -->
        <div class="stipulated ground" class:unsound>
          <h3>Stands on</h3>
          <p class="prose">
            {#if walk.ground.length === 1}
              This journey starts in the world <strong>{walk.ground[0]?.title}</strong>
              left, and never says again what it established.
              {#if wrongly}
                <strong>That one is written wrong</strong>: fix its journey file
                first, because until then this one cannot come out better than it.
              {:else if wrongBeneath}
                <strong>A journey under that one is written wrong</strong>: fix
                its journey file first, because until then this one cannot come
                out better than it.
              {:else if short}
                <strong>That one does not hold</strong>, so this one begins
                somewhere the specification does not fully support — and cannot
                come out better than it.
              {:else if !refused && given > 0}
                <!-- Not "begins somewhere the specification supports": it
                     began where it was put, and the spec says nothing of how
                     the world got there. -->
                That one holds end to end, but from values given to it rather
                than reached, listed under it — so the specification supports
                where this one begins only from those values.
              {:else if !refused}
                That one holds end to end, so this one begins somewhere the
                specification supports.
              {/if}
            {:else}
              This journey starts in the world these journeys left, walked in
              order, and never says again what they established.
              {#if wrongly}
                <strong>One of them is written wrong</strong>: fix its journey
                file first, because until then this one cannot come out better
                than it.
              {:else if wrongBeneath}
                <strong>A journey under one of them is written wrong</strong>:
                fix its journey file first, because until then this one cannot
                come out better than it.
              {:else if short}
                <strong>Not all of them hold</strong>, so this one begins
                somewhere the specification does not fully support — and cannot
                come out better than the worst of them.
              {:else if !refused && given > 0}
                Each holds end to end, but {given === walk.ground.length
                  ? "each from values given to it"
                  : `${given} of them from values given`} rather than reached,
                listed under {given === 1 ? "it" : given === walk.ground.length ? "each" : "those"}
                — so the specification supports where this one begins only from
                those values.
              {:else if !refused}
                Each holds end to end, so this one begins somewhere the
                specification supports.
              {/if}
            {/if}
            {#if refused}
              <strong>A line asking for names was refused</strong>, so this
              journey starts without what that line asked for.
            {/if}
          </p>
          <ul>
            {#each walk.ground as ground, at (`${at}:${ground.journey}`)}
              {@const mark = useVerdict(walk, ground)}
              <li class:unsound={mark !== "specified"}>
                <Verdict kind={MARK[mark]} label={MEANING[mark]} />
                <div class="use">
                  <button
                    type="button"
                    class="journey-link"
                    title="Read {ground.title}"
                    aria-label={useLabel(ground)}
                    onclick={() => open(ground.journey, walk.name)}
                  >
                    <code>{ground.journey}</code>
                  </button>
                  {#if ground.asked.length > 0}
                    <!-- Struck name by name: a line refused for one of two
                         names still handed over the other. -->
                    <span class="handed">
                      with {#each ground.asked as name, index (index)}{#if index > 0}{", "}{/if}<span
                          class:struck={!wasHanded(ground, name)}>{name.from} as {name.to}</span
                        >{/each}
                    </span>
                  {/if}
                  <span class="whereabouts">{stepsHeld(ground)}</span>
                  <button
                    type="button"
                    class="line-link"
                    title="Show this line in the source"
                    onclick={() => point(walk.name, ground.line)}
                  >
                    line {ground.line}
                  </button>
                  {#each ground.refused as why, index (index)}
                    <p class="refusal">{why}</p>
                  {/each}
                  {#if ground.given && ground.given.length > 0}
                    <!-- Folded: the row says whether the ground held; this says
                         where it began, for the reader who asks. -->
                    <details class="started">
                      <summary>
                        started from {ground.given.length} given {ground.given.length === 1 ? "value" : "values"}
                      </summary>
                      <ul>
                        {#each ground.given as line, index (index)}
                          <li>
                            <!-- The colon is the boundary a screen reader
                                 hears; the margin is only the one seen. -->
                            {#if line.through || line.from_the_file}<span class="through"
                                >{#if line.through}through <code>{line.through}</code>{/if}{#if line.through && line.from_the_file}{", "}{/if}{#if line.from_the_file}from the file{/if}:</span
                              >{/if}
                            <code>{line.said}</code>
                          </li>
                        {/each}
                      </ul>
                    </details>
                  {/if}
                  <!-- Where a failure further down happened, not only that the
                       verdict carried up from it (#66). -->
                  <StandsBelow {ground} onopen={(name) => open(name, walk.name)} />
                </div>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      {@const next = usedBy(
        walks.map((entry) => ({ walk: entry.walk, file: entry.file, verdict: verdictOf(entry.walk) })),
        walk.name,
      )}
      {#if next.length > 0}
        <!-- The other direction of `after:` and `uses:`. A journey others stand
             on is a foundation, and whoever changes it should see what rests on
             it — and how each of those came out, or the list says only that a
             change here reaches somewhere. -->
        <div class="stipulated ground continued">
          <h3>Used by · {next.length}</h3>
          <p class="prose">
            These journeys walk this one as their setup, so a change here
            changes them.
          </p>
          <ul>
            {#each unfolded === walk.name ? next : next.slice(0, FOLD) as later (later.walk.name)}
              <li>
                <Verdict kind={MARK[later.verdict]} label={MEANING[later.verdict]} />
                <div class="use">
                  <button
                    type="button"
                    class="journey-link"
                    title="Read {later.walk.title}"
                    onclick={() => open(later.walk.name, walk.name)}
                  >
                    <code>{later.walk.name}</code>
                  </button>
                  <span class="handed">{howUsed(later.uses)}</span>
                </div>
              </li>
            {/each}
          </ul>
          {#if next.length > FOLD}
            <button
              type="button"
              class="more"
              aria-expanded={unfolded === walk.name}
              onclick={() => (unfolded = unfolded === walk.name ? null : walk.name)}
            >
              {unfolded === walk.name ? "Show fewer" : `Show all ${next.length}`}
            </button>
          {/if}
        </div>
      {/if}

      {#if walk.inherited.length > 0}
        <!-- Before the journey's own, because it was there before the journey
             said anything. A step holding on account of a line elsewhere in
             the file is the same passing invisibly, one level out — so the
             whole of what the file laid out is here, without opening it. -->
        <div class="stipulated inherited">
          <h3>Laid out by the file</h3>
          <p class="prose">
            This journey's file sets these up before any of its journeys begin.
            An <em>overridden</em> line was set here and then set again by this
            journey, which is the one worth reading twice.
          </p>
          <ul>
            {#each walk.inherited as line (line.said)}
              <li>
                {#if line.overridden}<span class="overridden">overridden</span>{/if}
                <code>{line.said}</code>
                <span class="whereabouts">line {line.line}</span>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      {#if walk.stipulated.length > 0}
        {@const groups = toldBy(walk)}
        {@const elsewhere = groups.some((group) => group.through !== null)}
        <!-- First, and always. An agent can make any journey pass; it cannot
             make one pass invisibly, and this is where that is enforced. -->
        <div class="stipulated">
          <h3>Told rather than shown</h3>
          <p class="prose">
            {#if elsewhere}
              These were set directly, here or by a journey this one stands on,
              instead of being reached through an act. Everything below stands
              on them.
            {:else}
              The journey set these directly instead of reaching them through an
              act. Everything below stands on them.
            {/if}
          </p>
          {#each groups as group (group.through ?? "")}
            {#if group.through !== null}
              <p class="told-by">Set by <code>{group.through}</code></p>
            {/if}
            <ul>
              {#each group.facts as { fact, at } (`${at}:${fact.said}`)}
                <li>
                  <code>{fact.said}</code>
                  {#if fact.over}<span class="over" title="Set before by {fact.over}, and set again here">over {fact.over}</span>{/if}
                </li>
              {/each}
            </ul>
          {/each}
        </div>
      {/if}

      <!-- Its own lines only: what came up from a journey below was said on
           that journey's lines, which say it where they were written, and the
           row it came up through already says this one stands on it. -->
      {@const loose = ownNotes(walk.notes, walk.carried).filter(
        (note) => !walk.ground.some((ground) => refuses(ground, note)),
      )}
      {#if loose.length > 0}
        <!-- Faults that belong to no step: a cast member the spec cannot
             supply, a `given` that wrote nothing. They sit above the steps
             because they make every step below them meaningless, and a reader
             who stops at the first thing they see has still been told. -->
        <ul class="notes">
          {#each loose as note, at (`${at}:${note.line}:${note.about}`)}
            <li>
              <Verdict kind={MARK[note.verdict]} label={MEANING[note.verdict]} />
              <div class="line-body">
                <code>{note.about}</code>
                {#if note.detail}
                  <p class="detail">{note.detail}</p>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}

      <ol class="steps">
        {#each walk.steps as step, index (step.number)}
          {@const stepMark = stepVerdict(step)}
          {@const shown = evidenceAt(standings, walk.name, step.number)}
          <li class:attention={needsAttention(stepMark)}>
            <!-- Selecting a step points the cast panel at the world that step
                 left behind. It is a scrub rather than a navigation: nothing
                 else on the page moves. -->
            <div class="step-row">
            <button
              type="button"
              class="step-head"
              class:reading={index === stepIndex}
              aria-pressed={index === stepIndex}
              title="Read the cast as it stood after this step"
              onclick={() => scrub(walk.name, step.number)}
            >
              <Verdict kind={MARK[stepMark]} label={MEANING[stepMark]} />
              <span class="number">{step.number}</span>
              <span class="title-text">{step.title}</span>
            </button>
            {#if step.touched.length > 0}
              <button
                type="button"
                class="route"
                title="Draw the route this step took through the spec"
                onclick={() => (routeOf = { journey: walk.name, step: step.number })}
              >
                In the spec
              </button>
            {/if}
            </div>
            <ul class="lines">
              <!-- Keyed by the reason too: one act can fail two checks (a
                   surface and a cast type the spec lacks) on one line. -->
              {#each step.outcomes as outcome (outcome.line + outcome.about + (outcome.detail ?? ""))}
                <li class:quiet={!needsAttention(outcome.verdict)}>
                  <Verdict
                    kind={MARK[outcome.verdict]}
                    label={MEANING[outcome.verdict]}
                  />
                  <div class="line-body">
                    <code>{outcome.about}</code>
                    {#if outcome.detail}
                      <p class="detail">{outcome.detail}</p>
                    {/if}
                  </div>
                </li>
              {/each}
              <!-- What the checker remarked on these lines: worth a look, and
                   no part of the step's mark above. Keyed by the remark too,
                   because one act can set off two remarks about one line. -->
              {#each step.asides as aside (aside.line + aside.about + (aside.detail ?? ""))}
                <li class="quiet aside">
                  <Verdict kind={MARK[aside.verdict]} label={MEANING[aside.verdict]} />
                  <div class="line-body">
                    <code>{aside.about}</code>
                    {#if aside.detail}
                      <p class="detail">{aside.detail}</p>
                    {/if}
                  </div>
                </li>
              {/each}
              <!-- What an answer in this step relied on a convention for: a
                   month taken at thirty days. Decided, so no part of the
                   step's mark — and said, so a computed answer and an assumed
                   one never read alike. -->
              {#each step.assumed as note, at (at)}
                <li class="quiet assumed">
                  <span class="assumed-mark">assumed</span>
                  <div class="line-body">
                    {#if note.expression}<code>{note.expression}</code>{/if}
                    <p class="detail">{note.convention}</p>
                  </div>
                </li>
              {/each}
            </ul>
            {#if worthShowing(shown)}
              <Evidence
                evidence={shown}
                open={openFrame}
                onopen={(image) => (openFrame = image)}
                {narrowing}
              />
            {/if}
          </li>
        {/each}
      </ol>

      {#if walk.ends.length > 0}
        <p class="prose ends">{walk.ends.join(" ")}</p>
      {/if}
    {/if}
  </section>

  {#if current && !(shape === "map" && walks.length > 0)}
    <Cast walk={current.walk} at={stepIndex} />
  {/if}

  {#if current && routeOf !== null && routeOf.journey === current.walk.name}
    <JourneyPath
      walk={current.walk}
      step={routeOf.step}
      {nodes}
      {edges}
      {severities}
      {onshow}
      onclose={() => (routeOf = null)}
    />
  {/if}

  {#if current}
    <div class="source">
      <SourceStrip
        path={current.path}
        text={current.text}
        span={sourceSpan}
        open={sourceOpen}
        ontoggle={() => (sourceOpen = !sourceOpen)}
        label="Journey source"
      />
    </div>
  {/if}
</div>

<style>
  .shape {
    display: flex;
    gap: var(--gap-1);
    margin-bottom: var(--gap-3);
  }
  .shape button,
  .route {
    padding: 2px var(--gap-2);
    font-size: var(--t-small);
    color: var(--ink-dim);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  .shape button.current {
    color: var(--behaviour);
    border-color: var(--behaviour);
    background: var(--ground-raised);
  }
  .route {
    flex: none;
    font-size: var(--t-micro);
  }
  .step-row {
    display: flex;
    align-items: baseline;
    gap: var(--gap-2);
  }
  .step-row .step-head {
    flex: 1;
    min-width: 0;
  }
  .route:hover {
    color: var(--ink);
    border-color: var(--ink-dim);
  }
  .map-stage {
    height: calc(100% - 2.5rem);
    min-height: 20rem;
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
  .back {
    margin-bottom: var(--gap-2);
    padding: 0;
    font-size: var(--t-small);
    color: var(--behaviour);
  }
  .back:hover {
    text-decoration: underline;
  }
  .ground li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--gap-2);
    align-items: baseline;
    padding: var(--gap-1) 0;
  }
  .use {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    column-gap: var(--gap-2);
    row-gap: var(--gap-1);
  }
  .line-link,
  .more {
    padding: 0;
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-dim);
    text-decoration: underline;
    text-decoration-color: var(--line-strong);
  }
  .line-link:hover,
  .more:hover {
    color: var(--ink);
  }
  .more {
    margin-top: var(--gap-2);
    font-family: inherit;
  }
  .refusal {
    flex-basis: 100%;
    margin: 0;
    font-size: var(--t-small);
    color: var(--verdict-false);
  }
  /* Where a ground began: a quiet line under its row, opened on asking. */
  .started {
    flex-basis: 100%;
    font-size: var(--t-small);
    color: var(--ink-dim);
  }
  .started summary {
    cursor: pointer;
    width: fit-content;
  }
  .started summary:hover {
    color: var(--ink);
  }
  .ground .started ul {
    margin: var(--gap-1) 0 0;
    padding-left: var(--gap-3);
    border-left: 1px solid var(--line-strong);
  }
  .ground .started li {
    display: block;
    padding: var(--gap-1) 0 0;
  }
  .started code {
    color: var(--ink);
    overflow-wrap: anywhere;
  }
  .started .through {
    margin-right: var(--gap-2);
  }
  .started .through code {
    color: var(--ink-dim);
  }
  .handed .struck {
    text-decoration: line-through;
    text-decoration-color: var(--verdict-false);
  }
  .told-by {
    margin: var(--gap-3) 0 0;
    font-size: var(--t-small);
    color: var(--ink-dim);
  }

  /* The map is a picture of all of them, and the cast panel answers a question
     about one step of one; it gets that column while the map is up. */
  .journeys.mapped {
    grid-template-columns: 16rem minmax(0, 1fr);
  }

  .journeys {
    display: grid;
    /* Wider than the standard sidebar. These are CamelCase identifiers with no
       break in them, so a narrow column snaps every one mid-word. */
    grid-template-columns: 16rem minmax(0, 1fr) var(--inspector);
    /* The strip spans all three columns along the bottom, the way it does over
       the canvas — the journey is the artifact here, so it gets the same
       permanent space the spec gets rather than a panel you have to go and
       find. */
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100%;
    min-height: 0;
    overflow: hidden;
  }

  .source {
    grid-column: 1 / -1;
    min-width: 0;
  }

  .list {
    border-right: 1px solid var(--line);
    background: var(--ground-panel);
    padding: var(--gap-4) var(--gap-3);
    overflow-y: auto;
  }

  h2 {
    margin: 0;
    font-size: var(--t-micro);
    font-weight: 600;
    letter-spacing: var(--track-micro);
    text-transform: uppercase;
    color: var(--ink-faint);
  }

  .count {
    margin: var(--gap-2) 0 var(--gap-3);
    color: var(--ink-dim);
  }

  .list ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }

  .list button {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: baseline;
    gap: var(--gap-2);
    width: 100%;
    padding: var(--gap-2);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--ink-dim);
    font: inherit;
    font-size: var(--t-small);
    text-align: left;
    cursor: pointer;
  }

  .list button:hover {
    background: var(--ground-raised);
    color: var(--ink);
  }

  .list button.current {
    background: var(--ground-raised);
    color: var(--ink);
    box-shadow: inset 2px 0 0 var(--behaviour);
  }

  .list .name {
    font-family: var(--font-mono);
    overflow-wrap: anywhere;
  }

  .list .file {
    grid-column: 2;
    font-size: var(--t-micro);
    color: var(--ink-faint);
  }

  .broken {
    margin-top: var(--gap-6);
    padding-top: var(--gap-3);
    border-top: 1px solid var(--line);
  }

  .broken h3 {
    margin: 0 0 var(--gap-2);
    font-size: var(--t-micro);
    letter-spacing: var(--track-micro);
    text-transform: uppercase;
    color: var(--severity-error);
  }

  .walk {
    overflow-y: auto;
    padding: var(--gap-6);
    /* A measure. These are sentences, and a verdict list running the width of a
       27-inch display is unreadable however well it is coloured. */
    max-width: 54rem;
  }

  .walk header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--gap-4);
    flex-wrap: wrap;
  }

  .title {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }

  .title h2 {
    font-family: var(--font-mono);
    font-size: var(--t-display);
    font-weight: 500;
    letter-spacing: var(--track-tight);
    text-transform: none;
    color: var(--ink);
  }

  .goal {
    margin: var(--gap-3) 0 var(--gap-4);
    color: var(--ink-dim);
    max-width: 46rem;
  }

  .tally {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-3);
    list-style: none;
    margin: 0 0 var(--gap-6);
    padding: var(--gap-2) 0;
    border-top: 1px solid var(--line);
    border-bottom: 1px solid var(--line);
  }

  /* Reported rather than styled as a failure: nothing here is broken, and the
     picture it names is a real picture of a real run. */
  .odd-tags {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0;
    font-size: var(--t-small);
  }
  .odd-tags li {
    display: flex;
    gap: var(--gap-2);
    align-items: baseline;
  }
  .odd-tags .what {
    color: var(--verdict-unknown);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .odd-tags .where {
    color: var(--ink-dim);
  }

  .evidence-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-3);
  }

  .axis {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    font-size: var(--t-small);
    color: var(--ink-dim);
  }
  .axis select {
    font: inherit;
    font-size: var(--t-small);
    color: var(--ink);
    background: var(--ground-input);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 1px var(--gap-2);
  }

  .evidence-tally .standing-shown {
    color: var(--verdict-true);
  }
  .evidence-tally .standing-failing,
  .evidence-tally .standing-stale,
  .evidence-tally .standing-claimed {
    color: var(--verdict-unknown);
  }

  .tally li {
    display: flex;
    align-items: center;
    gap: var(--gap-1);
    font-size: var(--t-small);
    color: var(--ink-faint);
  }

  .tally .count {
    margin: 0;
    font-family: var(--font-mono);
    color: var(--ink);
  }

  .notes {
    list-style: none;
    margin: 0 0 var(--gap-4);
    padding: var(--gap-3);
    display: grid;
    gap: var(--gap-2);
    border: 1px solid var(--verdict-false);
    background: var(--ground-panel);
  }

  .notes li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--gap-2);
    align-items: start;
  }

  .stipulated {
    margin-bottom: var(--gap-6);
    padding: var(--gap-3);
    border: 1px solid var(--verdict-unknown);
    border-radius: var(--radius);
    background: var(--verdict-unknown-fill);
  }

  .stipulated h3 {
    margin: 0 0 var(--gap-1);
    font-size: var(--t-micro);
    letter-spacing: var(--track-micro);
    text-transform: uppercase;
    color: var(--verdict-unknown);
  }

  .stipulated ul {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0;
  }

  /* The same device, a step quieter: what a file laid out is context, and what
     this journey was *told* is the thing a reader is being asked to weigh. */
  .inherited,
  .ground {
    border-color: var(--line-strong);
    background: var(--ground-raised);
  }

  /* Ground that does not hold is the one thing here a reader must not skim. */
  .ground.unsound {
    border-color: var(--verdict-unknown);
  }

  .inherited h3,
  .ground h3 {
    color: var(--ink-dim);
  }

  .ground.unsound h3 {
    color: var(--verdict-unknown);
  }

  .overridden {
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    letter-spacing: var(--track-wide);
    text-transform: uppercase;
    color: var(--verdict-unknown);
  }

  .whereabouts {
    font-family: var(--font-mono);
    font-size: var(--t-micro);
    color: var(--ink-faint);
  }

  /* Inside a card the provenance is half of what the card says, so it is read
     at body contrast rather than as a margin note. */
  .stipulated .whereabouts {
    font-size: var(--t-small);
    color: var(--ink-dim);
  }

  /* What a use handed over: which person this ground made, read beside the
     journey's name because the same journey used twice is two grounds. */
  .handed {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-dim);
  }

  .ground li.unsound .whereabouts,
  .over {
    color: var(--verdict-unknown);
  }

  .over {
    font-family: var(--font-mono);
    font-size: var(--t-micro);
  }

  .steps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: var(--gap-4);
  }

  .step-head {
    display: flex;
    align-items: baseline;
    gap: var(--gap-2);
    width: 100%;
    padding: var(--gap-1) var(--gap-2);
    margin-left: calc(var(--gap-2) * -1);
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .step-head:hover {
    background: var(--ground-raised);
  }

  /* The step the cast panel is reading. A left mark rather than a fill, so it
     reads as a playhead rather than as another verdict. */
  .step-head.reading {
    box-shadow: inset 2px 0 0 var(--behaviour);
  }

  .step-head .number {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-faint);
  }

  .title-text {
    color: var(--ink);
    font-size: var(--t-title);
  }

  .lines {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0 0 0 var(--gap-4);
    border-left: 1px solid var(--line);
    display: flex;
    flex-direction: column;
    gap: var(--gap-2);
  }

  .lines li {
    display: flex;
    gap: var(--gap-2);
    align-items: baseline;
  }

  /* A line that held has nothing to add. It stays legible — a reader wants to
     see what the journey said — but it does not compete with the four that
     need them. */
  .lines li.quiet code {
    color: var(--ink-faint);
  }

  .line-body {
    min-width: 0;
  }

  /* Not a verdict mark: the step's answer stands, and this says what it
     stood on. Cool, unfilled, and apart from the amber of undecided. */
  .assumed-mark {
    flex: none;
    font-size: var(--t-micro);
    letter-spacing: var(--track-micro);
    text-transform: uppercase;
    color: var(--assumed);
  }

  .lines code {
    font-family: var(--font-mono);
    font-size: var(--t-small);
    color: var(--ink-dim);
    overflow-wrap: anywhere;
  }

  .detail {
    margin: var(--gap-1) 0 0;
    font-size: var(--t-small);
    color: var(--ink-faint);
    max-width: 42rem;
  }

  .ends {
    margin-top: var(--gap-6);
    padding-top: var(--gap-3);
    border-top: 1px solid var(--line);
    color: var(--ink-dim);
    max-width: 46rem;
  }

  .placeholder,
  .empty {
    color: var(--ink-faint);
    max-width: 34rem;
  }

  .empty code {
    font-family: var(--font-mono);
    color: var(--ink-dim);
  }
</style>
