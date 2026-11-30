// Browser stand-in for @tauri-apps/api/window (design preview only).
export function getCurrentWindow() {
  return {
    label: "main",
    startResizeDragging: async () => {},
    startDragging: async () => {},
    onMoved: async () => () => {},
  };
}
