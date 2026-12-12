<script lang="ts">
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { LucideName } from "./ui/lucide";
  import { navigate } from "./nav.svelte";
  import Hint from "./Hint.svelte";
  import { t } from "./i18n/index.svelte";
  // The assistant chat (plan, Phase 5; ADR 0009). Runs only when the player sends a
  // message: nothing here sends one on its own (a pre-filled prompt waits for Send).
  // Answers stream in (`agent-message`); each tool the assistant used is listed under the
  // answer with where its numbers come from (`agent-tool`). Text is shown as plain text.
  import { invoke } from "@tauri-apps/api/core";
  import { track } from "./telemetry";
  import { listen } from "@tauri-apps/api/event";
  import type { PriceOrigin } from "./domain";
  import { SETTINGS_EVENT, type Settings } from "./types";

  interface Props {
    /** Pre-fills the message box (never sent without a click). */
    prompt?: string;
    /** Kept for App's call; the empty state opens Ajustes › IA itself (navigate). */
    onopensettings: () => void;
  }

  let { prompt = "" }: Props = $props();

  /** Mirrors `agent::ToolReport`. */
  interface ToolReport {
    name: string;
    network: "local" | "aggregated" | "trade" | null;
    ok: boolean;
    error: string | null;
    origins: PriceOrigin[];
  }

  /** Mirrors `agent::AgentReply` (src-tauri/src/agent.rs). */
  interface AgentReply {
    text: string;
    tools: ToolReport[];
    stop: "end_turn" | "max_tokens" | "refusal" | "other";
  }

  interface Line {
    role: "user" | "assistant";
    text: string;
    tools: ToolReport[];
    note?: string;
    error?: boolean;
  }

  let lines = $state<Line[]>([]);
  let input = $state("");
  let running = $state(false);
  let hasKey = $state<boolean | null>(null);
  let settings = $state<Settings | null>(null);
  let list = $state<HTMLElement | null>(null);

  $effect(() => {
    input = prompt;
  });

  $effect(() => {
    invoke<{ role: "user" | "assistant"; text: string }[]>("get_agent_history")
      .then((h) => {
        if (!lines.length) lines = h.map((l) => ({ ...l, tools: [] }));
      })
      .catch((e) => console.warn("could not read the chat", e));
    invoke<boolean>("has_api_key")
      .then((h) => (hasKey = h))
      .catch(() => (hasKey = false));
    invoke<Settings>("get_settings")
      .then((s) => (settings = s))
      .catch((e) => console.warn("could not read settings", e));
    const onSettings = (e: Event) => {
      settings = (e as CustomEvent<Settings>).detail;
      invoke<boolean>("has_api_key").then((h) => (hasKey = h));
    };
    window.addEventListener(SETTINGS_EVENT, onSettings);
    const unlisten = [
      listen<{ kind: "delta"; text: string }>("agent-message", (e) => {
        const last = lines.at(-1);
        if (running && last?.role === "assistant") last.text += e.payload.text;
      }),
      listen<ToolReport>("agent-tool", (e) => {
        const last = lines.at(-1);
        if (running && last?.role === "assistant") last.tools.push(e.payload);
      }),
    ];
    return () => {
      window.removeEventListener(SETTINGS_EVENT, onSettings);
      unlisten.forEach((p) => p.then((f) => f()));
    };
  });

  $effect(() => {
    // Follow the answer as it streams.
    void lines.at(-1)?.text;
    list?.scrollTo({ top: list.scrollHeight });
  });

  async function send() {
    const message = input.trim();
    if (!message || running) return;
    running = true;
    input = "";
    lines.push({ role: "user", text: message, tools: [] });
    lines.push({ role: "assistant", text: "", tools: [] });
    const answer = lines[lines.length - 1];
    // Telemetry: how many questions this chat has had, never what was asked.
    track({ type: "assistant_used", turns: Math.min(1000, lines.filter((l) => l.role === "user").length) });
    try {
      const reply = await invoke<AgentReply>("agent_send", { message });
      // The full answer (the streamed text also holds text written before tool calls).
      if (!answer.text.trim()) answer.text = reply.text;
      answer.tools = reply.tools;
      if (reply.stop === "max_tokens") answer.note = t("agent.cutOff");
      if (reply.stop === "refusal") answer.note = t("agent.refusal");
    } catch (e: unknown) {
      answer.text = String(e);
      answer.error = true;
      if (!answer.text.startsWith("cancelled")) {
        input = message;
        track({ type: "error_shown", code: "assistant" });
      }
    } finally {
      running = false;
    }
  }

  function stop() {
    invoke("agent_cancel");
  }

  async function newChat() {
    try {
      await invoke("agent_reset");
      lines = [];
    } catch (e) {
      console.warn("could not reset the chat", e);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      send();
    }
  }

  const ORIGIN: Record<PriceOrigin, () => string> = {
    poe2scout: () => "poe2scout",
    trade: () => t("quote.tradeSite"),
    craft_estimate: () => t("upgrades.craftEstimate"),
  };
  const NETWORK: Record<string, () => string> = {
    local: () => t("agent.local"),
    aggregated: () => "poe2scout",
    trade: () => t("quote.tradeSite"),
  };

  function toolLabel(tool: ToolReport) {
    const where = tool.origins.length
      ? tool.origins.map((o) => ORIGIN[o]()).join(", ")
      : tool.network
        ? NETWORK[tool.network]()
        : "";
    return where ? `${tool.name} · ${where}` : tool.name;
  }

  const SUGGESTIONS = ["agent.suggest.upgrade", "agent.suggest.craft", "agent.suggest.spend"] as const;
  let box = $state<HTMLTextAreaElement | null>(null);
  function suggest(text: string) {
    input = text;
    box?.focus();
  }
  const NETWORK_ICON: Record<string, LucideName> = { local: "circle-check", aggregated: "layers", trade: "globe" };
  const NETWORK_TONE: Record<string, "good" | "" | "amber"> = { local: "good", aggregated: "", trade: "amber" };
  /** No key yet: straight to Ajustes › IA (the key's section), not the settings' first page. */
  function openKeySettings() {
    navigate({ view: "settings", section: "assistant" });
  }

  const sharing = $derived((settings?.assistant_share_progress || settings?.assistant_share_passives) && settings?.log_enabled);
