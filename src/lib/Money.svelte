<script lang="ts">
  import GameIcon from "./GameIcon.svelte";
  import { formatNumber } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { iconOf, loadMoney, short } from "./moneyStore.svelte";

  // An amount in a currency unit, shown as the number and the unit's icon at the text size.
  // The icon's alt text is the unit's name; without an icon the abbreviation is shown.
  // `fineDivines`: divines always keep 1 to 2 decimals (Wealth, where a divine is a lot).
  let { amount, unit, fineDivines = false }: { amount: number | null; unit: string; fineDivines?: boolean } = $props();

  // Decimals as the price check always showed them: 2 below 1, 1 below 100, none above.
  const fmt = (n: number) => {
    if (fineDivines && unit === "Divine Orb") return formatNumber(n, { minimumFractionDigits: 1, maximumFractionDigits: 2 });
    const digits = Math.abs(n) >= 100 ? 0 : Math.abs(n) >= 1 ? 1 : 2;
    return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
  };

  // A view can show money before any unit picker has read the rates; the call is cheap and
  // answered from memory while they are fresh.
  $effect(() => {
    loadMoney();
  });
</script>

{#if amount === null}—{:else}<span class="money"
    >{fmt(amount)}&nbsp;<GameIcon url={iconOf(unit)} alt={gameName(unit)} size="1em"
      >{#snippet fallback()}<abbr title={gameName(unit)}>{short(unit)}</abbr>{/snippet}</GameIcon
    ></span
  >{/if}

<style>
  .money {
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  abbr {
    text-decoration: none;
    cursor: help;
  }
</style>
