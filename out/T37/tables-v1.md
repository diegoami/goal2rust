| routine | name | lines | arcs | jump outcomes | helper functions reached |
|---|---|---|---|---|---|
| `0791:690C` | penalty_contest | 31/31 → 31/31 | 8/8 → 8/8 | 10/10 → 10/10 | 17 |
| `0791:698E` | ball_out_at_goal_line | 15/15 → 15/15 | 4/4 → 4/4 | 4/4 → 4/4 | 12 |
| `0791:6AAD` | kickoff_taken | 20/20 → 20/20 | 2/2 → 2/2 | 2/2 → 2/2 | 13 |
| `0791:6AF7` | walk_off_state | 23/23 → 23/23 | 6/6 → 6/6 | 6/6 → 6/6 | 16 |
| `0791:6DEA` | restart_line_and_count | 17/17 → 17/17 | 0/0 → 0/0 | 1/2 → 1/2 | 18 |
| `0791:6E6E` | dead_ball_corner | 22/22 → 22/22 | 2/2 → 2/2 | 4/4 → 4/4 | 15 |
| `0791:6F01` | dead_ball_goal_kick_or_free_kick | 18/18 → 18/18 | 4/4 → 4/4 | 4/4 → 4/4 | 13 |
| `0791:6F3E` | dead_ball_free_kick | 42/42 → 42/42 | 4/4 → 4/4 | 4/4 → 4/4 | 19 |
| `0791:6FB6` | foul_restart | 13/13 → 13/13 | 2/2 → 2/2 | 2/2 → 2/2 | 14 |
| `0791:6FEE` | throw_in_taker | 19/19 → 19/19 | 4/4 → 4/4 | 4/4 → 4/4 | 19 |
| `0791:70F6` | corner_taker | 12/12 → 12/12 | 4/4 → 4/4 | 4/4 → 4/4 | 16 |
| `0791:715A` | corner_state | 8/8 → 8/8 | 2/2 → 2/2 | 2/2 → 2/2 | 14 |
| `0791:717F` | goal_area_clear | 29/29 → 29/29 | 8/8 → 8/8 | 8/8 → 8/8 | 16 |
| `0791:71E8` | goal_kick_taker | 35/35 → 35/35 | 8/8 → 8/8 | 8/8 → 8/8 | 21 |
| `0791:7287` | goal_kick_state | 22/22 → 22/22 | 6/6 → 6/6 | 6/6 → 6/6 | 19 |
| `0791:FFF0` | probe_long | 6/6 → 6/6 | 0/0 → 0/0 | 0/0 → 0/0 | 3 |
| `0791:FFF2` | probe_delta | 5/5 → 5/5 | 0/0 → 0/0 | 2/2 → 2/2 | 3 |
| `214B:1C86` | wrap_add_in_range | 4/4 → 4/4 | 0/0 → 0/0 | 0/0 → 0/0 | 11 |
| `214B:1D6F` | wrap_add_in_range_byte | 4/4 → 4/4 | 0/0 → 0/0 | 0/0 → 0/0 | 14 |
| `235C:0000` | dos_msdos | 5/5 → 5/5 | 0/0 → 0/0 | 0/0 → 0/0 | 14 |
| `23E4:0294` | sys_long_div | 53/53 → 53/53 | 14/14 → 14/14 | 18/18 → 18/18 | 7 |
| `23E4:0C93` | real_add | 3/3 → 3/3 | 0/0 → 0/0 | 2/2 → 2/2 | 30 |
| `23E4:0CA5` | real_multiply | 3/3 → 3/3 | 0/0 → 0/0 | 2/2 → 2/2 | 31 |
| `23E4:0CAB` | real_divide | 5/5 → 5/5 | 0/0 → 0/0 | 4/4 → 4/4 | 29 |
| `23E4:0CB9` | long_to_real | 1/1 → 1/1 | 0/0 → 0/0 | 0/0 → 0/0 | 21 |
| `23E4:0CC5` | real_to_long | 3/3 → 3/3 | 0/0 → 0/0 | 2/2 → 2/2 | 25 |

