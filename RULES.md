# exiled rules

Every rule Denilson has defined for exiled, each with the automated tests that enforce it (the harness). **Mandatory reading before any change.**

- **No rule may be changed, weakened or removed without Denilson's explicit authorization**, and never as a side effect of another change or by an agent's deduction. The latest decision he states wins; an older one it reverses is rewritten here only with that authorization.
- Every commit that changes or removes a rule here, or changes, turns off or removes a test listed here, carries the trailer `Rule-change-authorized-by: Denilson (YYYY-MM-DD: <short quote of his order>)`. CI (**Rules**, `.github/workflows/rules.yml`, `node scripts/check-rules.mjs changes`) fails without it. Adding a rule or a test needs no trailer.
- The trailer is a declaration: CI checks that it is there, the review checks that Denilson really gave that order. Never write it on your own.
- The harness itself is protected the same way:
Protected: `scripts/check-rules.mjs`, `scripts/rules-guards.test.mjs`, `scripts/rules.test.mjs`, `scripts/check-site-update.mjs`, `scripts/check-site-update.test.mjs`, `.github/workflows/rules.yml`
- A new rule Denilson states goes here, with its test, in the same PR. No change ships, and no test build goes to Denilson, while a rule test fails.
- `node scripts/check-rules.mjs registry` (also run by `npm test`, `scripts/rules.test.mjs`) fails when a rule has no test or names a test that does not exist.

Format, kept stable so scripts and other repositories can parse it: one `### <ID>` heading per rule (`R-<AREA>-<NNN>`, never renumbered or reused), a one-line statement, a `Source:` line and one `Tests:` line with backticked test ids:

- `rust:<file>::<fn>`: a Rust `#[test]` (crates under `crates/` run on Linux CI in **Rust: Libraries**);
- `node:<file>::<name>`: a `node:test` test (`npm test`, run on Linux CI by **Rules**). `scripts/rules-guards.test.mjs` holds static guards for code Linux cannot build (the Windows shell in `src-tauri/`);
- `monkey:scripts/monkey.mjs::<text>`: a check of the monkey test (**App: Monkey**), found by its literal text.

A Rust test with `#[ignore]` or a node `test.todo` is **pending**: listed, not enforced yet (the registry check prints them). Specs with the detail live in `openspec/specs/`; decisions in `docs/adr/`.

## Game policy and hard constraints

### R-POL-001
The only input exiled ever sends to the game is exactly one Ctrl+C per manual press of the select-item hotkey, with Path of Exile 2 in front, after releasing the Shift/Alt the hotkey left held, followed by one clipboard read.
Source: ADR 0007; spec `price-check` (Disparo só por tecla manual, Um único Ctrl+C); Denilson 2026-11-30.
Tests: `node:scripts/rules-guards.test.mjs::guard: SendInput is called once, in the capture's send_chord`, `node:scripts/rules-guards.test.mjs::guard: Ctrl+C is sent only by the price check's capture, from one call per press`, `rust:crates/hotkey/src/press.rs::a_plain_chord_is_ctrl_down_letter_ctrl_up`, `rust:crates/hotkey/src/press.rs::held_shift_and_alt_are_released_after_ctrl_goes_down`, `rust:crates/hotkey/src/press.rs::a_held_ctrl_is_left_alone`, `rust:crates/domain/src/capture.rs::a_press_reads_exactly_once_and_goes_to_the_slot_during_capture`

### R-POL-002
The one exception is the opt-in vendor search hotkey (off by default): Ctrl+F, Ctrl+A, Ctrl+V once each with the game in front, the clipboard restored, one guard shared with the price check and a 600 ms cooldown.
Source: ADR 0010; spec `hotkeys`.
Tests: `rust:crates/hotkey/src/press.rs::the_press_is_exactly_ctrl_f_ctrl_a_ctrl_v`, `rust:crates/hotkey/src/press.rs::nothing_happens_with_the_setting_off`, `rust:crates/hotkey/src/press.rs::nothing_happens_when_the_game_is_not_in_front`, `rust:crates/hotkey/src/press.rs::the_clipboard_is_saved_first_and_restored_last`, `rust:crates/hotkey/src/press.rs::a_copy_by_the_player_meanwhile_is_not_overwritten`, `rust:crates/hotkey/src/press.rs::a_second_press_while_one_runs_is_refused`, `rust:crates/hotkey/src/press.rs::a_repeat_inside_the_cooldown_is_refused`, `rust:crates/hotkey/src/lib.rs::the_vendor_search_registers_only_when_on`

### R-POL-003
No simulated game input beyond R-POL-001/002: no mouse movement, no clicks, no Enter, no typing, no buying automation (buying is only Copy whisper and Open on trade site).
Source: CLAUDE.md non-negotiables; Denilson 2026-12-02 (wait for GGG instead of automating the in-game trade).
Tests: `node:scripts/rules-guards.test.mjs::guard: no mouse movement, clicks or other simulated input`, `rust:crates/pricing/src/lib.rs::only_the_official_trade_site_is_opened`

### R-POL-004
No screen capture and no OCR: exiled knows where items are from the game's window size and the player's calibration, never from pixels.
Source: Denilson 2026-12-01 ("a gente sabe o local de cada item de acordo com a resolução"); ADR 0012.
Tests: `node:scripts/rules-guards.test.mjs::guard: no screen capture and no OCR`, `rust:crates/domain/src/inventory.rs::calibration_wins_for_its_client_size`

### R-POL-005
No game memory reads or writes, and no information the game does not show.
Source: CLAUDE.md non-negotiables (GGG third-party policy).
Tests: `node:scripts/rules-guards.test.mjs::guard: no game memory reads or writes`

### R-POL-006
Keyboard and mouse hooks are passive low-level hooks that pass every event on (`CallNextHookEx`, never swallowed), only while the game runs and the setting is on.
Source: ADR 0012, ADR 0015.
Tests: `node:scripts/rules-guards.test.mjs::guard: every low-level hook is passive and passes every event on with CallNextHookEx`, `rust:crates/hotkey/src/watch.rs::hook_only_with_the_game_and_the_setting`, `rust:crates/hotkey/src/watch.rs::other_keys_are_refused`

### R-POL-007
exiled never steals focus from the game: hotkeys, the HUD and the item view show without activation; only the tray's own menu may focus the overlay.
Source: spec `overlay-shell` (Mostrar sem tirar o foco do jogo); spec `price-check` (Overlay aparece sem roubar o foco).
Tests: `node:scripts/rules-guards.test.mjs::guard: the overlay never takes focus from the game, except when opened from the tray`, `node:scripts/shell-guards.test.mjs::show_without_focus gives the previous focusable state back`

### R-POL-008
No price server: every price is fetched by the app itself from poe.ninja, poe2scout or the official trade site; nothing goes through a server of ours.
Source: Denilson 2026-12-01 ("SEM SERVIDOR"); ADR 0011 (poe.ninja).
Tests: `node:scripts/rules-guards.test.mjs::guard: prices come only from poe.ninja, poe2scout and the official trade site, never a server of ours`, `rust:crates/pricing/src/lib.rs::stackables_come_from_poe_ninja_for_the_selected_league_only`

### R-POL-009
Never touch the session cookie: no POESESSID, no cookie store, no login, no credentials on the trade API.
Source: ADR 0002; change `default-on-log-and-pricing`.
Tests: `node:scripts/rules-guards.test.mjs::guard: no session cookie, no account login, no cookie store`

