# Offside-candidate source contract

The pinned `ball.py` is the semantic source.

- `333F` takes the parent BP word before creating its own frame. Keep the
  nested near return with two bytes popped. A clear `DS:8325` only sets the
  flag and finishes without guest calls.
- Otherwise fetch the parent pointer through live SS separately on each use.
  `30EA` supplies the upper slot at return `3365` and the lower at `3379`.
  Preserve the unsigned inclusive test, upper local, loop-local rereads,
  wrapping word arithmetic, and exit at the upper slot.
- Keep the eligibility short circuits and their read order, including slot
  versus player identity, the offside flag, and the excluded slot. A candidate
  that survives calls `2996` at near return `33CB`. Preserve the side-table
  selection and strict comparison of absolute signed Y values.
- The far call to `2BE5` returns at `341A`. Keep the comparison of the two
  signed direction predicates and the clear marker test. A selection writes
  `DS:830E`, `DS:8317`, then `DS:8329` at the original sites and leaves the
  loop. Cover both that terminal path and exhaustion.
- `30EA` takes off, seg and relative slot in that order before entering its
  frame. It keeps the relative slot across the far call to `2974` at
  `30F9`. Recreate resumed registers, sign-extend AL before looking up the
  side base, zero AH before adding the captured index, and preserve the local
  store and far return with six bytes popped.
- The owned helper closure includes bare `ball.local8` and `ball.local16`
  through `333F`, `s8`, `s16`, `cbw`, `sx8` and `mul`. The
  `Regs.local16` method used by `30EA` is a shared runtime primitive.
