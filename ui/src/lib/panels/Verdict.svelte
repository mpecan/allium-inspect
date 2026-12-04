<script lang="ts">
  // The tool's one point of view, as a glyph.
  //
  // Three-valued logic is the honest shape for a specification language: an
  // Allium expression can be true, false, or something a simulator has no way
  // to decide. The obvious treatment for that third case is to grey it out and
  // move on. This does the opposite — `unknown` is the only mark that gets a
  // fill, because it is the only one that needs a person to look at it.
  //
  // The severities share the component because they are the same idea seen from
  // the checker's side: error and warning are things the reader must attend to,
  // info is not.

  // The last three are a journey's, not a simulation's. A step can name
  // something the spec has never declared, or ask an actor to see something no
  // surface carries — and neither is the spec saying no, which is what a cross
  // means everywhere else in this tool. Collapsing them into `false` would
  // throw away the one distinction a journey exists to draw. And a journey can
  // be written wrong, which is not about the spec at all.
  type Kind =
    | "true"
    | "false"
    | "unknown"
    | "unspecified"
    | "miswritten"
    | "unexposed"
    | "error"
    | "warning"
    | "info";

  interface Props {
    kind: Kind;
    label?: string;
  }

  const { kind, label }: Props = $props();

  const GLYPH: Record<Kind, string> = {
    true: "✓",
    false: "✗",
    // A hollow diamond: not a tick, not a cross, and not a dimmed version of
    // either. Undecided is its own answer.
    unknown: "◈",
    // A plus: this is work to add, and it is the shape of a backlog item
    // rather than of a fault.
    unspecified: "+",
    // A pencil: the journey file is where the fix is. Not a cross, which is
    // the spec saying no, and not the plus of work the spec still owes.
    miswritten: "✎",
    // It happens, and nobody is shown it.
    unexposed: "⊘",
    error: "✗",
    warning: "▲",
    info: "·",
  };

  const DESCRIPTION: Record<Kind, string> = {
    true: "holds",
    false: "does not hold",
    unknown: "could not be decided",
    unspecified: "the spec does not have this yet",
    miswritten: "fix this in the journey, not the spec",
    unexposed: "nothing lets this actor see it",
    error: "error",
    warning: "warning",
    info: "note",
  };
</script>

<span
  class="verdict {kind}"
  title={label ?? DESCRIPTION[kind]}
  aria-label={label ?? DESCRIPTION[kind]}
  role="img">{GLYPH[kind]}</span
>

<style>
  .verdict {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.15rem;
    height: 1.15rem;
    flex: none;
    border-radius: var(--radius);
    font-size: var(--t-small);
    line-height: 1;
  }

  .true {
    color: var(--verdict-true);
  }

  .false {
    color: var(--verdict-false);
  }

  /* The one that is filled. Everything else on the panel is a mark on the
   * ground; this is a chip, so the eye finds it first in a list of thirty. */
  .unknown {
    color: var(--verdict-unknown);
    background: var(--verdict-unknown-fill);
    box-shadow: inset 0 0 0 1px
      color-mix(in srgb, var(--verdict-unknown) 45%, transparent);
  }

  /* Both gaps, one colour: the difference between them is what is missing,
   * and the glyph carries that. A second hue would say they are different
   * kinds of thing, and they are not. */
  .unspecified,
  .unexposed {
    color: var(--verdict-missing);
  }

  /* Its own hue, because it is a different kind of thing from every verdict
   * above: not about the spec at all. */
  .miswritten {
    color: var(--verdict-miswritten);
  }

  .error {
    color: var(--severity-error);
  }

  .warning {
    color: var(--severity-warning);
  }

  .info {
    color: var(--severity-info);
  }
</style>
