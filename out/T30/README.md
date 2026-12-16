# T30 Offside-candidate preparation

Read [the task](../../docs/tasks/T30.md), [source contract](contract.md) and
`inventory-v1.json`. The accepted T29 comparison and selection profile are
preserved in the private `.cache/T30-baseline` snapshot. The inventory uses
`0791:333F` and follows its one remaining Python guest target, `0791:30EA`,
through to existing native boundaries. Its predicted 1,280 moved entries
measure fixture frequency.

Run the pure-oracle capture from this checkout with `PYTHONHASHSEED=0`, using
the matching CPython 3.12.15 executable. Run `seal_capture.py` before
`capture.py`. Once the producer has exited, run `audit_capture.py`. Keep the
source manifest, shards, bundle, journal and baseline fixed through the
audit. The capture dependencies include the approved T07 inputs verified
against the T29 manifest. Keep private bytes in `.cache`.
