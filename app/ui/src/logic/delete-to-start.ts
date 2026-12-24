/**
 * Deletes what is selected in the field, else the text before the caret, as the user's own edit: the field tells its
 * change and keeps it for ⌘Z, as any deletion.
 */
export const deleteToStart = (field: EventTarget | null): void => {
  if (!(field instanceof HTMLInputElement)) {
    return;
  }
  const end = field.selectionEnd ?? 0;

  if (field.selectionStart === end) {
    field.setSelectionRange(0, end);
  }
  if (end > 0) {
    // eslint-disable-next-line @typescript-eslint/no-deprecated -- the only edit from code that keeps the undo
    document.execCommand('delete');
  }
};
