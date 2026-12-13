# 023/03/04 — Release the phone

**Status:** 🔒 closed · **Version:** 0.1.0 · **Date:** 2026-12-12 · **Modules:** —

**Closed on 2026-12-12 by the user's decision 12, after 01/02 ran on the first phone. Nothing of it is built.**

The step was conditional: a button "Release the phone" on a busy phone's tab, which would ask macOS's photo service to
end, if the service was seen to hold the phone and ending it was seen to free it.

What was measured:

- At a plug nothing holds the phone: the app claims it at the first try.
- While Image Capture is open, the service `ptpcamerad` holds it, and the phone is busy.
- Within 1 s of a normal quit of Image Capture the service is gone and the phone is free.
- Not measured: Photos and other photo programs, and ending the service itself, which nobody tried.

So closing the program is enough, and it is the user's own act. A busy phone's words say it (`core.source.busy`, 03/02),
and opening its tab afterwards tries again. Decision 5 stands: the app never stops the service.

If another program is found that holds a phone and cannot be closed by hand, it is a new plan, from the user's word.
