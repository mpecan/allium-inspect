<script lang="ts">
  // The tests a construct owes, as `allium plan` derives them.
  //
  // Each says what kind of test, what it would assert, and — where the CLI
  // names one — the expression it is about. That expression is shown as the
  // author wrote it, found in the file on the server. When it could not be
  // found, the CLI's own words are shown instead and said to be the CLI's: the
  // reader wrote the file, and a normalised spelling of their own clause passed
  // off as theirs is a small lie (stipulation 3).

  import type { Obligation } from "../api/Obligation";
  import type { SourcePart } from "../api/SourcePart";
  import type { Span } from "../api/Span";

  interface Props {
    obligations: Obligation[];
    /** Show this span in the source strip. */
    onspan: (span: Span) => void;
  }

  const { obligations, onspan }: Props = $props();

  /**
   * The span an expression covers: its first part's start to its last part's
   * end. The panel shows the parts as one expression, so the strip highlights
   * them as one — highlighting only the first would show the reader less of
   * the cited text than the panel claims. Parts are in source order.
   */
  function covering(parts: SourcePart[]): Span | null {
    const first = parts[0];
    const last = parts[parts.length - 1];
    return first && last ? { start: first.span.start, end: last.span.end } : null;
  }
</script>

<ul class="obligations">
  <!-- Not keyed on the id alone: `allium plan` ids repeat within a file
       (`watches` owes `surface-provides.S` twice), and a duplicate key unmounts
       the panel. The index makes it unique whatever the CLI repeats; the rest
       keeps it readable. -->
  {#each obligations as obligation, index (`${obligation.id}@${obligation.span?.start ?? ""}#${index}`)}
    {@const expression = obligation.expression}
    <li>
      <span class="category">{obligation.category.replace(/_/g, " ")}</span>
      <span class="prose">{obligation.description}</span>
      {#if obligation.detail.length > 0}
        <!-- allium plan's own account of what the test is about, kept as it
             reports it: these are the CLI's words, not the author's. -->
        <dl
          class="facts"
          role="list"
          aria-label="What allium plan says this test is about"
          title="As allium plan reports it"
        >
          {#each obligation.detail as fact, at (at)}
            <div role="listitem">
              <dt>{fact.key}</dt>
              <dd>{fact.values.length > 0 ? fact.values.join(", ") : "none"}</dd>
            </div>
          {/each}
        </dl>
      {/if}
      {#if expression}
        {@const whole = covering(expression.parts)}
        {#if whole && expression.one_line !== null}
          <button
            type="button"
            class="expression"
            title="Show it in the source"
            onclick={() => onspan(whole)}
          >
            <code>{expression.one_line}</code>
          </button>
        {:else}
          <span
            class="expression reported"
            title="Not found in the file as written, so this is allium plan's spelling, not the author's."
          >
            <code>{expression.reported}</code>
            <span class="whose">as allium plan words it</span>
          </span>
        {/if}
      {/if}
    </li>
  {/each}
</ul>

<style>
  .obligations {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: var(--t-small);
  }

  .obligations li {
    display: flex;
    gap: var(--gap-2);
    align-items: baseline;
    flex-wrap: wrap;
    padding: 2px 0;
    border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  }

  .category {
    font-size: var(--t-micro);
    letter-spacing: var(--track-micro);
    text-transform: uppercase;
    color: var(--accent);
    flex: none;
  }

  .expression {
    display: block;
    flex-basis: 100%;
    text-align: left;
  }

  button.expression:hover code {
    color: var(--ink);
    text-decoration: underline;
  }

  code {
    font-size: var(--t-small);
    color: var(--ink-dim);
    overflow-wrap: anywhere;
  }

  .facts {
    display: flex;
    flex-basis: 100%;
    flex-wrap: wrap;
    gap: 0 var(--gap-3);
    margin: 0;
    font-size: var(--t-micro);
  }

  .facts div {
    display: flex;
    gap: var(--gap-1);
  }

  .facts dt {
    color: var(--ink-dim);
  }

  .facts dt::after {
    content: ":";
  }

  .facts dd {
    margin: 0;
    color: var(--ink-dim);
    overflow-wrap: anywhere;
  }

  .reported code {
    font-style: italic;
  }

  .whose {
    margin-left: var(--gap-1);
    font-size: var(--t-micro);
    color: var(--ink-faint);
  }
</style>
