# T30 proof preparation outside the active development epoch

These are prepared producers, not completed evidence. They live under
docs/plans/T30 because the development controller hashes every source in
out/T30 while it lives; adding files there would violate its fixed epoch.

After the development controller exits successfully, post_development.py
installs these templates exclusively into out/T30, archives its own sources
and the active CPython binary, and admits the two producers under the shared
known-idle IT13 admission:

- `live-observers-v1`: the five-scenario live callback matrix. Each scenario
  injects a callback through the real site/write listener APIs at a defined
  moment and asserts, for all 160 controlled cases, that the oracle and the
  candidate stay equal, record the same callback hits, and that a
  mutation-disabled reference differs in memory, registers or calls.

  The five positively witnessed hazards:
  1. the parent-frame far pointer reread through live SS on each use;
  2. the 2974 resume AX captured by cbw before any later AX mutation;
  3. the loop local word reread in changed live SS after the write listener;
  4. the excluded-slot byte DS:830A reread at the second identity gate;
  5. the selection word read for DS:8317 after the DS:830E write listener.

- `plan-proofs-v1`: the sealed positive proof plan. It first observes, over
  160 authored cases per body in plain and controlled schedules, every
  reached site, register read, read/write ordinal and write PC, then turns
  each observed row into an error selector and requires a positive witness:
  a case where the injected failure is actually raised, with the oracle and
  the candidate equal on the failure observation. The source-branch observer
  counts the eight 333F branch outcomes positively; 30EA is straight-line
  and excluded. Body 445/446, outputs 447..460 and returns 461..465 stay
  distinct controls.

No canonical acceptance claim follows from these templates. The final
combined artifact campaign (M3) still retains all prior proofs and matrices,
both full public interpreters, the exact ordered drive, lifecycle, ALL75,
derived F40, prefixes, profile and the strict quiet timing campaign.
