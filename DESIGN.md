# exiled design rules

The visual standard of the overlay (the "v2" look of change `overlay-ia-personagem-hub`, approved by Denilson after the v2 sweep). **Every new or changed screen follows this file.** The spec side is `overlay-shell`: "Escala tipográfica e controles" and "Ícones de interface" (change `overlay-ia-personagem-hub`), "Padrão visual documentado e verificado" (change `overlay-design-standard`), in `openspec/specs/overlay-shell` once archived; `scripts/design-lint.mjs` checks what a script can see (see [Enforcement](#enforcement)).

The single source of the look is [`src/theme.css`](src/theme.css): tokens in `:root`, base controls in `@layer base`, the `x-*` primitives at the end. The site (`delehner/exiled-site`) shares these tokens: its `site/scripts/sync-design.mjs` generates them from this repo's `theme.css`, and it has its own `DESIGN.md` for site-only rules. Change a token here, and the site picks it up on its next sync.

## Principles

1. **Visual over text.** State is shown by an icon, a colour and a badge, not by a sentence. A screen reads at a glance: the number, the verdict, the one action.
2. **Little text.** No paragraph longer than one line on first view; longer help goes behind an (i) (`Hint`, `InfoTip`) or a "more" chip. pt-BR is the reference voice: short, clear, game names in English.
3. **One primary per screen.** At most one `.x-btn` (52 px, bronze plate, full width) per screen. Every other action is an `.x-chip`, an `IconAction` or a row.
4. **Icons with labels.** A visible icon sits next to its word (tabs, chips, rows). Icon-only controls (`IconAction`) carry the word in `aria-label` and the tooltip.
5. **Readable sizes.** Body ≥ 16 px (`--fs-body`), secondary 14 px (`--fs-secondary`, rare), key numbers 28–56 px (`--fs-num-sm` … `--fs-num-xl`). All in rem, so the "Text size" setting scales everything.
6. **Tap targets.** Anything that matters to click is ≥ 44 px tall (`--tap`); chips 36 px (`--chip-h`) in dense lists; the primary 52 px (`--btn-primary-h`).
7. **Dark and gold.** Only the palette tokens. No GGG art except the item and currency icons the backend serves (`GameIcon`).
8. **Fits 340–520 px.** The overlay panel is 480 px wide by default and the player can make it 340–520 px: no horizontal scroll, no clipped text at any of those widths or in any locale (try `&locale=pseudo`, and `SHOT_W=340` with `scripts/shoot.mjs`).

## Tokens

Use the names, never the values. Full list and comments in `src/theme.css`.

| Group | Tokens | Use |
|---|---|---|
| Type | `--fs-body` (16), `--fs-label` (17), `--fs-heading` (20), `--fs-title` (22), `--fs-secondary` (14, rare) | running text and inputs; row labels; card titles; a screen's one title; the rare second line |
| Numbers | `--fs-num-sm` (28), `--fs-num` (34), `--fs-num-lg` (40), `--fs-num-xl` (56) | secondary figure; a card's figure; a screen's hero; the one huge number (price, wealth total) |
| In game | `--hud-fs` (15), `--hud-fs-sm` (14, the floor), `--hud-badge-h`, `--hud-eye` | mini HUD badges, inventory icons, toasts; the guide window's body uses `--fs-body` |
| Fonts | `--font-display` (Cinzel: headings, buttons, numbers), `--font-ui` (serif body), `--font-mono` | per-locale fallbacks are already set in `theme.css` |
| Space | `--gap-1` … `--gap-5` (4/8/12/16/24), `--screen-pad` (14) | gaps and padding; every tab's content padding |
| Sizes | `--tap` (44), `--btn-primary-h` (52), `--chip-h` (36), `--badge-h` (28), `--header-h`, `--tabbar-h` | minimum heights |
| Radii | `--card-radius` (6: cards, tiles, segments), `--radius` (4), `--radius-sm` (3) | chips and badges are fully round (`calc(var(--chip-h) / 2)` in their class) |
| Surfaces | `--surface`, `--surface-2`, `--surface-sunken`, `--surface-active`, `--bg*`, `--toast-bg` | panels, inputs, hot rows, toasts |
| Lines | `--line`, `--line-strong`, `--line-soft` | borders |
| Text | `--text`, `--text-2`, `--text-muted`, `--text-faint` | primary, secondary, muted, placeholder |
| Gold | `--primary`, `--primary-strong`, `--primary-faint`, `--gold-bg`, `--gold-glow`, `--gold-wash`, `--title-grad`, `--btn-*` | accent, headings, the primary button |
| Ember | `--secondary`, `--ember`, `--ember-wash`, `--glow` | the "no character" strip, hover glow |
| Status | `--good`, `--amber`, `--red` + `--good-bg`, `--amber-bg`, `--red-bg`; `--danger`, `--warn`, `--success`, `--info` (older roles) | badges, icons, bars; text on them stays `--text` |
| Rarity | `--r-rare`, `--r-unique`, `--r-magic`, `--r-currency` | item names |

Missing a token? Add it to `theme.css` (with a comment, in the redesign block) in the same change, instead of a value in the component.

## Components

Primitives first; a screen-local style only for layout. Classes are in `@layer base`, so a component rule always wins over them.

| Need | Use | Reference screen |
|---|---|---|
| The one main action | `<button class="x-btn">` with a Lucide icon and a verb | Preço › resultado ("Ver anúncios"), Riqueza ("Contar moedas") |
| A secondary action | `<button class="x-chip">` + `LucideIcon` + word; `min-height: var(--tap)` when it is a main target | Preço › resultado action chips |
| An icon-only action in a row or header | `ui/IconAction` (`label` = the word, `tone` ok/danger) | the header's close, row actions |
| A destructive action | `ui/ConfirmAction` (asked twice in place) when it cannot be undone; otherwise do it and `offerUndo(...)` (`undo.svelte.ts`, the shell's `ui/UndoToast`) | Trocar personagem (archive + Desfazer) |
| A status or tag | `.x-badge` + `good`/`amber`/`red`/`gold`, or `ui/Chip` (same look, `tone`, Lucide `icon`) | "envia dados" in Ajustes › Privacidade |
| Choosing one of a few places/things | `.x-tile` grid (icon over word; `.empty` dashed for "new") | Personagem › "Quem é você?" (`character/Chooser`), Craft › início (`CraftSources`) |
| Choosing one of 2–5 modes/units/scopes | `.x-seg` with `aria-pressed="true"` (or `aria-current="page"`) on the one on | Riqueza scope, Melhorias sub-views |
| A setting | `settings/Row` (icon, label, `note`, `more` behind an (i)) + `settings/Toggle` (switch) or a field on the right | Ajustes › Privacidade, Ajustes › No jogo |
| A list item | `ui/Row` (leading icon, bright title over muted detail, icon actions right) | Preço › recentes, Guia |
| A result or a grouped block | `.x-card` (`.hot` for the chosen/current one) | Melhorias cards, Preço result card |
| A framed cell in a grid | `ui/Tile` (`tone` bar, `selected`, `dashed`) | Equip. cost slots |
| A section heading | `ui/Section` (h2 → `.x-title`, h3 → `.x-cap`, optional (i) and actions) | Ajustes sections |
| Money | `Money` (amount + unit icon) inside `.x-hero` / `.x-num`, or `BigNumber` (caption + figure + note) for a standalone figure | Preço result (`PriceHero`), Riqueza total (`WealthPanel`) |
| The unit of a view's money | `UnitSelect` | Equip. cost, Melhorias budget |
| A number input | `ui/NumberField` (never a bare `<input type=number>`) | Ajustes › Privacidade "Faixa de valor" |
| Explanation behind a label | `Hint` / `InfoTip` → `InfoPanel` | every (i) |
| Nothing yet / failed | `ui/EmptyState` (icon, one line, the fixing action) | the shape of Preço › vazio (`?view=price&price=empty`) |
| Game item/currency art | `GameIcon` (CDN icon with fallback); craft steps `CraftIcon` | Preço, Craft flow |
| Text helpers | `.x-cap` eyebrow, `.x-title`, `.x-sec` muted line, `.x-good`/`.x-amber`/`.x-red`, `.x-row`, `.x-between` | |

The reference screens are views of the design preview (`design/preview/main.ts` lists the query parameters): e.g. `?view=price&locale=pt-BR`, `?view=settings&section=privacy`, `?view=character&gear=neutral`, `?view=wealth&gear=saved`, `?view=craft-start`. Before building a pattern, open its reference screen and copy its structure.

## Icons

- **Lucide only**, inlined in [`src/lib/ui/lucide.ts`](src/lib/ui/lucide.ts) (lucide-static at the pinned version, no npm package; licences in `NOTICE`) and drawn by `src/lib/ui/LucideIcon.svelte`:
  ```svelte
  <LucideIcon name="coins" size={20} />            <!-- decorative: aria-hidden -->
  <LucideIcon name="x" label={t("common.close")} /> <!-- only when the control has no aria-label -->
  ```
- **Adding an icon:** `node scripts/add-lucide.mjs <name> [...]` (fetched from unpkg at the version in the file's header; `--from <dir>` reads a local `lucide-static/icons`). Never hand-edit the map, never another icon set.
- Sizes: 18–20 in rows and chips, 22–24 in tiles and the primary, 14–16 in the HUD.
- Old `Icon.svelte` names still work in the shared primitives (`FROM_LEGACY` in `lucide.ts` maps them to Lucide); new code passes Lucide names.

## In-game windows (HUD)

`Hud.svelte` (F2 pill, inventory icons, toasts, calibration), `GuidePill.svelte` (zone guide window), `PickPrompt.svelte` and `Launcher.svelte` sit over the game. They are **the main window in small, never a lookalike** (Denilson's order, change `hud-main-design`: "em hipótese alguma quebre o design"):

- Same primitives as `App.svelte`: the panel is `.x-panel` (frame and gold corners), the header is `.x-head` with the eye as `.x-logo` (whole, never clipped to a circle) and the title in `.x-display`; actions are `IconAction`; prices and states are `.x-badge` (`.good` / `.amber` by the verdict); secondary actions `.x-chip`.
- Text never under 14 px: `--hud-fs` (15) for badges and toasts, `--hud-fs-sm` (14) for small print, the guide window's body at `--fs-body`. Tokens live in `theme.css` (`--hud-fs`, `--hud-fs-sm`, `--hud-badge-h`, `--hud-eye`); components never redefine them.
- Inventory icons stay inside their slot: on a narrow slot (ring, amulet, flask, 1080p cell) the eye goes first, the text keeps its size.
- A window may grow as much as this needs (Rust sizes guide, pick and pill windows to what the page measures); no `.x-btn` in game.
- `npm test` runs `scripts/hud-design.test.mjs` (rule `R-DESIGN-HUD`), which fails when a HUD surface stops using these primitives or tokens, or has text under 14 px.

## Languages (i18n)

- Every user-facing string goes through `t()`; keys in **all 7 catalogs** (`en`, `pt-BR`, `es`, `ru`, `zh-CN`, `ja`, `ko` in `src/lib/i18n/locales/`); `npm test` checks keys, placeholders and plurals.
- No hard-coded text, and **no joining translated pieces with punctuation or word order in code** (`a + " · " + b`, `` `${x}: ${y}` ``): put the whole phrase in one message with placeholders. Markup inside a message goes through `Rich.svelte` snippets.
- Numbers and dates via `formatNumber` / `formatDate`; plurals as `{ one, other, … }` with `{count}`.
- Check long locales: `&locale=pseudo` (longer, accented English) and `&locale=ru` at 340 and 520 px; CJK headings drop the letter spacing on their own (`theme.css`).

## Accessibility

- Colour is never alone: every status also has an icon or a word (badge text, `label`).
- Every control has an accessible name; icon-only ones via `aria-label` (`IconAction` does it). Decorative icons are `aria-hidden` (`LucideIcon` default).
- Segmented controls and toggles expose their state (`aria-pressed`, `aria-current`, `role="switch"` in `Toggle`).
- Keyboard: everything reachable by Tab, `:focus-visible` outline from `theme.css`, Esc closes popovers (`Hint`, `InfoTip`, `ConfirmAction`).
- Contrast: text tokens are set for ≥ 4.5:1 on the panel; do not dim them further with opacity.
- `prefers-reduced-motion` is honoured globally; do not add motion that bypasses it.

## Showing your work

1. Add or update a **preview mock** for the screen (`design/preview/mock/*.ts`, reached by a query in `design/preview/main.ts`).
2. Add the view to **`scripts/monkey.mjs`** (`VIEWS`), in a long locale too, and run `npm run monkey`.
3. **Screenshot** new or changed screens with `node scripts/shoot.mjs <outdir> <name>='<query>' ...` (520 px wide by default, `SHOT_W=340` for the narrowest panel, full height; outdir under `~/.cache`) and show them to Denilson in an **artifact** (an HTML page with the images, before/after when something changed), never as loose files.

## Enforcement

`npm run check` runs `scripts/design-lint.mjs` (also `npm run lint:design`), and CI runs it in **App: Build**. It fails on, anywhere in `src/` except `theme.css`:

| Rule | Catches | Fix |
|---|---|---|
| `legacy-font-size` | `--fs-xs`, `--fs-sm`, `--fs-2xs` | `--fs-body` / `--fs-secondary`; in game `--hud-fs` / `--hud-fs-sm` |
| `legacy-icon` | importing the old `Icon.svelte` | `LucideIcon` |
| `hard-coded-color` | `#hex`, `rgb()`, `rgba()`, `hsl()`, `hsla()` | a token (add one to `theme.css` if missing) |
| `glyph-icon` | Unicode glyphs as icons in components (✓ ✕ ▲ ▼ ★ ⚒ ◈ → ⚠, emoji…); typography (· › – — … ≈) and counts (×3) are fine | `LucideIcon` |

Not caught (keep them out by review): glyphs written as entities or escapes (`&#10003;`), named colours (`white`) and `oklch()`/`hwb()`, and glyphs inside i18n messages (a catalog string such as `"→ {next}"` still draws an icon as text; prefer a `LucideIcon` next to the message).

Today's legitimate exceptions are in `ALLOWLIST` at the top of the script, each with its reason. An entry that no longer matches fails too, so fix a listed file and remove its entry in the same change. Adding an entry needs a real reason in the PR, not convenience.

## Don't

- Use the legacy type tokens `--fs-xs`, `--fs-sm`, `--fs-2xs` (or `--fs-md`/`--fs-lg` in new screens) or px font sizes.
- Import the old `Icon.svelte` or draw icons with Unicode glyphs (✓ ✕ ▲ ★ ⚒ ◈ →) or emoji.
- Put the gold section rule (`--ui-rule`, the old `h3` look) on new headings; use `ui/Section` / `.x-cap` / `.x-title`.
- Use uppercase, square or dashed chips for status; badges are round and sentence case (`.x-badge`, `ui/Chip`).
- Put more than one `.x-btn` (or old `button.primary`) on a screen.
- Let anything scroll sideways or clip between 340 and 520 px, in any locale.
- Add a colour, size or radius outside the tokens, or a new icon set, font or UI dependency.
- Hard-code text, or join translated pieces with punctuation in code.
- Hand-roll a lookalike of the main window in an in-game window, or put text under 14 px there.
- Explain with a paragraph what an icon, a badge or a number can show.
