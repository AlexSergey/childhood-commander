# 027 — Copy and move in the background: design

**Status:** 📝 draft · **Version:** 0.1.0 · **Date:** 2026-12-09 · **Modules:** core, engine, operations, testing,
sandbox, e2e, app, ui, docs

## Intent

The user's task (translated): "The copy needs a way to run in the background. The dialog that appears shows the list
of what is copied and the other data, and a button to copy in the background. When the operation is long, the
progress also has a button to send it to the background. A copy in the background shows at the bottom, in the info
zone, can be expanded and stopped. Limit that queue; think what the best limit is — for example at most three in the
background, and when the user tries a fourth, we tell them to wait. Make it a draft plan too." (the user,
2026-12-09, after checking plan 005 in its sandbox).

## Goals

1. **A confirmation that says what will happen**: the copy's and the move's confirmation (plan
   [005](../005-first-operations/00-design.md)) lists the items (the first ones and "and N more"), their count and
   total size, the destination and its free space, beside the destination field and verify.
2. **"Copy in the background"** (and "Move in the background") beside the confirmation's primary button: the
   operation starts and the window stays free for browsing.
3. **"Move to the background" in the progress**: a copy or a move already running in front can be sent to the
   background at any time.
4. **The background strip**: at the bottom of the window, in the status zone, one line per background operation —
   its name, a bar, its percent; a click expands it to the full progress (current file, items and bytes done of the
   total), with Stop. Back in front, it is the usual progress again.
5. **At most three operations at once**; a fourth is not started: the user is told that three are running and to wait
   until one finishes.
6. **Safe in the background**: a question (a conflict, an error) waits in its line, marked, and is shown when the user
   opens it or when no dialog is open; two operations never act on the same items; quitting with operations running
   asks first.

## Non-goals

- A queue ("Queue" beside "Start", order, remove a queued one), pause and resume, speed and time left, the journal,
  resume after a crash, keeping the Mac awake: plan [020](../020-background-operations/00-design.md), which builds on
  this plan's runner.
- Delete in the background: plan 020 (a delete to the Trash is fast; a permanent delete of a big tree comes with the
  queue).
- System notifications when a background operation ends: the idea
  [operation notifications](../../ideas/operation-notifications.md).

## Design

### What exists

The engine runs one operation at a time (`crates/engine/src/operations.rs`: a second one is refused as busy). The
progress is a modal strip in the frame's operation slot, with Cancel; questions are modal dialogs (plan
[006](../006-dialogs/00-design.md)). The copy's confirmation asks the destination and verify (and the mask, which plan
[026](../026-select-by-mask/00-design.md) removes).

### The runner

- The runner holds up to **three** operations, each on its own worker, each with its `OperationId` and a place:
  `Front | Background`. `start` refuses a fourth with the core's text ("Three operations are running. Wait until one
  of them finishes."), before anything is planned; the same text disables the background button of a confirmation
  while three run.
- **Why three**: copies onto the same disk share its bandwidth — past two or three at once the disk does not get
  faster, each copy only gets slower, and on a spinning disk the seeks make the sum slower still. Three lets a long
  copy, a second one and a quick small one run together; more is a queue's job (plan 020).
- **Overlap**: an operation whose sources or destination contain, or lie inside, a running one's is refused with the
  core's text (moving a folder that is still being copied).
- **Front and background**: `to_background { id }` and `to_front { id }`; at most one operation is in front (the modal
  progress). The executor is unchanged: it does not know where it is shown.
- **Questions**: a background operation that meets a question stops on it and its line is marked "Needs your answer";
  the question opens when the user opens the line, or by itself when no dialog is open — never over another dialog.
  Answering continues it in the background.
- **Quitting** with operations running asks, naming them; quitting cancels them between items (plan 005 leaves no half
  file).

### The confirmation

`transfer_question` gains a summary the core builds from the plan step it already runs: the first five names, "and N
more", the count, the total bytes (the walk of the planning phase), the destination, its volume's free space (and a
warning when the total does not fit). Answers: Copy (primary), Copy in the background, Cancel.

### The UI

- The status zone gets the background strip: a line per operation (name, bar, percent, the question mark when one
  waits); a click or Enter on it expands it in place to the full progress with Stop and "Bring to front". Collapsed
  again with a click or Escape.
- The front progress gets "Move to the background" beside Cancel.
- Stop asks nothing: it cancels between items, as Cancel does today; the outcome goes to the strip like any outcome.

### Testing

Negatives first: a fourth operation refused and nothing planned; an overlapping operation refused; a background
question never shown over an open dialog; Stop leaves no half file; quitting with one running asks. Then: two copies
at once to two folders; front to background and back; a background question answered; the confirmation's list, count,
size and free space (a fake volume of known free space), the warning when it does not fit. The engine's tests on the
fake clock and fake operations; the sandbox case file `fixtures/sandboxes/background-copy.toml` (a big file copied in
the background while another is copied in front); e2e: the strip, expand, Stop, the fourth refused.

## Open questions

1. **The limit**: three operations at once, the fourth told to wait — or the fourth waits by itself and starts when
   one ends (a small queue now, before plan 020)?
2. **Does the operation in front count** towards the three? (The agent's call below says yes.)

## Decisions

The user's answers of 2026-12-09:

1. **Copy and move can run in the background**: a button in the confirmation and in the progress.
2. **The confirmation lists what is copied** and its data.
3. **The background operations show at the bottom**, in the status zone, expandable and stoppable.
4. **The number at once is limited**; a fourth is told to wait.
5. **A draft plan of its own**, taken out of plan 020, which keeps the queue, the journal and resume.

## Agent's calls (to check)

1. Three at once, counting the one in front.
2. The first five names in the confirmation, then "and N more".
3. Stop cancels without a question, like Cancel today.
4. A waiting question opens by itself only when no dialog is open.
5. Delete stays in front until plan 020.
