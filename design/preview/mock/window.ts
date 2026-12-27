// Browser stand-in for @tauri-apps/api/window (design preview only).
// The label the app gives the window the preview stands for (`main.ts` of the preview sets
// it from the view: a mini HUD view gets its own window's label, as in the app).
export const previewWindow = { label: "main" };

export function getCurrentWindow() {
  return {
    label: previewWindow.label,
    startResizeDragging: async () => {},
    startDragging: async () => {},
    onMoved: async () => () => {},
  };
}
