<script lang="ts" module>
  /** Two letters for the emblem: the class or ascendancy ("Deadeye" → "DE"), else the name. */
  export function monogram(cls: string | null | undefined, name: string | null | undefined): string {
    const source = (cls || name || "").trim();
    const letters = [...source.replace(/[^\p{L}\p{N}]/gu, "")];
    return letters.slice(0, 2).join("").toUpperCase() || "?";
  }
</script>

<script lang="ts">
  // The character's emblem (change overlay-ia-personagem-hub, mockups v2): a monogram inside a
  // ring that fills with the level (level / 100), the level in a badge below. No game art.
  let {
    text,
    level = null,
    size = 52,
    tone = "gold",
  }: { text: string; level?: number | null; size?: number; tone?: "gold" | "ember" } = $props();

  const r = $derived(size / 2 - 4);
  const c = $derived(2 * Math.PI * r);
  const pct = $derived(level ? Math.min(100, Math.max(0, level)) : 0);
  const fontSize = $derived(Math.round(size * (text.length > 1 ? 0.34 : 0.4)));
</script>

<div class="emblem" class:ember={tone === "ember"} style:width="{size}px" style:height="{size + (level ? 8 : 0)}px" aria-hidden="true">
  <svg width={size} height={size} viewBox="0 0 {size} {size}">
    <circle class="disc" cx={size / 2} cy={size / 2} r={r - 4} />
    <circle class="track" cx={size / 2} cy={size / 2} r={r} />
    {#if pct > 0}
      <circle
        class="fill"
        cx={size / 2}
        cy={size / 2}
        r={r}
        stroke-dasharray="{(c * pct) / 100} {c}"
        transform="rotate(-90 {size / 2} {size / 2})"
      />
    {/if}
    <text x="50%" y="53%" dominant-baseline="middle" text-anchor="middle" font-size={fontSize}>{text}</text>
  </svg>
  {#if level}<span class="lvl">{level}</span>{/if}
</div>

<style>
  .emblem {
    --tone: var(--primary-strong);
    position: relative;
    flex: none;
  }
  .emblem.ember {
    --tone: var(--secondary);
  }
  svg {
    display: block;
  }
  .disc {
    fill: var(--surface);
    stroke: var(--line-strong);
  }
  .track {
    fill: none;
    stroke: var(--surface-active);
    stroke-width: 4;
  }
  .fill {
    fill: none;
    stroke: var(--tone);
    stroke-width: 4;
    stroke-linecap: round;
  }
  text {
    fill: var(--tone);
    font-family: var(--font-display);
    font-weight: 700;
  }
  .lvl {
    position: absolute;
    left: 50%;
    bottom: 0;
    transform: translateX(-50%);
    min-width: 30px;
    min-height: 20px;
    padding: 0 6px;
    font: 700 0.875rem/1.45 var(--font-ui);
    text-align: center;
    color: var(--btn-ink);
    background: var(--primary);
    border-radius: 10px;
  }
</style>
