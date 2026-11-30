import { mount, tick } from "svelte";
import PriceVisual from "./PriceVisual.svelte";
import CraftVisual from "./CraftVisual.svelte";
import BuildVisual from "./BuildVisual.svelte";

const VIEWS = { price: PriceVisual, craft: CraftVisual, build: BuildVisual };

export async function mountVisual(view: keyof typeof VIEWS) {
  await tick();
  await new Promise((r) => setTimeout(r, 600));
  const content = document.querySelector(".content");
  if (!content) return;
  const footer = content.querySelector("footer");
  for (const el of Array.from(content.children)) {
    if (el !== footer && !el.classList.contains("log")) (el as HTMLElement).style.setProperty("display", "none", "important");
  }
  const host = document.createElement("div");
  content.insertBefore(host, footer);
  mount(VIEWS[view], { target: host });
}
