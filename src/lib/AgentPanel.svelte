<script lang="ts">
  // The assistant chat (plan, Phase 5; ADR 0009). Runs only when the player sends a
  // message: nothing here sends one on its own (a pre-filled prompt waits for Send).
  // Answers stream in (`agent-message`); each tool the assistant used is listed under the
  // answer with where its numbers come from (`agent-tool`). Text is shown as plain text.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import type { PriceOrigin } from "./domain";
  import { SETTINGS_EVENT, type Settings } from "./types";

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
    try {
      const reply = await invoke<AgentReply>("agent_send", { message });
      // The full answer (the streamed text also holds text written before tool calls).
      if (!answer.text.trim()) answer.text = reply.text;
      answer.tools = reply.tools;
      if (reply.stop === "max_tokens") answer.note = "The answer was cut off (too long).";
      if (reply.stop === "refusal") answer.note = "The model declined to answer this.";
    } catch (e: unknown) {
      answer.text = String(e);
      answer.error = true;
      if (!answer.text.startsWith("cancelled")) input = message;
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

  const ORIGIN: Record<PriceOrigin, string> = {
    poe2scout: "poe2scout",
    trade: "trade site",
    craft_estimate: "craft estimate",
  };
  const NETWORK: Record<string, string> = { local: "local", aggregated: "poe2scout", trade: "trade" };

  function toolLabel(t: ToolReport) {
    const where = t.origins.length ? t.origins.map((o) => ORIGIN[o]).join(", ") : t.network ? NETWORK[t.network] : "";
    return where ? `${t.name} · ${where}` : t.name;
  }

  const sharing = $derived(settings?.assistant_share_progress && settings?.log_enabled);
</script>

<section class="agent" aria-label="Assistant">
  <p class="sent">
    Sent to Anthropic with each question: your message, your build and the items and prices the assistant looks up{#if sharing}, and
      your level, class and zone{/if}. Numbers come from exiled's tools; the source is listed under each answer.
  </p>

  {#if hasKey === false}
    <p class="muted">
      The assistant uses your own Anthropic API key.
      <button class="link" onclick={onopensettings}>Add it in the settings</button>
    </p>
  {/if}

  <div class="lines" bind:this={list} aria-live="polite">
    {#each lines as line, i (i)}
      <div class="line {line.role}" class:error={line.error}>
        {#if line.role === "assistant" && !line.text && running && i === lines.length - 1}
          <span class="muted">Thinking…</span>
        {:else}
          <p>{line.text}</p>
        {/if}
        {#if line.tools.length}
          <ul class="tools" aria-label="Tools used">
            {#each line.tools as tool}
              <li class:failed={!tool.ok} title={tool.error ?? ""}>{toolLabel(tool)}</li>
            {/each}
          </ul>
        {/if}
        {#if line.note}<p class="muted">{line.note}</p>{/if}
      </div>
    {/each}
  </div>

  <div class="compose">
    <textarea
      bind:value={input}
      onkeydown={onKey}
      rows="2"
      maxlength="4000"
      placeholder="Ask about your build, prices or upgrades…"
      disabled={hasKey === false}
    ></textarea>
    {#if running}
      <button onclick={stop}>Stop</button>
    {:else}
      <button onclick={send} disabled={!input.trim() || hasKey === false}>Send</button>
    {/if}
  </div>
  {#if lines.length && !running}
    <button class="link" onclick={newChat}>New chat</button>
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
  .tools li {
    font-size: var(--fs-2xs);
    padding: 0 4px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    color: var(--accent);
  }
  .tools li.failed {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .compose {
    display: flex;
    gap: 6px;
    align-items: flex-end;
  }
  textarea {
    flex: 1;
    resize: vertical;
    padding: 2px 4px;
    font: inherit;
    color: inherit;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--accent);
    background: var(--chip-bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button.link {
    align-self: flex-start;
    padding: 0;
    background: none;
    border: none;
    text-decoration: underline;
  }
  button:disabled,
  textarea:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible,
  textarea:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
</style>