### R-POL-010
One trade search plus one fetch per click or press (plus one fetch per "Load more" click), under our own rate limiter read from the response headers, with a backoff after a failure.
Source: ADR 0005; spec `price-check` (Uma busca e um fetch por ação, Limite de requisições do nosso lado).
Tests: `rust:crates/pricing/src/trade/mod.rs::listings_load_ten_at_a_time_and_reuse_the_search`, `rust:crates/pricing/src/trade/mod.rs::a_page_without_prices_is_returned_and_more_waits_for_the_click`, `rust:crates/pricing/src/trade/mod.rs::one_request_and_a_backoff_after_a_failure`, `rust:crates/pricing/src/trade/rate_limit.rs::refuses_locally_before_exceeding_a_rule`, `rust:crates/pricing/src/trade/rate_limit.rs::acquire_is_all_or_nothing`, `rust:crates/pricing/src/trade/rate_limit.rs::retry_after_and_active_penalty_block`, `rust:crates/pricing/src/trade/query.rs::unchanged_filters_give_the_same_body_and_cache_key`

### R-POL-011
Edited trade filters are searched only on the Search again click, never on input.
Source: ADR 0005; Denilson 2026-11-30 (edit the search to compare items).
Tests: `node:src/lib/searchResult.test.mjs::only changed filters are an edited search`, `rust:crates/pricing/src/trade/query.rs::edited_filters_change_the_body`, `rust:crates/pricing/src/trade/query.rs::invalid_edited_filters_are_rejected`

### R-POL-012
No credentials in code or binaries; the player's API key lives only in the OS keyring, never in settings.json or the log.
Source: CLAUDE.md non-negotiables.
Tests: `node:scripts/rules-guards.test.mjs::guard: no credentials or API keys in the code`, `rust:crates/agent/src/anthropic.rs::streams_over_http_with_the_key_only_in_its_header`

### R-POL-013
The "not affiliated with Grinding Gear Games" notice stays in the README and in the UI.
Source: CLAUDE.md non-negotiables.
Tests: `node:scripts/rules-guards.test.mjs::guard: the not-affiliated notice is in the README and in the UI`

### R-POL-014
Updates come only from our site over https, signed, and install only after the player's click.
Source: ADR 0003; spec `updater-release`; Denilson 2026-11-30 (auto-updater).
Tests: `node:scripts/rules-guards.test.mjs::guard: the updater downloads only signed files over https from our site`

### R-POL-015
The log file keeps no clipboard text that is not an item, no tokens or keys, and panics have quoted text removed.
Source: spec `logging` (O que nunca vai para o log).
Tests: `rust:crates/file_log/src/lib.rs::redacts_quoted_text_from_panic_messages`, `rust:crates/file_log/src/lib.rs::panic_line_has_context_location_and_no_quoted_text`

### R-POL-016
exiled never freezes the PC: nothing it installs into the system's input path or leaves running can stall the machine. The input hook callbacks never block (no lock, no I/O, no wait, a non-blocking send, the event always passed on); the mouse hook exists only while the inventory panel is open in the game; a slow disk never holds up a thread that logs; the diagnostic sampler never waits for the main thread (a stuck main thread is reported as `main=STUCK`, and pings do not pile up). Automated tests cannot prove the absence of a whole-PC freeze: they keep the known ways of causing one out. The freezes of 2026-12-19/20 (test38; sound kept playing while every task stopped responding, power button needed) are still unexplained, and the `diag:` line of `exiled.log` (change `resource-diagnostics`) exists to show what happened next time.
Source: Denilson 2026-12-20, approved ("aprovado") on the sentence "o exiled nunca pode travar o PC", proposed after his report: "o overlay crashou o meu PC algumas vezes desde o ultimo update [...] ARRUMA!!!".
Tests: `node:scripts/freeze-guards.test.mjs::guard: the input hook callbacks never block and always pass the event on`, `node:scripts/freeze-guards.test.mjs::guard: the blocking-call detector catches what it is meant to catch`, `node:scripts/freeze-guards.test.mjs::guard: the mouse hook is installed in one place, only on request, and removed when not wanted`, `rust:crates/domain/src/inventory.rs::rule_the_mouse_hook_runs_only_while_the_panel_is_open_in_the_game`, `rust:crates/file_log/src/lib.rs::a_slow_durable_sync_never_holds_up_another_thread_that_logs`, `node:scripts/freeze-guards.test.mjs::guard: the diagnostics sampler never waits for the main thread`, `rust:crates/sysmon/src/lib.rs::a_ping_the_main_thread_never_answers_makes_the_line_say_stuck`, `rust:crates/sysmon/src/lib.rs::an_answered_ping_gives_its_round_trip_and_frees_the_next`

## F2 (select item) and price check

### R-F2-001
Every F2 on an item selects it and, by default, checks its price for any item type (currency, uniques, gear, rares) with no other click; the player can only turn that off as a setting.
Source: Denilson 2026-12-14 ("SEMPRE deve pesquisar o preço"); ADR 0016; change `default-on-log-and-pricing`.
Tests: `node:scripts/rules-guards.test.mjs::guard: 1.0.2 defaults: game log, price on F2 and trade on; listings, Wealth and Start with Windows as decided`, `rust:crates/pricing/src/lib.rs::rare_items_go_to_the_rare_source_with_clamped_options`, `rust:crates/pricing/src/lib.rs::currency_never_reaches_the_rare_source_and_a_unique_does`

### R-F2-002
A settings file from before 1.0.2 gets the game log, the price on F2 and trade pricing turned on once (`defaults_version`), and no other choice of the player changes; afterwards the player's choice holds.
Source: Denilson 2026-12-14; change `default-on-log-and-pricing` (one-time defaults migration).
Tests: `node:scripts/rules-guards.test.mjs::guard: the 1.0.2 defaults migration runs once and turns on only its three settings`, `rust:src-tauri/src/settings.rs::a_file_from_before_1_0_2_gets_the_log_and_pricing_on_once`, `rust:src-tauri/src/settings.rs::the_1_0_2_defaults_touch_only_their_own_fields`, `rust:src-tauri/src/settings.rs::migrate_defaults_runs_once_and_reports_a_change`

### R-F2-003
F2 opens the general item view, never Craft, and no setting turns opening Craft into a press action; showing listings and updating Wealth on the press stay opt-in (off by default).
Source: Denilson 2026-12-12 ("abre direto o crafting... idealmente a tela geral"); 2026-12-01 (actions automatic only if the player picks them).
Tests: `node:src/lib/routes.test.mjs::an F2 press lands on the item view in Preço, never on craft`, `node:src/lib/routes.test.mjs::the press handler opens no other view and no setting opens craft on the press`, `rust:src-tauri/src/settings.rs::file_with_the_old_craft_on_press_loads_and_drops_it`

### R-F2-004
The F2 badge appears at the cursor read at the press (just below-right, 16 px at 100% at any resolution), inside the game window.
Source: Denilson 2026-12-12 ("o ícone apareça em cima do cursor"; "sempre considere 100% e a resolução").
Tests: `rust:crates/domain/src/placement.rs::just_below_right_of_the_cursor`, `rust:crates/domain/src/placement.rs::at_100_percent_the_badge_is_always_16_px_from_the_cursor_at_any_resolution`, `rust:crates/domain/src/placement.rs::stays_inside_the_game_window`, `rust:crates/domain/src/placement.rs::a_game_on_another_monitor_leaves_the_cursor_monitor`