| class | item | routines | source | reason |
|---|---|---|---|---|
| import-time | `helper|real.py:_byte|A71->72` | 5 routines | `def get(r):return (getattr(r,word)>>shift)&255` | `_byte` builds the CL/CH/DL/DH properties of RealRegs (real.py:75-76) and runs when real.py is imported; the arcs and lines are those of its nested definitions and its return, executed before the first case. The properties it makes are exercised (their `get` and `put` lines are on the `def` lines, which are covered). |
| import-time | `helper|real.py:_byte|A72->73` | 5 routines | `def put(r,value):setattr(r,word,(getattr(r,word)&~(255<<shift))|((value&255)<<shift))` | `_byte` builds the CL/CH/DL/DH properties of RealRegs (real.py:75-76) and runs when real.py is imported; the arcs and lines are those of its nested definitions and its return, executed before the first case. The properties it makes are exercised (their `get` and `put` lines are on the `def` lines, which are covered). |
| import-time | `helper|real.py:_byte|L73` | 5 routines | `return property(get,put)` | `_byte` builds the CL/CH/DL/DH properties of RealRegs (real.py:75-76) and runs when real.py is imported; the arcs and lines are those of its nested definitions and its return, executed before the first case. The properties it makes are exercised (their `get` and `put` lines are on the `def` lines, which are covered). |
| import-time | `helper|runtime.py:_register_property|L215` | 26 routines | `def get(self):` | `_register_property` builds the register properties of Regs when runtime.py is imported; these lines are its nested `def get`, `def put` and its `return`. The getter and setter bodies (the lines after them) are covered. |
| import-time | `helper|runtime.py:_register_property|L225` | 26 routines | `def put(self, value):` | `_register_property` builds the register properties of Regs when runtime.py is imported; these lines are its nested `def get`, `def put` and its `return`. The getter and setter bodies (the lines after them) are covered. |
| import-time | `helper|runtime.py:_register_property|L228` | 26 routines | `return property(get, put)` | `_register_property` builds the register properties of Regs when runtime.py is imported; these lines are its nested `def get`, `def put` and its `return`. The getter and setter bodies (the lines after them) are covered. |
| reachable-not-steered | `body|restarts.py:restart_line_and_count|J537:POP_JUMP_IF_FALSE@544:fallthrough` | 0791:6DEA | `table = 0x7B7F if variant == "restart-count-shifted" else 0x7B7E` | the table base `0x7B7F if variant == "restart-count-shifted" else 0x7B7E`: reachable with a `variant restart-count-shifted` case line, but the Rust core implements only the variants `wrap-high-inclusive` and `probe-alt` and ignores this one, so a steered case differs from the oracle (20 of 20 seeds: oracle writes DS:7B7F+k, Rust DS:7B7E+k). A finding for the owner (T36 or a later task: implement the variant in the core), not a harness gap; no variant line is generated for it, so run_all stays 100% equal. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|A931->932` | 214B:1C86, 214B:1D6F | `if s16(0) > s16(t_hi):                                 # 1CAE jg -> no wrap` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta > 0 the total is v + delta in 1..0x17FFE, so t_hi is 0 or 1 and `s16(0) > s16(t_hi)` (t_hi negative) never holds. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|A943->944` | 214B:1C86, 214B:1D6F | `if s16(0) < s16(t_hi):                                     # 1D1A cmp dx, bx; jl 1D24 -> no wrap` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta <= 0 the total is v + delta in -0x8000..0xFFFF, so t_hi is 0 or 0xFFFF (-1) and `s16(0) < s16(t_hi)` (t_hi positive) never holds. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|J931:POP_JUMP_IF_FALSE@146:fallthrough` | 214B:1C86, 214B:1D6F | `if s16(0) > s16(t_hi):                                 # 1CAE jg -> no wrap` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta > 0 the total is v + delta in 1..0x17FFE, so t_hi is 0 or 1 and `s16(0) > s16(t_hi)` (t_hi negative) never holds. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|J943:POP_JUMP_IF_FALSE@420:fallthrough` | 214B:1C86, 214B:1D6F | `if s16(0) < s16(t_hi):                                     # 1D1A cmp dx, bx; jl 1D24 -> no wrap` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta <= 0 the total is v + delta in -0x8000..0xFFFF, so t_hi is 0 or 0xFFFF (-1) and `s16(0) < s16(t_hi)` (t_hi positive) never holds. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|L932` | 214B:1C86, 214B:1D6F | `wrap = False` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta > 0 the total is v + delta in 1..0x17FFE, so t_hi is 0 or 1 and `s16(0) > s16(t_hi)` (t_hi negative) never holds. |
| unreachable-arithmetic | `helper|runtime.py:wrap_add|L944` | 214B:1C86, 214B:1D6F | `wrap = False` | `t_hi` is the high word of `v + sign-extended delta` (v a word): for delta <= 0 the total is v + delta in -0x8000..0xFFFF, so t_hi is 0 or 0xFFFF (-1) and `s16(0) < s16(t_hi)` (t_hi positive) never holds. |
| unreachable-caller | `helper|contests.py:nested|A55->56` | 0791:6FEE, 0791:70F6, 0791:71E8 | `for _ in range(levels - 1):` | `for _ in range(levels - 1)` runs only for `levels` > 1; the three routines of the 24 that call `nested` (corner_taker 70F6, throw_in_taker 6FEE, goal_kick_taker 71E8) all call `nested(mem, r)` with the default levels=1 (restarts.py 674-769); the `nested(mem, r, 2)` callers are routines of contests.py outside the 24. |
| unreachable-caller | `helper|contests.py:nested|J55:FOR_ITER@92:fallthrough` | 0791:6FEE, 0791:70F6, 0791:71E8 | `for _ in range(levels - 1):` | `for _ in range(levels - 1)` runs only for `levels` > 1; the three routines of the 24 that call `nested` (corner_taker 70F6, throw_in_taker 6FEE, goal_kick_taker 71E8) all call `nested(mem, r)` with the default levels=1 (restarts.py 674-769); the `nested(mem, r, 2)` callers are routines of contests.py outside the 24. |
| unreachable-caller | `helper|contests.py:nested|L56` | 0791:6FEE, 0791:70F6, 0791:71E8 | `r.di = ss16(mem, r, r.di + 4)` | `for _ in range(levels - 1)` runs only for `levels` > 1; the three routines of the 24 that call `nested` (corner_taker 70F6, throw_in_taker 6FEE, goal_kick_taker 71E8) all call `nested(mem, r)` with the default levels=1 (restarts.py 674-769); the `nested(mem, r, 2)` callers are routines of contests.py outside the 24. |
| unreachable-caller | `helper|real.py:to_long|A123->126` | 23E4:0CC5 | `if not R.zero:` | `if not R.zero:` after `R.logic(R.ch, 8)`: CH is zero only if the caller leaves it so, but real_to_long (23E4:0CC5, the one routine that calls to_long) sets `R.ch = 1` before the call (real.py:299) and to_long never writes CH, so the test is true at every call. |
| unreachable-caller | `helper|real.py:to_long|J123:POP_JUMP_IF_TRUE@1460:jump` | 23E4:0CC5 | `if not R.zero:` | `if not R.zero:` after `R.logic(R.ch, 8)`: CH is zero only if the caller leaves it so, but real_to_long (23E4:0CC5, the one routine that calls to_long) sets `R.ch = 1` before the call (real.py:299) and to_long never writes CH, so the test is true at every call. |
| unreachable-caller | `helper|restarts.py:_taker_wait|A684->686` | 0791:6FEE, 0791:70F6 | `if at.get("26C2"):` | `if at.get("26C2")` is false only for the call at restarts.py:749 (a routine outside the 24); the two callers among them (corner_taker, throw_in_taker, restarts.py:711 and 731) both pass a "26C2" return address. |
| unreachable-caller | `helper|restarts.py:_taker_wait|J684:POP_JUMP_IF_FALSE@364:jump` | 0791:6FEE, 0791:70F6 | `if at.get("26C2"):` | `if at.get("26C2")` is false only for the call at restarts.py:749 (a routine outside the 24); the two callers among them (corner_taker, throw_in_taker, restarts.py:711 and 731) both pass a "26C2" return address. |
| unreachable-caller | `helper|runtime.py:args|J59:POP_JUMP_IF_FALSE@124:jump` | 214B:1C86, 214B:1D6F | `return struct.unpack("<%dH" % n, mem.read(mem.ss_lin(sp + (4 if far else 2)), 2 * n))` | `args` reads at `sp + (4 if far else 2)`; its callers among the 24 (wrap_add_in_range, wrap_add_in_range_byte, both `retf`) are far entries, so the near arm is not taken. |
| unreachable-caller | `helper|runtime.py:invoke|A242->244` | 214B:1D6F | `if cs_paragraph is not None:` | `if cs_paragraph is not None` is false for a near `invoke` (no segment pushed); the only caller among the 24, wrap_add_byte, passes 0x214B (a far call). |
| unreachable-caller | `helper|runtime.py:invoke|J242:POP_JUMP_IF_NONE@76:jump` | 214B:1D6F | `if cs_paragraph is not None:` | `if cs_paragraph is not None` is false for a near `invoke` (no segment pushed); the only caller among the 24, wrap_add_byte, passes 0x214B (a far call). |
| unreachable-caller | `helper|setup.py:w16|J91:POP_JUMP_IF_FALSE@126:jump` | 235C:0000 | `mem.w16(mem.addr(r.es, r.di + k), value & M16, at if ":" in at else f"0791:{at}")` | `at if ":" in at else f"0791:{at}"`: the only caller among the 24 is dos_msdos' `store` (menus.py), which passes `"235C:" + at`, always with a colon. |
| unreachable-structure | `helper|runtime.py:Regs.flush|J166:POP_JUMP_IF_FALSE@528:jump` | 24 routines | `while i < n:` | the first evaluation of a `while` test, which the compiler places before the loop: `while i < n` is entered with n = hi - lo >= 1 (a pending write has at least one byte) and `while j < n and seen[j]` with j = i, which `if seen[i]` has just found true. The loop-back tests, which end both loops, are the other jump instructions and are covered (the loop-exit arm `i += 1` for an unwritten gap is the covered line 172 of the same function). |
| unreachable-structure | `helper|runtime.py:Regs.flush|J169:POP_JUMP_IF_FALSE@552:jump` | 24 routines | `while j < n and seen[j]:` | the first evaluation of a `while` test, which the compiler places before the loop: `while i < n` is entered with n = hi - lo >= 1 (a pending write has at least one byte) and `while j < n and seen[j]` with j = i, which `if seen[i]` has just found true. The loop-back tests, which end both loops, are the other jump instructions and are covered (the loop-exit arm `i += 1` for an unwritten gap is the covered line 172 of the same function). |
| unreachable-structure | `helper|runtime.py:Regs.flush|J169:POP_JUMP_IF_FALSE@562:jump` | 24 routines | `while j < n and seen[j]:` | the first evaluation of a `while` test, which the compiler places before the loop: `while i < n` is entered with n = hi - lo >= 1 (a pending write has at least one byte) and `while j < n and seen[j]` with j = i, which `if seen[i]` has just found true. The loop-back tests, which end both loops, are the other jump instructions and are covered (the loop-exit arm `i += 1` for an unwritten gap is the covered line 172 of the same function). |

