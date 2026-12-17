# Draft issue for goal2-archaeology (not filed)

**Title:** A700/c30-c44-friendly-058: goal2's vendored `original_match` (goal2 `10fe5feb`) draws 417 fewer in minute 92 than the accepted port at `2cbeb36f`

**Body**

goal2rust (T35) ran the A700 sheet at the oracle it pinned in T32: goal2's vendored `goal2/engine/original_match`
at goal2 `10fe5febf700516eeebfeec83484196112841aa9` (53 files, tree digest
`e387c8920a4b8e7234671e2a8a5375b3551b2f52d56b53e6bff2aeea2abd8533`; goal2rust `oracle/pin.json`). Compared with the
original's recorded reference (`experiments/E036-match-port/out/T79/oracle.jsonl`) by T79's own comparator
(`out/T79/compare_a700_v1.py`, `--no-screen`, strict display profile), 698 of 699 A700 matches are identical
(`A700/ref-121` is the known noncompletion in both arms, archaeology#623). One is not.

**What differs** (`A700/c30-c44-friendly-058`, ticks 4520 and score [4, 1] equal in all arms):

| | reference (original) | archaeology `2cbeb36f` port | vendored oracle `10fe5feb`, pure-Python port | same oracle, Rust-hybrid |
| --- | --- | --- | --- | --- |
| draws.count | 193547 | 193547 (identical) | 193130 | 193130 (same as pure Python) |
| draws in minute 92 | 2903, digest `d69cc4aa…ce43` | identical | 2486, digest `bf2175a6…43eb` | same as pure Python |
| minutes 0 to 91, per-minute draw digests | – | identical | identical | identical |

So the whole difference is the last bucket (minute 92): 417 draws missing (193547 − 193130 = 2903 − 2486).
`draws.digest`, `result_sha256`, `after.seed`, `after.ds` and `after.ranges.records` differ as a consequence.
The pure-Python port and the Rust hybrid agree with each other, so the Rust translation is not the cause: the
vendored `original_match` itself diverges from the accepted port on this match. The other 698 matches, which include
the other matches with 92-minute buckets, are identical.

**Reproduce** (goal2rust branch `claude/T35-oracle-agnostic-campaign`, head `3954c52` for the run; private inputs from the Drive state):

```
python tools/oracle.py fetch                       # the pinned vendored oracle
PYTHONHASHSEED=0 HARNESS_HEAVY_OFF=1 python out/T35/a700.py run python --tag x058 --out-dir DIR -- \
  --family A700 --engine port --no-unicorn --from-records --tables <tables> --workers 1 --time-limit 3600 \
  --cache <archaeology>/.cache/dl --only A700/c30-c44-friendly-058
PYTHONHASHSEED=0 python out/T35/a700.py compare <T79 oracle.jsonl> DIR/family-A700-python-x058-v1.jsonl --subset --out-dir DIR
```

(about 7 minutes on one core). The same match with `PYTHONPATH=runtime` (archaeology `2cbeb36f`) through
`out/T79/compare_a700_v1.py --subset` is identical.

**Ask:** find which file of goal2's vendored `original_match` (53 files, a mixture of per-file archaeology pins) differs
in behaviour from the `2cbeb36f` port for the stoppage-time end of this match, and either re-vendor or record the
decision. A `git diff` of the two trees' `port/` modules, narrowed by a draw-log bisect of minute 92, should find it.
Until then goal2rust cannot claim A700 at the pinned oracle.

**Receipts** (digests only; the logs hold the original's match data and stay on the owner's Drive):
`family-A700-rust-v1.jsonl` sha256 `72719a4955a103f0…`, `family-A700-python-x058-v1.jsonl` `d22e47f596f1e24f…`,
`old-oracle-058.jsonl` `02872dc2d20a671c…`, comparator binding receipts `a700-compare-binding-v1.json`
(`af4644598359b241…`) and `a700-compare-python-x058-binding-v1.json` (`e3aeb069d055f440…`).