### R-F2-005
The search can always be edited, even when it found no listing or no price.
Source: Denilson 2026-11-30 ("só me deixa alterar a busca se o item tiver sido encontrado... burro").
Tests: `rust:crates/pricing/src/trade/mod.rs::no_listings_still_gives_the_editable_search`, `rust:crates/pricing/src/trade/query.rs::default_filters_are_editable_and_prefilled`, `rust:crates/pricing/src/trade/query.rs::all_lines_unknown_still_gives_an_editable_search`, `node:scripts/shell-guards.test.mjs::no matching mods still offers the editable search`

### R-F2-006
Uniques are priced by their rolls, with editable filters like any other item.
Source: Denilson 2026-12-01 ("Mesmo sendo Unique, precisa comparar os mods e permitir editar os filtros").
Tests: `rust:crates/pricing/src/trade/query.rs::a_unique_is_searched_by_name_and_base_with_its_rolls_as_minimums`, `rust:crates/pricing/src/trade/query.rs::a_clean_unique_is_searched_as_not_corrupted`

### R-F2-007
One search result at a time on the item view: a new check or a search that finds nothing never leaves an older price or older listings on screen.
Source: spec `price-check` (Um resultado de busca por vez na tela do item).
Tests: `node:src/lib/searchResult.test.mjs::a search that finds nothing hides the earlier price`, `node:src/lib/searchResult.test.mjs::listings of an earlier search are dropped with a new result`, `node:src/lib/searchResult.test.mjs::a new price check clears the earlier search`

### R-F2-008
The player's own price ("seu preço") wins over every source and belongs to one league.
Source: ADR 0011; spec `price-check` (Preço do jogador).
Tests: `rust:crates/pricing/src/lib.rs::a_pin_wins_and_belongs_to_one_league`

### R-F2-009
F2 never runs into the trade rate limit by repetition: the same item pressed again reuses its trade answer (10 min for a price, 2 min for "no listings" or an error, a rate limit never kept) and shows its age; a press behind the rate limit waits its turn and says how long, on the item view and the F2 badge.
Source: Denilson 2026-12-14 (1.0.2 test: "trade rate limit reached" on every press over the equipped gear); QA B3.
Tests: `rust:crates/pricing/src/lib.rs::item_results_expire`, `node:scripts/shell-guards.test.mjs::the trade wait reaches the item view and the badge`, `node:scripts/shell-guards.test.mjs::a cached trade quote shows its age`

## League

### R-LEA-001
Every price, search and saved result uses the league selected in Settings; by default that is the current league, picked automatically.
Source: Denilson 2026-12-01 ("estamos utilizando a liga correta?"), 2026-12-12 ("Por padrão, sempre selecione a liga atual").
Tests: `rust:crates/pricing/src/leagues.rs::the_one_softcore_current_league_is_the_default`, `rust:crates/pricing/src/lib.rs::the_selected_league_is_requested_even_when_others_are_current`, `rust:crates/pricing/src/lib.rs::prices_of_another_league_are_never_served`, `rust:crates/pricing/src/build_cost/saved.rs::the_current_result_is_always_of_the_current_league`, `node:src/lib/price/recent.test.mjs::only the selected league's items are shown, newest first and capped`

### R-LEA-002
The league list is automatic and always up to date (trade site, poe.ninja and poe2scout merged; a new league needs no restart); SSF and private leagues are never listed.
Source: Denilson 2026-12-01 ("A GENTE PRECISA AUTOMATIZAR AS LIGAS").
Tests: `rust:crates/pricing/src/leagues.rs::sources_merge_without_repeats_and_past_leagues_drop_out`, `rust:crates/pricing/src/leagues.rs::ssf_and_private_leagues_are_never_listed`, `rust:crates/pricing/src/lib.rs::picks_up_a_new_current_league_without_restart`, `rust:crates/pricing/src/lib.rs::the_trade_site_gives_every_league_even_when_poe2scout_lags`, `rust:crates/pricing/src/ninja.rs::league_list_failures_back_off_up_to_a_cap`

### R-LEA-003
A selected league that ended goes back to the current league and is never searched.
Source: spec `overlay-shell` (Liga encerrada volta para a liga atual); Denilson 2026-12-12 (trade "invalid query" with the wrong league).
Tests: `rust:crates/pricing/src/lib.rs::an_ended_league_in_settings_goes_back_to_the_current_league`, `rust:crates/pricing/src/lib.rs::a_dead_league_in_settings_is_never_searched`, `rust:crates/pricing/src/lib.rs::invalid_query_for_a_league_that_ended_says_so`

## Inventory icons and equipped items

### R-INV-001
Only an equipped item is ever saved as the character's gear; an item pressed in the bag or off the panel is priced but never saved.
Source: Denilson 2026-12-12 ("a ideia é que salve apenas os itens que estão equipados"); change `gear-equipped-only`.
Tests: `rust:crates/domain/src/capture.rs::a_bag_press_or_an_unknown_place_never_saves`, `rust:crates/domain/src/inventory.rs::a_press_on_the_bag_or_off_the_panel_is_not_equipped`, `rust:crates/domain/src/capture.rs::a_press_never_reuses_an_older_clipboard_item`