| item (before: never reached; after: reached) | routines that enter it |
|---|---|
| `helper|real.py:add_real|A179->-140` `if R.zero:return` | 23E4:0C93 |
| `helper|real.py:add_real|J179:POP_JUMP_IF_FALSE@4300:fallthrough` `if R.zero:return` | 23E4:0C93 |
| `helper|real.py:from_long|A84->-82` `if R.zero:return` | 23E4:0CB9 |
| `helper|real.py:from_long|J84:POP_JUMP_IF_FALSE@114:fallthrough` `if R.zero:return` | 23E4:0CB9 |
| `helper|real.py:round_add|A134->135` `if R.carry:` | 23E4:0C93 |
| `helper|real.py:round_add|A136->-132` `if R.zero:R.flags|=CF;return` | 23E4:0C93 |
| `helper|real.py:round_add|A136->137` `if R.zero:R.flags|=CF;return` | 23E4:0C93 |
| `helper|real.py:round_add|J134:POP_JUMP_IF_FALSE@270:fallthrough` `if R.carry:` | 23E4:0C93 |
| `helper|real.py:round_add|J136:POP_JUMP_IF_FALSE@424:fallthrough` `if R.zero:R.flags|=CF;return` | 23E4:0C93 |
| `helper|real.py:round_add|J136:POP_JUMP_IF_FALSE@424:jump` `if R.zero:R.flags|=CF;return` | 23E4:0C93 |
| `helper|real.py:round_add|L135` `R.dx=R.rcr(R.dx);R.cl=R.inc(R.cl,8)` | 23E4:0C93 |
| `helper|real.py:round_add|L136` `if R.zero:R.flags|=CF;return` | 23E4:0C93 |
| `helper|real.py:round_product|J189:POP_JUMP_IF_FALSE@270:fallthrough` `if R.carry:R.dx=R.rcr(R.dx);R.cx=R.inc(R.cx)` | 23E4:0CA5, 23E4:0CAB |
| `helper|real.py:to_long|A125->-104` `if R.sign:R.flags|=CF;return` | 23E4:0CC5 |
| `helper|real.py:to_long|J125:POP_JUMP_IF_FALSE@1640:fallthrough` `if R.sign:R.flags|=CF;return` | 23E4:0CC5 |
