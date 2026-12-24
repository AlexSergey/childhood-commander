# An Enter held after it closed an outcome opens the folder under the cursor

**Status:** open · **Updated:** 2026-12-24

## Symptom

Enter closes the dialog that says how an operation ended. When the key is held on, its repeats reach the panel, and the
folder or the file under the cursor may be opened. Read in the code, not seen in the window. No operation begins by it
and no question is answered: the panel may show another folder.

## Cause

`app/ui/src/themes/modern/outcome-dialog.tsx` leaves the repeats alone while the dialog is open, but does not take the
key that closed it. A question does (`useTakenKeys`): its key reaches nothing until it is let go.

## What was tried

Nothing: found by the last review of plan [013](../plans/013-viewer/00-design.md), whose fix was for the questions.

## Options left

- Take the key of the outcome dialog as a question's is taken, with a test that a held Enter opens nothing.
