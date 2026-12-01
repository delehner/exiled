/** A message without its closing full stop, for a place that adds its own ("Stopped: {reason}. ..."). */
export function withoutFinalStop(text: string): string {
  return text.trimEnd().replace(/[.。]+$/u, "");
}