</script>

<section class="agent" aria-label={t("app.tab.agent")}>
  <!-- Status as one row of badges with icons (no stacked uppercase chips). -->
  <div class="status">
    {#if hasKey === false}
      <span class="x-badge red"><LucideIcon name="key-round" size={16} />{t("agent.chip.noKey")}</span>
    {:else if hasKey}
      <span class="x-badge good"><LucideIcon name="key-round" size={16} />{t("agent.chip.keySet")}</span>
    {/if}
    {#if settings}
      <span class="x-badge" class:amber={settings.trade_enabled}><LucideIcon name="search" size={16} />{settings.trade_enabled ? t("agent.chip.tradeOn") : t("agent.chip.tradeOff")}</span>
      <span class="x-badge" class:amber={sharing}><LucideIcon name="map" size={16} />{sharing ? t("agent.chip.shared") : t("agent.chip.notShared")}</span>
    {/if}
  </div>

  {#if hasKey === false}
    <!-- Empty state like Preço's (B-preco-vazio): one icon, one line, one way forward. -->
    <div class="x-card empty">
      <LucideIcon name="bot" size={44} stroke={1.5} />
      <p class="el">{t("agent.ownKey")}</p>
      <button type="button" class="x-chip tap" onclick={openKeySettings}><LucideIcon name="key-round" size={18} />{t("agent.addKey.short")}</button>
    </div>
  {:else}
    <p class="sent"><LucideIcon name="signal" size={16} /><span>{sharing ? t("agent.sentWithProgress.short") : t("agent.sent.short")}</span> <Hint tip={sharing ? t("agent.sentWithProgress") : t("agent.sent")} name={t("common.moreInfo")} /></p>
  {/if}

  {#if !lines.length && hasKey}
    <ul class="suggest" aria-label={t("agent.suggest.label")}>
      {#each SUGGESTIONS as key}
        <li><button type="button" class="x-chip" onclick={() => suggest(t(key))}><LucideIcon name="message-square" size={18} />{t(key)}</button></li>
      {/each}
    </ul>
  {/if}

  <div class="lines" bind:this={list} aria-live="polite">
    {#each lines as line, i (i)}
      <div class="line {line.role}" class:error={line.error}>
        {#if line.role === "assistant" && !line.text && running && i === lines.length - 1}
          <span class="muted"><span class="spin" aria-hidden="true"></span>{t("agent.thinking")}</span>
        {:else}
          <p>{line.text}</p>
        {/if}
        {#if line.tools.length}
          <ul class="tools" aria-label={t("agent.tools")}>
            {#each line.tools as tool}
              <li class="x-badge {tool.ok ? (NETWORK_TONE[tool.network ?? ''] ?? '') : 'red'}" title={tool.error ?? ""}>
                <LucideIcon name={tool.ok ? (NETWORK_ICON[tool.network ?? ""] ?? "layers") : "x"} size={16} />{toolLabel(tool)}
              </li>
            {/each}
          </ul>
        {/if}
        {#if line.note}<p class="muted">{line.note}</p>{/if}
      </div>
    {/each}
  </div>

  {#if hasKey !== false}
    <div class="compose">
      <textarea
        bind:this={box}
        bind:value={input}
        onkeydown={onKey}
        rows="3"
        maxlength="4000"
        aria-label={t("agent.placeholder")}
        placeholder={t("agent.placeholder")}
      ></textarea>
      {#if running}
        <button type="button" class="x-chip tap stop" onclick={stop}><LucideIcon name="square" size={18} />{t("agent.stop")}</button>
      {:else}
        <button type="button" class="x-btn" onclick={send} disabled={!input.trim()}><LucideIcon name="send" size={20} />{t("agent.send")}</button>
      {/if}
      {#if lines.length && !running}
        <button type="button" class="x-chip tap new" onclick={newChat}><LucideIcon name="plus" size={18} />{t("agent.newChat")}</button>
      {/if}
    </div>
  {/if}
</section>

<style>
  .agent {
    display: flex;
    flex-direction: column;
    gap: var(--gap-3);
    font-size: var(--fs-body);
  }
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: var(--gap-3);
    padding: var(--gap-5) var(--gap-4);
    text-align: center;
    border-color: var(--primary);
  }
  .empty > :global(svg) {
    color: var(--primary-strong);
  }
  .el {
    margin: 0;
    font-size: var(--fs-label);
    color: var(--text);
  }
  .tap {
    min-height: var(--tap);
  }
  .sent {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .sent > :global(svg) {
    flex: none;
    color: var(--amber);
  }
  .muted {
    margin: 0;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .lines {
    max-height: 340px;
    overflow-y: auto;
    user-select: text;
  }
  .lines:empty {
    display: none;
  }
  .line {
    margin: var(--gap-2) 0;
    padding: var(--gap-2) var(--gap-3);
    border-radius: var(--card-radius);
  }
  .line p {
    margin: 0;
    white-space: pre-wrap;
  }
  .line.user {
    background: var(--surface);
    border: 1px solid var(--line);
  }
  .line.error p {
    color: var(--red);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-1);
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0;
  }
  .suggest {
    display: grid;
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .suggest .x-chip {
    min-height: var(--tap);
    font-size: var(--fs-body);
    text-align: left;
  }
  .spin {
    display: inline-block;
    width: 0.7em;
    height: 0.7em;
    margin-right: 6px;
    border: 2px solid var(--line-strong);
    border-top-color: var(--primary-strong);
    border-radius: 50%;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .compose {
    display: grid;
    gap: var(--gap-2);
  }
  .compose textarea {
    width: 100%;
    min-height: 88px;
    font-size: var(--fs-body);
  }
  .stop {
    justify-self: start;
    color: var(--red);
  }
  .new {
    justify-self: center;
  }
  button:disabled,
  textarea:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