### R-INV-002
Where exiled cannot tell (the game not in front, no cursor) nothing is saved; without a calibration the default layout (the icons' own geometry) decides; with no active character the item goes to the last active (or the only) character, and waits for a pick only when truly ambiguous (several characters, none ever active).
Source: change `gear-equipped-only`; Denilson 2026-12-13 ("o f2 no item equipado tambem nao esta mais adicionando ele aos itens equipados!!!!"), change `f2-equipped-always-saves`.
Tests: `rust:crates/domain/src/inventory.rs::without_a_calibration_the_default_layout_finds_the_equipped_slot`, `rust:crates/domain/src/capture.rs::an_equipped_press_without_an_active_character_saves_nothing`, `rust:crates/domain/src/capture.rs::an_equipped_press_saves_to_the_only_profile_and_asks_only_when_ambiguous`

### R-INV-003
Bag icons vanish (next F2, badge fading, panel closing); the equipped items' icons stay.
Source: Denilson 2026-12-12 ("Somente os ícones na mochila devem sumir. Os do equipamento equipado devem permanecer").
Tests: `rust:crates/domain/src/inventory.rs::a_bag_icon_lives_only_until_the_next_press`, `rust:crates/domain/src/inventory.rs::closing_or_dismissing_forgets_only_the_bag`

### R-INV-004
The icons follow the inventory panel: the inventory key opens and closes it (not while typing in the chat), Escape, Space, the X button, a click off the panel and a zone change close it; nothing stays floating after a close.
Source: Denilson 2026-12-02 and 2026-12-12 ("fecho o inventário e o olho fica flutuando"; "fechei no botão X"); ADRs 0013, 0014, 0015.
Tests: `rust:crates/domain/src/inventory.rs::key_then_key_opens_and_closes`, `rust:crates/domain/src/inventory.rs::the_close_button_closes_the_panel`, `rust:crates/domain/src/inventory.rs::a_click_off_the_panel_closes_it`, `rust:crates/domain/src/inventory.rs::space_closes_all_panels_but_is_a_letter_in_the_chat`, `rust:crates/domain/src/inventory.rs::a_zone_change_closes_it_even_in_the_background`, `rust:crates/domain/src/inventory.rs::letters_typed_in_the_chat_are_not_the_key`, `rust:crates/domain/src/inventory.rs::an_unseen_close_shows_only_over_the_panel_and_escape_resyncs`, `rust:crates/domain/src/inventory.rs::after_a_key_change_the_key_alone_never_inverts_the_panel`, `rust:crates/domain/src/inventory.rs::after_a_key_change_a_close_sign_makes_the_key_work_again`, `node:scripts/shell-guards.test.mjs::a key change forgets the panel instead of guessing it closed`, `rust:crates/domain/src/inventory.rs::rule_a_key_after_a_click_off_never_shows_the_icons_over_the_closed_panel`, `rust:crates/domain/src/inventory.rs::a_dismissed_panel_is_closed_by_its_x_and_every_close_sign_and_opened_by_a_press`, `rust:crates/domain/src/inventory.rs::rule_no_icon_shows_on_a_panel_nobody_opened`, `node:scripts/shell-guards.test.mjs::the icons are never drawn over a panel that stopped showing them`, `node:scripts/shell-guards.test.mjs::the panel poll hides the icons when the panel closes`, `node:scripts/shell-guards.test.mjs::a dismissed panel waits only for its X and the key stops its mouse hook`

### R-INV-005
The icons hide when the game leaves the foreground or is minimized, and come back with it.
Source: Denilson 2026-12-01 ("quando eu minimizo o jogo, ele não minimiza o overlay").
Tests: `rust:crates/domain/src/inventory.rs::alt_tab_hides_and_the_return_brings_them_back`, `rust:crates/domain/src/inventory.rs::minimize_and_restore`

### R-INV-006
The inventory layout follows the game window at the player's resolution and offset, at 100% scale.
Source: Denilson 2026-12-12 ("sempre considere 100%... a resolução da tela do jogador").
Tests: `rust:crates/domain/src/inventory.rs::press_place_follows_the_game_window_at_any_resolution_and_offset`, `rust:crates/domain/src/inventory.rs::scales_with_height_on_wide_screens`, `rust:crates/domain/src/inventory.rs::window_offset_on_another_monitor`

### R-INV-007
The inventory key is the player's (any letter, digit, F-key or Tab), and no settings save ever puts an old key back.
Source: Denilson 2026-12-01 and 2026-12-14 (his key is B; it was reset to I).
Tests: `node:src/lib/settingsMerge.test.mjs::a stale copy never puts back the old inventory key`, `node:src/lib/inventoryKey.test.mjs::letters are accepted, upper case`, `rust:src-tauri/src/settings.rs::an_older_file_keeps_its_inventory_key`, `node:src/lib/latestOnly.test.mjs::the first of two quick saves never shows its answer`, `node:src/lib/latestOnly.test.mjs::every settings save caller skips a superseded (null) answer`

### R-INV-008
F10 shows or hides the equipped items' values at once, both ways, and the choice survives a restart.
Source: Denilson 2026-12-12 ("tecla de toggle"; "se eu clico novamente pra exibir, ele não exibe na hora").
Tests: `rust:crates/domain/src/inventory.rs::the_equipped_values_toggle_hides_only_the_equipment_icons`, `rust:crates/domain/src/inventory.rs::equipped_values_off_stays_off_on_every_refresh_and_two_toggles_restore_them`, `rust:crates/hotkey/src/lib.rs::the_equipped_values_toggle_has_a_free_default_and_moves_when_taken`, `rust:src-tauri/src/inventory.rs::values_off_then_on_brings_the_equipped_icons_back`, `node:scripts/shell-guards.test.mjs::a draw with nothing left hides the icons window`

### R-INV-009
An F2 that copied an item from the panel proves the panel is open and brings its icons back.
Source: Denilson 2026-12-14 (icons missing when the inventory opens); change `independent-overlay-windows`.
Tests: `rust:crates/domain/src/inventory.rs::a_press_on_the_panel_proves_it_open`

### R-INV-010
F2 on an equipped item (inventory open) adds it, with its price, to the active character's equipped items, with no click.
Source: Denilson 2026-12-12 ("pode automaticamente já adicioná-lo aos meus itens equipados"); regressed in the 1.0.2 test build (2026-12-14), fixed by change `f2-equipped-always-saves` (default layout, unsure log, the 1.0.2 migration keeping every field).
Tests: `rust:crates/domain/src/capture.rs::rule_f2_on_an_equipped_item_adds_it_to_the_equipped_items`, `rust:crates/domain/src/capture.rs::a_press_on_an_equipment_slot_saves_to_the_active_character`, `rust:crates/domain/src/inventory.rs::a_press_on_an_equipment_slot_is_equipped_there`, `rust:crates/domain/src/inventory.rs::without_a_calibration_the_default_layout_finds_the_equipped_slot`, `rust:crates/domain/src/inventory.rs::presses_in_the_gaps_of_the_default_layout_find_the_slot_next_to_them`, `rust:crates/domain/src/capture.rs::an_equipped_press_while_the_log_is_unsure_saves_to_the_last_active_character`, `rust:crates/domain/src/capture.rs::an_equipped_press_saves_to_the_only_profile_and_asks_only_when_ambiguous`, `rust:crates/domain/src/capture.rs::a_waiting_press_keeps_its_price_and_goes_once_or_never_when_stale`, `rust:src-tauri/src/settings.rs::save_and_load_round_trip`, `node:src/lib/settingsMerge.test.mjs::a screen's save keeps the calibration and every field it did not change`

### R-INV-011
Exactly one price icon per item: an item is remembered at one place, a place shows one icon, and the item under the F2 badge shows no second pill while the badge is up.
Source: Denilson 2026-12-14 ("ele fica com dois ícones em cima!!! arruma esse bug").
Tests: `rust:crates/domain/src/inventory.rs::an_item_priced_by_the_badge_on_screen_gets_one_pill_not_two`, `node:scripts/rules-guards.test.mjs::guard: the inventory icons are drawn through domain::inventory::drawn with the badge on screen`, `rust:crates/domain/src/inventory.rs::a_press_replaces_the_cell_and_the_same_item_elsewhere`, `rust:crates/domain/src/inventory.rs::an_equipped_item_leaves_its_old_cell`, `rust:crates/domain/src/hud_windows.rs::the_same_icons_at_the_same_place_are_drawn_once`

### R-INV-012
With the inventory panel tracked (inventory icons on), an equipped press is saved as gear only while the panel is believed open, or when this press's own Ctrl+C copied the item from a cell or a slot itself; something copyable in the game world where the closed panel would be is never saved as gear (only priced). With the icons off, exiled knows nothing of the panel and an equipped press always saves.
Source: Denilson 2026-12-14 ("Autorizo a trava (Recomendado)"), from QA S1 and R-INV-001/R-INV-009.
Tests: `rust:crates/domain/src/inventory.rs::rule_gear_is_saved_only_with_the_panel_open_or_proven_open`, `rust:crates/domain/src/inventory.rs::only_a_press_on_a_cell_or_a_slot_proves_the_panel_open`, `node:scripts/package-guards.test.mjs::price_check gates the gear save by the panel`

### R-INV-013
Equipped items saved for a character survive closing exiled, the game and a reboot; when the inventory opens again their icons, price tags and details come back. They come from the saved gear (`profiles.json`) the first time the icons draw for the character in a run of the game, with the F2 result saved with the gear (price tag and details; an older file falls back to the saved price, else the captured gear's last price) and nothing searched; an F2 press of the run wins over what was saved, **Clear** stays cleared, and the bag is never restored.
Source: Denilson 2026-12-27 ("sempre que eu fecho o exiled e o jogo, reinicio o pc e abro de novo, parece que ele nao mantem salvo os itens que eu tenho no inventario e nao abre eles novamente (com a tag de precos e a possibilidade de abrir os detalhes delas)").
Tests: `rust:crates/domain/src/inventory.rs::rule_equipped_items_saved_for_a_character_come_back_after_a_restart`, `node:scripts/restore-guards.test.mjs::guard: the icons draw the saved equipment back once per character and run`, `rust:crates/domain/src/capture.rs::rule_the_f2_result_is_saved_with_the_gear_and_old_files_load`, `rust:src-tauri/src/gear.rs::rule_a_saved_f2_result_brings_back_the_price_and_the_details`, `node:scripts/restore-guards.test.mjs::guard: the F2 result is saved with the gear and rebuilds the icon, tag and details`

## Game log and characters

### R-LOG-001
Reading the game log (`Client.txt`) is on by default (1.0.2), can be turned off, and the file is only read: opened read-only and shared, never copied, written, truncated or locked.
Source: Denilson 2026-12-14 ("deixar por padrão a leitura de log habilitada"); ADR 0016.
Tests: `node:scripts/rules-guards.test.mjs::guard: Client.txt is only read, never copied, written or truncated`, `rust:crates/log_watcher/tests/watcher.rs::never_writes_the_file`, `node:scripts/rules-guards.test.mjs::guard: 1.0.2 defaults: game log, price on F2 and trade on; listings, Wealth and Start with Windows as decided`

### R-LOG-002
Never store or log chat, and never other players' names: other players are a one-way tag; only the player's own character name stays on the machine.
Source: change `default-on-log-and-pricing`; spec `game-log` (Só o próprio nome fica salvo).
Tests: `rust:crates/log_watcher/src/parse.rs::chat_cannot_fake_events`, `rust:crates/log_watcher/src/parse.rs::other_players_are_a_tag_never_a_name`, `rust:crates/log_watcher/src/parse.rs::other_system_lines_are_passed_on_and_chat_never_is`, `rust:crates/log_watcher/tests/character_flow.rs::party_members_are_never_saved`, `rust:crates/log_watcher/tests/character_flow.rs::party_member_present_at_login_is_never_written`

### R-LOG-003
A character switch or a new character is detected from the log, and the old character's data never stays on the new one (a new character starts empty).
Source: Denilson 2026-12-02 and 2026-12-12 ("o overlay nunca detecta quando eu troco de personagem"; "arruma um harness pra ISSO NUNCA MAIS QUEBRAR").
Tests: `rust:crates/log_watcher/tests/profile_harness.rs::switch_between_two_known_characters`, `rust:crates/log_watcher/tests/profile_harness.rs::a_new_character_starts_empty`, `rust:crates/log_watcher/tests/watcher.rs::live_switch_forgets_the_old_character_until_the_next_level_up`, `rust:crates/log_watcher/tests/identity.rs::character_swap_forgets_the_old_one`, `rust:crates/log_watcher/tests/character_flow.rs::log_line_to_saved_record_to_status_line`

### R-LOG-004
A party member is never taken for the player; an unknown name is asked about once and never trusted.
Source: spec `game-log` (Membros do grupo não são o jogador, Pergunta única).
Tests: `rust:crates/log_watcher/tests/identity.rs::party_member_level_up_is_never_the_player`, `rust:crates/log_watcher/tests/identity.rs::unknown_name_with_another_player_around_is_asked_once`, `rust:crates/log_watcher/tests/identity.rs::an_unknown_class_is_asked_never_taken`

### R-LOG-005
Saving or picking the character by hand always works, with the log on or off.
Source: Denilson 2026-12-02 ("não consigo mais salvar o personagem").
Tests: `node:src/lib/logCharacter.test.mjs::a typed character is saved with its class and level`, `node:src/lib/logCharacter.test.mjs::picker works with the log off`, `rust:crates/log_watcher/tests/profile_harness.rs::picking_works_with_nobody_known_and_the_next_login_clears_it`

### R-LOG-006
A build belongs to one character: another character's build (or an older league's) is never shown or priced as this one's.
Source: Denilson 2026-12-12 ("a build salva é sempre uma build antiga, de outro personagem").
Tests: `node:src/lib/buildLink.test.mjs::another profile's build is never rendered`, `node:src/lib/buildLink.test.mjs::a switch A → B with a stale A payload still in flight renders nothing`, `rust:crates/log_watcher/tests/profile_harness.rs::an_early_access_character_never_bleeds_into_the_new_league`, `node:src/lib/buildLink.test.mjs::a same-name character's build of another league is never rendered`, `node:src/lib/buildLink.test.mjs::every view passes the league to buildForActive`

### R-LOG-007
The log is fast: a new line is seen in under a second, starting at the end of the file with a bounded backfill, never the whole history.
Source: Denilson 2026-12-12 ("essa solução dos logs... é lenta").
Tests: `rust:crates/log_watcher/tests/watcher.rs::a_new_line_arrives_in_under_a_second_by_polling`, `rust:crates/log_watcher/tests/watcher.rs::starts_at_the_end_without_replaying_history`, `rust:crates/log_watcher/tests/watcher.rs::large_growth_is_capped`

## Guide

### R-GUI-001
A to-do is marked only by the player's click or a live log line in a zone entered live with a confirmed character: entering a new map never shows it as done, and the history read at start never marks.
Source: Denilson 2026-12-12 ("quando eu acesso um mapa, mesmo sendo novo, ele marca como se eu tivesse completado tudo").
Tests: `rust:crates/guide/src/active/tests.rs::the_history_read_at_start_never_marks_a_to_do`, `rust:crates/guide/src/active/tests.rs::a_live_line_counts_only_in_a_zone_entered_live`, `rust:crates/guide/src/active/tests.rs::a_zone_never_completed_shows_every_to_do_unmarked`, `rust:crates/guide/src/active/tests.rs::without_a_known_character_nothing_is_marked`

### R-GUI-002
The guide marks in real time while open (a boss's death line checks it off in the same zone).
Source: Denilson 2026-12-12 ("não atualiza em real-time"; "já derrotei o The Rotten Druid").
Tests: `rust:crates/guide/src/active/tests.rs::a_boss_death_line_checks_the_to_do_off_while_the_zone_stays_the_same`, `rust:crates/guide/src/active/tests.rs::a_real_death_line_checks_the_boss_off_and_its_battle_cries_do_not`

### R-GUI-003
The guide's marks survive a restart and a reinstall, per character.
Source: Denilson 2026-12-12 ("sempre que eu reinstalo, parece que ele reseta o meu guia").
Tests: `rust:crates/guide/src/active/tests.rs::a_restart_keeps_the_marks_and_the_place_and_brings_the_window_back`, `rust:crates/guide/src/active/tests.rs::marks_persist_per_character_through_the_store`, `rust:crates/guide/src/active/tests.rs::a_zone_marked_by_one_character_is_not_marked_for_another`, `rust:crates/guide/src/build_marks.rs::marks_are_per_character_even_on_the_same_build`, `rust:crates/guide/src/build_marks.rs::marks_survive_a_restart_through_the_file_format`, `rust:crates/guide/src/build_marks.rs::legacy_marks_move_to_the_active_character_without_losing_any`

### R-GUI-004
The guide can be checked and unchecked both in the Guide tab and in the in-game window, and each shows the other's change; a click wins over the log.
Source: Denilson 2026-11-30 ("marco a caixinha e não tenho a opção de desmarcar"), 2026-12-12 ("não consigo mais alterar no Guia dentro do overlay").
Tests: `rust:crates/guide/src/active/tests.rs::a_tick_in_the_guide_tab_redraws_the_in_game_window_and_is_kept`, `rust:crates/guide/src/active/tests.rs::a_tick_in_the_in_game_window_shows_in_the_guide_tab`, `rust:crates/guide/src/active/tests.rs::the_guide_tab_checks_and_unchecks_any_zone`, `rust:crates/guide/src/active/tests.rs::a_click_ticks_or_unticks_any_to_do_and_wins_over_the_log`

### R-GUI-005
A guide prompt stays until the player marks it done (✓) or dismisses it (✕), or the log resolves it; it always matches the current zone.
Source: Denilson 2026-12-01 ("some muito rápido... manter até o usuário selecionar").
Tests: `rust:crates/guide/src/active/tests.rs::dismiss_hides_a_prompt_until_the_next_zone_or_level`, `rust:crates/guide/src/active/tests.rs::a_zone_prompt_closes_itself_when_the_log_shows_the_zone_left_forward`, `rust:crates/guide/src/active/tests.rs::the_pill_always_matches_the_current_zone`

### R-GUI-006
A closed zone guide comes back on demand (F7, tray, Guide tab) for the place the player is in.
Source: Denilson 2026-12-12 ("abrir o overlay no guia do mapa... se eu fecho a janela tenho que sair e voltar").
Tests: `rust:crates/guide/src/active/tests.rs::a_closed_zone_guide_comes_back_for_the_zone_the_player_is_in`, `rust:crates/guide/src/active/tests.rs::reopening_ignores_the_cooldown_and_the_category_switches`

### R-GUI-007
Maps show all their notes and content-area reminders, in every language; chat lines never trigger the guide.
Source: Denilson 2026-12-02 ("por que não faz o highlight de TUDO?"), 2026-12-01 (alerts for mapping).
Tests: `rust:crates/guide/src/active/tests.rs::a_map_shows_its_notes_and_content_areas_their_reminder`, `rust:crates/guide/src/active/tests.rs::a_map_tip_comes_in_every_language`, `rust:crates/guide/src/active/tests.rs::chat_lines_never_trigger_anything`, `rust:crates/guide/src/active/data.rs::every_guide_highlight_is_in_all_seven_languages`

### R-GUI-008
One guide prompt at a time: two guide checks at the same moment never both show a prompt, so ✓ and ✕ always act on the pill on screen.
Source: Denilson's 1.0.2 test log (2026-12-14, two prompts shown in the same millisecond); QA B15.
Tests: `rust:crates/guide/src/active/screen.rs::two_pumps_at_once_run_one_after_the_other`

## Overlay windows

### R-WIN-001
Every overlay window (badge, toast, inventory icons, guide, character question, main overlay) shows and hides on its own; none hides another, with one exception: the open main overlay (F3) hides the guide window, the "Which character?" question and the F2 badge, and the guide and the question come back when it closes; the toasts and the inventory icons stay independent of it.
Source: Denilson 2026-12-13 ("Ideal seria que tudo fosse independente"); 2026-12-14 ("Autorizo a exceção (Recomendado)": overlay principal aberto esconde guia pequeno, pergunta e badge do F2); change `independent-overlay-windows`.
Tests: `node:src/lib/hudWindows.test.mjs::the HUD windows are Rust's surfaces`, `node:src/lib/hudWindows.test.mjs::each HUD window is declared like the first one`, `rust:src-tauri/src/hud.rs::every_window_opens_and_closes_on_its_own`, `rust:crates/domain/src/hud_windows.rs::the_open_overlay_hides_the_badge_the_guide_and_the_question_only`, `rust:crates/domain/src/hud_windows.rs::the_guide_waits_for_the_overlay_and_the_question`, `node:scripts/package-guards.test.mjs::opening the overlay hides only the windows that give way to it`

### R-WIN-002
The overlay follows the game: it shows only while the game runs, hides on minimize and brings back only what was showing, without focus.
Source: Denilson 2026-12-01 ("quando eu minimizo o jogo, ele não minimiza o overlay"); changes `overlay-follows-game`, `overlay-follows-minimize`.
Tests: `rust:crates/domain/src/lifecycle.rs::a_minimize_hides_what_was_showing_and_a_restore_brings_back_only_that`, `rust:crates/domain/src/lifecycle.rs::a_restore_leaves_out_what_went_away_while_minimized`, `rust:crates/domain/src/lifecycle.rs::starts_waiting_and_the_first_sighting_starts_the_game`, `rust:crates/domain/src/lifecycle.rs::the_game_ends_only_after_misses_in_a_row`

## Hotkeys

### R-KEY-001
Default hotkeys never use keys players move or cast with (WASD, D, E, the number row, Space, the left-hand cluster, PoE 2 bindings): F2 select item, F3 show/hide, F4 click-through, F6 vendor search, F7 zone guide, F10 equipped values.
Source: Denilson 2026-11-30 ("Evite a tecla D... EVITE TECLAS QUE O USUÁRIO PODE UTILIZAR PRA MOVER"); ADR 0008.
Tests: `rust:crates/hotkey/src/lib.rs::defaults_are_valid_distinct_and_without_warnings`, `rust:crates/hotkey/src/lib.rs::the_fallback_keys_are_free_of_errors_and_warnings`, `rust:crates/hotkey/src/shortcut.rs::defaults_and_free_keys_have_no_warning`

### R-KEY-002
The player may still pick any key, gameplay keys with a warning; only unsafe keys are refused (Ctrl+C, Windows key, Enter, Esc, clipboard shortcuts).
Source: Denilson 2026-11-30 ("lançar um atalho padrão e permitir o usuário configurar").
Tests: `rust:crates/hotkey/src/lib.rs::movement_keys_are_the_players_call`, `rust:crates/hotkey/src/shortcut.rs::movement_keys_warn_but_the_player_may_use_them`, `rust:crates/hotkey/src/shortcut.rs::clipboard_windows_and_game_critical_keys_are_rejected`, `rust:crates/hotkey/src/lib.rs::c_is_refused_for_the_price_check_only`

### R-KEY-003
Old default hotkeys move to the new defaults, and the player's own choices are kept.
Source: spec `hotkeys` (Migração dos padrões antigos).
Tests: `rust:crates/hotkey/src/lib.rs::old_defaults_move_to_the_new_ones`, `rust:crates/hotkey/src/lib.rs::migration_keeps_custom_choices`, `rust:crates/hotkey/src/lib.rs::sanitized_keeps_valid_choices_and_warnings`

## Build, build cost and Wealth

### R-BLD-001
Build cost searches run only on the "Price this build" click, one at a time under the limiter, cancellable, without retries; the last result is saved and restored per build and league.
Source: ADR 0006; Denilson 2026-11-30 ("o build cost não fica salvo").
Tests: `rust:crates/pricing/src/build_cost/tests.rs::cancel_stops_before_the_next_search`, `rust:crates/pricing/src/build_cost/tests.rs::a_rate_limit_refusal_stops_the_run`, `rust:crates/pricing/src/build_cost/tests.rs::pricing_again_uses_the_cache`, `rust:crates/pricing/src/build_cost/saved.rs::round_trip_and_lookup_per_league`

### R-BLD-002
"Price missing only" prices just what is still missing; "Re-price all" starts over.
Source: Denilson 2026-11-30 ("opção de precificar apenas o que não foi precificado ainda").
Tests: `rust:crates/pricing/src/build_cost/tests.rs::price_missing_only_resumes_a_stopped_run_after_a_restart`, `rust:crates/pricing/src/build_cost/tests.rs::re_price_all_ignores_the_last_result`, `rust:crates/pricing/src/build_cost/tests.rs::a_last_result_of_another_league_is_not_reused`

### R-BLD-003
Budget, recommended and ideal are three distinct, ordered tiers, each with its own total; one is never lowered to another, and doubtful prices are shown but never summed.
Source: Denilson 2026-12-01 and 2026-12-02 ("Budget mais caro do que recommended e ideal?"; "CONTINUA IDÊNTICO").
Tests: `rust:crates/pricing/src/build_cost/tests.rs::tiers_are_never_lowered_to_another_tier`, `rust:crates/pricing/src/build_cost/tests.rs::test17_tiers_are_never_collapsed_to_the_common_slots`, `rust:crates/pricing/src/build_cost/tests/sanity.rs::realistic_listings_give_three_distinct_ordered_tiers`, `rust:crates/pricing/src/build_cost/tests.rs::doubtful_prices_are_marked_and_left_out`

### R-WLT-001
Wealth shows only the selected league (leagues never mix), in League and Character views, the Character view never showing another profile's gear.
Source: Denilson 2026-12-01 ("mostrando wealth de outras ligas"); change `wealth-per-league`.
Tests: `rust:crates/pricing/src/wealth.rs::leagues_never_mix`, `node:src/lib/wealthScope.test.mjs::the character view shows only the active profile's own gear`, `node:src/lib/wealthScope.test.mjs::the character view is empty in the neutral state or for an unknown character`

### R-WLT-002
The gear in Wealth is the value of the equipped items, never the build's target price; the total can be shown in Exalted or Divine Orbs.
Source: Denilson 2026-11-30 (income chart), 2026-12-01 ("trocar entre exalteds e divines").
Tests: `rust:crates/pricing/src/wealth.rs::wealth_gear_is_the_sum_of_the_equipped_slots`, `rust:crates/pricing/src/wealth.rs::old_snapshots_drop_the_build_price_as_gear`, `rust:crates/pricing/src/units.rs::converts_between_units`

### R-VEN-001
The vendor search filters exactly the build's item classes (a crossbow build never matches wands or spears) and stays within the game's 250-character limit.
Source: Denilson 2026-11-30 ("no meu mercenário de crossbow, ele tava filtrando até mesmo wands e lanças").
Tests: `rust:crates/upgrades/tests/vendor.rs::a_crossbow_build_never_matches_other_weapon_classes`, `rust:crates/upgrades/tests/vendor.rs::a_large_build_stays_within_the_game_limit_by_priority`

## Crafting

### R-CRF-001
Any item can be crafted, not only the build's: a custom item from any base, flasks and charms (magic only), waystones and tablets.
Source: Denilson 2026-11-30 ("e se eu quiser fazer um item custom?"), 2026-12-01 (flask craft).
Tests: `rust:crates/crafting/tests/custom.rs::the_catalog_lists_classes_and_bases`, `rust:crates/crafting/tests/custom.rs::the_pool_follows_the_base_and_the_item_level`, `rust:crates/crafting/tests/more_classes.rs::the_reported_flask_is_plannable`, `rust:crates/crafting/tests/more_classes.rs::magic_only_caps_and_methods_are_respected`

### R-CRF-002
A craft target can be broadened (at least N of a set of mods, e.g. any resistance), each mod filling one slot.
Source: Denilson 2026-12-01 ("deixar mais abrangente alguns mods, como os de resistência").
Tests: `rust:crates/crafting/tests/flexible.rs::a_broader_target_is_never_more_expensive_than_a_narrower_one`, `rust:crates/crafting/tests/flexible.rs::a_mod_counts_for_one_slot_never_two`, `rust:crates/crafting/tests/flexible.rs::presets_come_from_the_pool_tags`

## Telemetry and privacy

### R-TEL-001
Nothing is sent before the player's explicit click: installing is never consent; the first-run screen offers one-click "Aceitar tudo", plus "Escolher" and "Agora não"; telemetry and every sharing setting of the assistant are off until then.
Source: Denilson 2026-11-30 ("Fazemos opcional"), 2026-12-14 ("deixe sempre tudo marcado como sim"), confirmed by Denilson 2026-12-13 in a structured question ("Um clique, Aceitar tudo (Recomendado)"): one-click consent, never the install (LGPD/GDPR); change `one-click-consent` (archived 2026-12-13).
Tests: `rust:crates/domain/src/telemetry.rs::off_by_default`, `rust:crates/domain/src/telemetry.rs::enabled_without_acceptance_sends_nothing`, `rust:crates/domain/src/telemetry.rs::accept_all_turns_on_every_offered_type_with_the_terms_version`, `rust:crates/domain/src/telemetry.rs::accepting_nothing_is_not_consent`, `rust:crates/telemetry/src/lib.rs::enabled_without_accepting_the_terms_sends_nothing`, `node:src/lib/consent.test.mjs::first run with telemetry off: asked`, `node:scripts/rules-guards.test.mjs::guard: installing is never consent; telemetry waits for the click`, `node:scripts/rules-guards.test.mjs::guard: telemetry and every assistant sharing setting are off by default`

### R-TEL-002
Consent is per data type and revocable per type; a revoked type's queued events are dropped.
Source: spec `usage-telemetry` (Consentimento separado por tipo de dado).
Tests: `rust:crates/domain/src/telemetry.rs::each_type_is_allowed_only_by_its_own_toggle`, `rust:crates/domain/src/telemetry.rs::not_now_then_one_type_in_settings_allows_only_that_type`, `rust:crates/telemetry/src/lib.rs::a_revoked_type_is_dropped_from_a_queued_batch_and_off_clears_everything`

### R-TEL-003
New terms ask again: an old consent sends nothing until the new terms are accepted.
Source: spec `usage-telemetry` (Termos novos perguntam de novo).
Tests: `rust:crates/domain/src/telemetry.rs::terms_v1_consent_asks_again`, `rust:crates/telemetry/src/lib.rs::terms_v1_consent_queues_no_events_until_accepted_again`, `node:src/lib/consent.test.mjs::terms changed under an old consent: asked again, even after an answer`

### R-TEL-004
Telemetry events are enums and numbers only: never account or character names, chat, item text, clipboard text or player names.
Source: CLAUDE.md non-negotiables; Denilson 2026-12-01 ("trackear tudo... quando as telemetrias estão habilitadas").
Tests: `rust:crates/domain/src/telemetry/events.rs::events_are_enums_and_numbers_only`, `rust:crates/domain/src/telemetry/events.rs::the_allowlist_rejects_text`, `rust:crates/telemetry/src/record.rs::rare_record_has_no_name_and_no_values`, `rust:crates/telemetry/src/lib.rs::events_batch_with_their_consent_and_never_the_character_name`, `rust:crates/telemetry/src/gameplay.rs::nothing_that_comes_out_holds_a_name_or_zone_text`, `node:src/lib/i18n/consentText.test.mjs::the English consent is pseudonymous and names the per-character ID`

### R-TEL-005
The player can turn telemetry off and ask for deletion by the pseudonymous installation id; turning off drops the queue.
Source: spec `usage-telemetry` (Exclusão por id de instalação).
Tests: `rust:crates/domain/src/telemetry.rs::turning_off_and_forgetting`, `rust:crates/telemetry/src/client.rs::deletion_posts_the_install_id`, `rust:crates/telemetry/src/lib.rs::forgetting_drops_the_character_ids`

### R-TEL-006
The assistant searches trade at most once per player message and only with its setting on; the level, zone and passives reach the AI provider only with their own opt-ins.
Source: ADR 0009; spec `agent-tools`.
Tests: `rust:crates/domain/src/tools.rs::one_trade_permit_per_message_at_most`, `rust:crates/domain/src/tools.rs::no_trade_permit_unless_both_settings_are_on`, `rust:crates/domain/src/tools.rs::progress_permit_only_with_both_settings_and_for_progress_tools`, `rust:crates/domain/src/tools.rs::passive_changes_leave_only_through_their_own_permit`, `rust:crates/agent/src/tests.rs::second_trade_search_in_one_message_is_refused`

## UI and design

### R-UI-001
Numeric fields hold only numbers: text cannot be typed in, a paste is cleaned, and a value is never NaN.
Source: Denilson 2026-12-02 ("consigo incluir textos em campos numéricos... tá faltando um monkey test").
Tests: `node:src/lib/numberInput.test.mjs::only digits stay in a whole-number field`, `node:src/lib/numberInput.test.mjs::parse never gives NaN`, `monkey:scripts/monkey.mjs::after blur`

### R-UI-002
A monkey test clicks and types through every view: no NaN, undefined or [object Object] on screen, nothing wider than the window, no uncaught error.
Source: Denilson 2026-12-02 ("monkey test ou monkey harness").
Tests: `monkey:scripts/monkey.mjs::visible text has`, `monkey:scripts/monkey.mjs::px viewport`, `monkey:scripts/monkey.mjs::uncaught: `

### R-UI-003
Every user-facing string goes through `t()` and exists in all 7 languages (en, pt-BR, es, ru, zh-CN, ja, ko).
Source: Denilson 2026-11-30 ("vamos incluir multi idiomas").
Tests: `node:src/lib/i18n/i18n.test.mjs::${code} has exactly the English keys`, `node:src/lib/i18n/i18n.test.mjs::${code} keeps every placeholder`, `node:src/lib/i18n/i18n.test.mjs::${code} has no empty text`, `node:src/lib/i18n/reasonCodes.test.mjs::every pricing error text has a catalog code`, `node:src/lib/i18n/reasonCodes.test.mjs::a failed build cost tier and the craft amounts go through t()`

### R-UI-004
One visual standard in every screen (DESIGN.md v2): theme tokens only, Lucide icons only, no hard-coded colours or legacy sizes.
Source: Denilson 2026-12-01 ("todo o UI do overlay tivesse o mesmo padrão"), 2026-12-12 ("declarar regras de design... para os futuros agentes").
Tests: `node:scripts/design-lint.test.mjs::the repository passes with no finding and no stale allowlist entry`, `node:scripts/design-lint.test.mjs::hard-coded colours are caught; tokens, entities and comments are not`

### R-UI-005
In-game text is never cut: a toast wraps in a box larger than one line in every language, and the guide window and the "Which character?" question start at the size they are drawn; the Settings tabs fit every language.
Source: Denilson 2026-12-12 ("fonte minúscula") and the 1.0.2 test (2026-12-14, cut toasts in ru/es/pt-BR); QA B12, B14, S5.
Tests: `node:scripts/hud-toast-fit.test.mjs::the toast is drawn at its own size and its words wrap, never cut`, `node:scripts/hud-toast-fit.test.mjs::the longest toast of every language fits the box on three lines`, `node:scripts/hud-window-start.test.mjs::the question starts as wide as it is drawn`, `node:scripts/hud-window-start.test.mjs::the guide pill and panel start at least as wide as their CSS`, `node:src/lib/settings/tabsFit.test.mjs::no section label has a word longer than a tab, in any language`

### R-UI-006
Nothing loads forever: the summary, upgrades and Character tab reads have a time limit and show the failure with "Try again".
Source: Denilson 2026-12-12 ("Loading..." forever); QA blocker #25.
Tests: `node:src/lib/bounded.test.mjs::a call that never answers ends in a timeout`, `node:src/lib/gearLoad.test.mjs::a get_gear that never answers ends in a timeout the tab can show`, `node:src/lib/gearLoad.test.mjs::the Character tab shows the failure with Try again before Loading`

### R-UI-007
The consent screen keeps the keyboard: Tab stays inside it and the overlay behind it cannot be reached while it shows.
Source: 1.0.2 blocker review (2026-12-14, consent focus not trapped).
Tests: `node:src/lib/focusTrap.test.mjs::Tab wraps from the last control to the first, Shift+Tab from the first to the last`, `node:src/lib/focusTrap.test.mjs::everything beside the modal is inert while it shows, and gets its own state back`, `node:src/lib/focusTrap.test.mjs::the consent screen uses the modal and sits beside the overlay's content`

### R-DESIGN-001
Every overlay surface follows the main window's design system, the in-game HUD included (guide window, inventory price icons, eye badge, toast, character picker): same tokens, components, fonts, header and eye logo, pill and icon buttons, and cards.
Source: Denilson 2026-12-13 ("EM HIPÓTESE ALGUMA QUEBRE O DESIGN"); 2026-12-14 ("a telinha de guia não segue os padrões das demais telas").
Tests: `node:scripts/hud-design.test.mjs::the shared primitives exist in theme.css and the main window uses them`, `node:scripts/hud-design.test.mjs::every HUD surface uses the main window's primitives, not a lookalike`, `node:scripts/hud-design.test.mjs::the eye is never clipped to a circle and no HUD panel hand-rolls the card surface`

### R-DESIGN-002
Overlay text is legible and never below the minimum font size; the inventory price icons are readable at game resolution.
Source: Denilson 2026-12-13 ("EM HIPÓTESE ALGUMA QUEBRE O DESIGN"); 2026-12-12 ("fonte minúscula").
Tests: `node:scripts/hud-design.test.mjs::HUD text is never below 14 px and only uses the shared type tokens`, `node:scripts/hud-design.test.mjs::the guide window's body is at the main window's body size`, `node:scripts/hud-design.test.mjs::the guide window measures at its own width and tinted badges stay opaque over the game`

### R-SITE-001
Any visual change to the app (UI, HUD, icons, windows, layouts, on-screen text) updates the site (delehner/exiled-site, exiledoverlay.com) in the same release package: guides, screenshots in all 7 languages and every affected page. The release PR names the site PR as `Site: delehner/exiled-site#<n>`.
Source: Denilson 2026-12-13 ("NUNCA ESQUECE DE MUDAR O SITE QUANDO MEXER EM ALGO VISUAL").
Tests: `node:scripts/check-site-update.test.mjs::a release with a visual change and no site PR fails`, `node:scripts/check-site-update.test.mjs::the site PR in the PR body or in the new CHANGELOG section passes`, `node:scripts/check-site-update.test.mjs::a change to the app's windows counts as visual`

## Release and the rules themselves

### R-REL-001
Versioning: MAJOR = a big change to the overlay, MINOR = a new PoE 2 league, PATCH = adjustments and fixes within a league (a `feat:` within a league is still a PATCH); every manifest carries the same version.
Source: Denilson 2026-12-12 ("Major é para mudanças grandes no overlay, minor para novas ligas e patches para ajustes").
Tests: `node:scripts/rules-guards.test.mjs::guard: the version is the same in every manifest and the versioning policy is written down`

### R-REL-002
Every rule here has an automated test that exists, and a rule or a listed test changes or goes only with Denilson's explicit authorization (commit trailer).
Source: Denilson 2026-12-14 ("ESCREVE TODAS AS REGRAS... FAZ ISSO VIRAR HARNESS"); 2026-12-13 (business rules change only with his explicit authorization).
Tests: `node:scripts/rules.test.mjs::every rule has a test and every listed test exists`, `node:scripts/rules.test.mjs::a changed or removed rule or listed test needs the authorization trailer`, `node:scripts/rules.test.mjs::adding a rule or a test needs no trailer`
