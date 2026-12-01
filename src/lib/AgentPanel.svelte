<script lang="ts">
  import IconAction from "./ui/IconAction.svelte";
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
  import Chip from "./ui/Chip.svelte";
  import { isPending, undo } from "./undo.svelte";

  interface Props {
    /** Pre-fills the message box (never sent without a click). */
    prompt?: string;
    onopensettings: () => void;
  }

  let { prompt = "", onopensettings }: Props = $props();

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
  let keySaved = $state<boolean | null>(null);
  // A key whose removal can still be undone is treated as removed (src/lib/undo.svelte.ts).
  const hasKey = $derived(keySaved && isPending("api-key") ? false : keySaved);
  $effect(() => {
    if (undo.revision) invoke<boolean>("has_api_key").then((h) => (keySaved = h)).catch(() => {});
  });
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
      .then((h) => (keySaved = h))
      .catch(() => (keySaved = false));
    invoke<Settings>("get_settings")
      .then((s) => (settings = s))
      .catch((e) => console.warn("could not read settings", e));
    const onSettings = (e: Event) => {
      settings = (e as CustomEvent<Settings>).detail;
      invoke<boolean>("has_api_key").then((h) => (keySaved = h));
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
  const NETWORK_GLYPH: Record<string, string> = { local: "●", aggregated: "◆", trade: "▲" };
  const NETWORK_TONE: Record<string, "ok" | "info" | "warn"> = { local: "ok", aggregated: "info", trade: "warn" };

  const sharing = $derived((settings?.assistant_share_progress || settings?.assistant_share_passives) && settings?.log_enabled);
</script>

<section class="agent" aria-label={t("app.tab.agent")}>
  <div class="status">
    {#if hasKey === false}
      <Chip tone="error" glyph="×">{t("agent.chip.noKey")}</Chip>
      <button class="link" onclick={onopensettings}>{t("agent.addKey")}</button>
      <Hint tip={t("agent.ownKey")} />
    {:else if hasKey}
      <Chip tone="ok" glyph="✓">{t("agent.chip.keySet")}</Chip>
    {/if}
    {#if settings}
      <Chip tone={settings.trade_enabled ? "warn" : "ok"} glyph={settings.trade_enabled ? "▲" : "●"}
        >{settings.trade_enabled ? t("agent.chip.tradeOn") : t("agent.chip.tradeOff")}</Chip
      >
      <Chip tone={sharing ? "warn" : "ok"} glyph={sharing ? "▲" : "●"}>{sharing ? t("agent.chip.shared") : t("agent.chip.notShared")}</Chip>
    {/if}
  </div>
  <p class="sent">{sharing ? t("agent.sentWithProgress.short") : t("agent.sent.short")} <Hint tip={sharing ? t("agent.sentWithProgress") : t("agent.sent")} name={t("common.moreInfo")} /></p>

  {#if !lines.length && hasKey}
    <ul class="suggest" aria-label={t("agent.suggest.label")}>
      {#each SUGGESTIONS as key}
        <li><button type="button" onclick={() => suggest(t(key))}>{t(key)}</button></li>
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
              <li title={tool.error ?? ""}>
                <Chip tone={tool.ok ? (NETWORK_TONE[tool.network ?? ""] ?? "info") : "error"} glyph={tool.ok ? (NETWORK_GLYPH[tool.network ?? ""] ?? "◆") : "×"}
                  >{toolLabel(tool)}</Chip
                >
              </li>
            {/each}
          </ul>
        {/if}
        {#if line.note}<p class="muted">{line.note}</p>{/if}
      </div>
    {/each}
  </div>

  <div class="compose">
    <textarea
      bind:this={box}
      bind:value={input}
      onkeydown={onKey}
      rows="2"
      maxlength="4000"
      placeholder={t("agent.placeholder")}
      disabled={hasKey === false}
    ></textarea>
    {#if running}
      <IconAction icon="stop" tone="danger" label={t("agent.stop")} onclick={stop} />
    {:else}
      <button class="primary" onclick={send} disabled={!input.trim() || hasKey === false}>{t("agent.send")}</button>
    {/if}
  </div>
  {#if lines.length && !running}
    <IconAction icon="plus" label={t("agent.newChat")} onclick={newChat} />
  {/if}
</section>

<style>
  .agent {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .sent,
  .muted {
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .lines {
    max-height: 340px;
    overflow-y: auto;
    user-select: text;
  }
  .line {
    margin: 4px 0;
    padding: 4px 6px;
    border-radius: var(--radius);
  }
  .line p {
    margin: 0;
    white-space: pre-wrap;
  }
  .line.user {
    background: var(--surface);
  }
  .line.error p {
    color: var(--danger);
  }
  .tools {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
  }
  .status {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .suggest {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .suggest button {
    padding: 4px 12px;
    border-radius: var(--radius-sm);
    font-size: var(--fs-sm);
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
    display: flex;
    gap: 6px;
    align-items: flex-end;
  }
  button:disabled,
  textarea:disabled {
    opacity: 0.5;
    cursor: default;
  }
</style>
