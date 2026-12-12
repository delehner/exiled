// Whether the character picker is open (change character-profiles): the pill, the Build view's
// neutral state and the pick_character hotkey ("open-character-picker") all open it.
export const picker = $state<{ open: boolean }>({ open: false });

export function openPicker() {
  picker.open = true;
}
