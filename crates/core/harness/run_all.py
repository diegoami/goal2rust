"""T31 M2: the twenty routines, N cases each, oracle against the Rust core; one JSON receipt.

    python run_all.py N OUT.json
Per routine: cases run, cases equal, the distribution of guest calls per case (which branches the cases reach),
cases that end in an error, and the first differences. Exits 1 if any case differs.
"""
import collections
import hashlib
import json
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import cases  # noqa: E402
import compare  # noqa: E402
import oracle  # noqa: E402

ROUTINES = [
    ('23E4:0C93', True, 'real_add'), ('23E4:0CA5', True, 'real_multiply'), ('23E4:0CAB', True, 'real_divide'),
    ('23E4:0CB9', True, 'long_to_real'), ('23E4:0CC5', True, 'real_to_long'),
    ('0791:715A', True, 'corner_state'), ('0791:70F6', False, 'corner_taker'), ('0791:6FB6', False, 'foul_restart'),
    ('0791:698E', False, 'ball_out_at_goal_line'), ('0791:6DEA', False, 'restart_line_and_count'),
    ('0791:6F01', False, 'dead_ball_goal_kick_or_free_kick'), ('0791:6AAD', True, 'kickoff_taken'),
    ('0791:6FEE', False, 'throw_in_taker'), ('0791:7287', True, 'goal_kick_state'), ('0791:6E6E', False, 'dead_ball_corner'),
    ('0791:6AF7', True, 'walk_off_state'), ('0791:717F', False, 'goal_area_clear'), ('0791:690C', False, 'penalty_contest'),
    ('0791:6F3E', False, 'dead_ball_free_kick'), ('0791:71E8', False, 'goal_kick_taker'),
    # T34: four further routines of the oracle (return_stack_delta, `long`, variants, nested `invoke`, far pointers)
    ('235C:0000', True, 'dos_msdos'), ('23E4:0294', True, 'sys_long_div'), ('214B:1C86', True, 'wrap_add_in_range'),
    ('214B:1D6F', True, 'wrap_add_in_range_byte'),
    # T36 wave 1: twelve more (cases.WAVE1)
    *[(a, far, name) for a, (name, far) in cases.WAVE1.items()],
    # T46: the news roots, first batch (cases.NEWS1)
    *[(a, far, name) for a, (name, far) in cases.NEWS1.items()],
    # T47: the small leaves and the bit-set operations (cases.SMALL)
    *[(a, far, name) for a, (name, far) in cases.SMALL.items()],
    # T48: the short routines of the next waves (cases.MIX)
    *[(a, far, name) for a, (name, far) in cases.MIX.items()],
    # T49: the second batch of short routines (cases.MORE)
    *[(a, far, name) for a, (name, far) in cases.MORE.items()],
    # T50: the display routines and the short stage and update routines (cases.NEXT)
    *[(a, far, name) for a, (name, far) in cases.NEXT.items()],
    # T51: the tiny leaves and the short display, menu and library routines (cases.TINY)
    *[(a, far, name) for a, (name, far) in cases.TINY.items()],
    # T52: fourteen routines of 25 to 50 lines (cases.MID)
    *[(a, far, name) for a, (name, far) in cases.MID.items()],
    # T53: the invoke-chained geometry routines and the smallest of the rest (cases.GEO)
    *[(a, far, name) for a, (name, far) in cases.GEO.items()],
    # T54: computer_order and eleven routines of 10 to 50 lines (cases.ORD)
    *[(a, far, name) for a, (name, far) in cases.ORD.items()],
    # T55: the first subtree of the takers family (cases.TAK)
    *[(a, far, name) for a, (name, far) in cases.TAK.items()],
    # T56: the player card and the order screen (cases.CARD)
    *[(a, far, name) for a, (name, far) in cases.CARD.items()],
    # T57: the restart set-up and the shoot-out (cases.SHOOT)
    *[(a, far, name) for a, (name, far) in cases.SHOOT.items()],
    # T58: the screen unpackers (cases.UNPACK); leaves, no chain rows
    *[(a, far, name) for a, (name, far) in cases.UNPACK.items()],
    # T59: the captain and set-piece taker prompt (cases.PROMPT)
    *[(a, far, name) for a, (name, far) in cases.PROMPT.items()],
    # T60: the dead-ball and stoppage routines (cases.STOP)
    *[(a, far, name) for a, (name, far) in cases.STOP.items()],
    # T61: the shooting and passing routines (cases.KICK)
    *[(a, far, name) for a, (name, far) in cases.KICK.items()],
    # T62: the passing, clearance and deflection routines (cases.PASS)
    *[(a, far, name) for a, (name, far) in cases.PASS.items()],
    # T63: the small routines (cases.LEAF)
    *[(a, far, name) for a, (name, far) in cases.LEAF.items()],
    # T64: the forced swap and the routines under it (cases.SWAP)
    *[(a, far, name) for a, (name, far) in cases.SWAP.items()],
    # T65: the foul, injury and substitution routines (cases.FOUL)
    *[(a, far, name) for a, (name, far) in cases.FOUL.items()],
    # T66: the goal and the computer's tactics (cases.GOAL)
    *[(a, far, name) for a, (name, far) in cases.GOAL.items()],
    # T67: the competition view screen (cases.VIEW)
    *[(a, far, name) for a, (name, far) in cases.VIEW.items()],
    # T68: the last gaps (cases.LAST)
    *[(a, far, name) for a, (name, far) in cases.LAST.items()],
    # T70: the ports translated code calls through tables (cases.DEAD)
    *[(a, far, name) for a, (name, far) in cases.DEAD.items()],
    # T71: the other listing-style ports (cases.SCREENS)
    *[(a, far, name) for a, (name, far) in cases.SCREENS.items()],
    # T72: running and settling a match (cases.MATCH)
    *[(a, far, name) for a, (name, far) in cases.MATCH.items()],
    # T73: the season's news (cases.PRESS)
    *[(a, far, name) for a, (name, far) in cases.PRESS.items()],
    # T73: the rest (cases.LAST73)
    *[(a, far, name) for a, (name, far) in cases.LAST73.items()],
    # T41: the long-routine pilot (cases.PILOT)
    *[(a, far, name) for a, (name, far) in cases.PILOT.items()],
    # T42: the second-shape pilot (cases.SHAPE2)
    *[(a, far, name) for a, (name, far) in cases.SHAPE2.items()],
]
# T34: synthetic routines, in the receipt under their own heading: not the game's code, only the executor's entry forms
PROBES = [('0791:FFF0', True, 'probe_long'), ('0791:FFF2', False, 'probe_delta'), ('0791:FFF4', False, 'probe_strings'), ('0791:FFF6', False, 'probe_stores')]   # T40: the last two
# T34: the generators, run again with a chain that stops or comes back wrong (cases.chain_lines)
CHAIN = [a for a, _, _ in ROUTINES[5:20]] + ['235C:0000', '0791:FFF0', '0791:FFF2']
# T36: the wave-1 routines that suspend (the ones without guest calls have nothing to stop in)
CHAIN += ['214B:09A7', '214B:1560', '0791:E2A0', '000E:05F6', '0791:287C', '1771:13D0']
# T46: the news routines that suspend (the leaves 1F4D and 4865 have nothing to stop in)
CHAIN += [a for a in cases.NEWS1 if a not in ('000E:1F4D', '000E:4865')]
# T48: the 13 short routines that call the guest
CHAIN += list(cases.MIX_GUEST)
# T49: the 14 routines of the second short batch that call the guest
CHAIN += list(cases.MORE_GUEST)
# T50: the 17 routines of the display and stage batch that call the guest
CHAIN += list(cases.NEXT_GUEST)
# T51: the 13 routines of the tiny batch that call the guest
CHAIN += list(cases.TINY_GUEST)
# T52: the 7 routines of the mid batch that call the guest
CHAIN += list(cases.MID_GUEST)
# T53: the 11 routines of the geometry batch that call the guest
CHAIN += list(cases.GEO_GUEST)
CHAIN += list(cases.ORD_GUEST)
CHAIN += list(cases.TAK_GUEST)
CHAIN += list(cases.CARD_GUEST)
CHAIN += list(cases.SHOOT_GUEST)
CHAIN += list(cases.PROMPT_GUEST)
CHAIN += list(cases.STOP_GUEST)
CHAIN += list(cases.KICK_GUEST)
CHAIN += list(cases.PASS_GUEST)
CHAIN += list(cases.LEAF_GUEST)
CHAIN += list(cases.SWAP_GUEST)
CHAIN += list(cases.FOUL_GUEST)
CHAIN += list(cases.GOAL_GUEST)
CHAIN += list(cases.VIEW_GUEST)
CHAIN += list(cases.LAST_GUEST)
CHAIN += list(cases.DEAD_GUEST)
CHAIN += list(cases.SCREENS)
CHAIN += list(cases.MATCH)
CHAIN += list(cases.PRESS)
CHAIN += list(cases.LAST73)
# T41: the pilot routines, 13 and 14 guest calls
CHAIN += list(cases.PILOT)
# T42: the second-shape pilot, 20 and 35 guest calls
CHAIN += list(cases.SHAPE2)


def receipt_meta(count, only, spec=''):
    """T36 review F12: what a receipt says about itself. A run restricted by ROWS is `partial` and names its rows; one of a SHARD (T69) is
    `partial` and names the shard."""
    meta = {'cases_per_row': count, 'partial': bool(only) or bool(spec), 'rows': sorted(only) if only else 'all'}
    return {**meta, 'shard': spec} if spec else meta


# T50: the port variant of each row of the display and stage batch that has one (the `omit` ones do nothing; the others change one test)
NEXT_VARIANTS = {'214B:0625': ('omit-214b-0625',), '214B:0643': ('omit-214b-0643',), '1771:3827': ('omit-1771-3827',), '1771:2EE5': ('omit-1771-2ee5',),
                 '1771:0F58': ('omit-1771-0f58',), '1771:0FB1': ('omit-1771-0fb1',), '1771:3B3F': ('omit-1771-3b3f',), '214B:1EF1': ('omit-214b-1ef1',),
                 '0791:4D3F': ('keeper-no-state',), '1771:4CF7': ('pick-wrap-limit-off-by-one',), '1771:5E99': ('group-plus-one',),
                 '1771:5FD1': ('ranking-bonus-dropped',), '1771:6FEB': ('world-playoff-mark-dropped',)}


# T51: the port variant of each row of the tiny batch that has one
TINY_VARIANTS = {'1771:0947': ('omit-1771-0947',), '1771:2F37': ('omit-1771-2f37',), '214B:1F87': ('omit-214b-1f87',), '0791:9079': ('omit-0791-9079',),
                 '0791:58E1': ('countdown-double',), '0791:2A6D': ('slot-side-12',), '0791:2648': ('seed-year-not-incremented',)}


# T52: the port variants of the mid batch (a row with two runs both, by seed)
MID_VARIANTS = {'0791:0441': ('omit-0791-0441',), '1771:1289': ('omit-1771-1289',), '1771:55FC': ('next-write-omitted',), '0791:CB7D': ('restore-energy-omitted',),
                '000E:544D': ('news-draw-dropped', 'news-order-swapped'), '1771:3431': ('tactic-element-2-for-1',)}


# T53: the port variants of the geometry batch (a row with two runs both, by seed)
GEO_VARIANTS = {'1771:7E4A': ('age-increment-dropped',), '0791:2B28': ('slot-side-12',), '0791:2AD4': ('slot-side-12',), '0791:2AA3': ('slot-side-12',),
                '000E:5E6C': ('stage-news-draw-dropped',), '1771:5D02': ('list-not-shifted', 'kind-not-raised')}


# T54: the port variants of the ninth batch (a row with two runs both, by seed)
ORD_VARIANTS = {'1771:7FB1': ('pool-scorer-write-dropped',), '1771:4D8A': ('omit-1771-4d8a',), '0791:C50C': ('omit-0791-c50c',),
                '1771:5D94': ('group-not-written', 'managed-not-marked'), '0791:AC67': ('bench-tie-replaces',),
                '0791:CAB0': ('man-best-reversed', 'man-tie-replaces')}


# T55: the port variants of the takers batch
TAK_VARIANTS = {'214B:0350': ('omit-214b-0350',), '0791:054C': ('omit-0791-054c',), '0791:0712': ('omit-0791-0712',),
                '1771:5E3A': ('sides-not-swapped', 'bonus-on-every-kind'), '1771:3BD3': ('omit-1771-3bd3',)}


# T56: the port variants
CARD_VARIANTS = {'1771:42BC': ('omit-1771-42bc',), '0791:9B93': ('order-no-pushback',)}


# T57: the port variant
SHOOT_VARIANTS = {'0791:2F28': ('own-half-zero',)}


# T59: the port variant
PROMPT_VARIANTS = {'0791:CC7B': ('enter-keeps-current',)}


# T60: the port variants
STOP_VARIANTS = {'0791:82EB': ('offside-same-side',), '0791:9119': ('referee-still',), '0791:7CC5': ('form-delta-doubled',)}


# T61: the port variants
KICK_VARIANTS = {'0791:34C1': ('launch-reverse-x',), '0791:3C3F': ('shot-skip-jitter',)}
GOAL_VARIANTS = {'0791:65FE': ('swing-reversed',), '0791:C173': ('tactics-gap-1',)}
FOUL_VARIANTS = {'0791:A2E6': ('run-direction-4',)}
SWAP_VARIANTS = {'0791:230C': ('sort-ties',)}
LEAF_VARIANTS = {'0791:05C6': ('omit-0791-05c6',), '0791:0691': ('omit-0791-0691',), '0791:0000': ('omit-0791-0000',), '0791:0106': ('omit-0791-0106',)}
PASS_VARIANTS = {'0791:3111': ('pass-always-replace',), '0791:5E41': ('deflect-step-3',), '0791:5F8A': ('loose-line-0x23',)}


VIEW_VARIANTS = {a: ('omit-' + a.replace(':', '-').lower(),) for a in cases.VIEW}
VIEW_VARIANTS['1771:958D'] += ('table-default-group-two',)


LAST_VARIANTS = {
    '0791:DC7E': ('swap-omitted', 'ties-replace'),
    '1771:3E2F': ('mark-hi-excl',),
    '0791:A75D': ('omit-0791-a75d',),
    '1771:4E22': ('omit-1771-4e22',),
    '1771:157D': ('omit-1771-157d',),
    '1771:1981': ('tactics-adjacent-bit',),
    '0791:ED8A': ('menu-tactics-wrong-country', 'tactics-change-unflagged'),
    '1771:82BD': ('group-points-bonus', 'group-points-one'),
    '0791:DEA6': ('pool-gate-omitted', 'pool-index-off-by-one', 'pool-scroll-omitted', 'squad-mark-clear-omitted', 'squad-word-swap-omitted'),
    '0791:E2E6': ('pool-view-base-omitted', 'pool-view-cursor-attribute-off-by-one', 'pool-view-highlight-omitted', 'pool-view-return-ax-clobbered', 'pool-view-row-off-by-one'),
    '0791:E44F': ('request-not-set',),
    '0791:E022': ('form-not-swapped',),
    '0791:EA09': ('keeper-check-inverted',),
    '1771:517A': ('sort-bytes-unswapped',),
}


DEAD_VARIANTS = {'0791:69BD': ('kickoff-depth-dropped',), '0791:6E11': ('side-swapped',), '0791:7069': ('throw-step-3',),
                 '1771:6617': ('rounds-of-next-param', 'mark-ff'), '1771:63A4': ('manager-score-reset-dropped',),
                 '1771:6730': ('qualifying-draw-order-reversed', 'qualifying-group-plus-one'), '1771:6B55': ('continental-host-bound-seven',),
                 '1771:6E59': ('continental-third-place-opponent',), '1771:71B2': ('world-host-bound-seven',),
                 '1771:74BE': ('world-third-place-opponent',)}


MATCH_VARIANTS = {'0791:970C': ('clock-reload',), '0791:9B0C': ('extra-time-short',), '0791:0C65': ('omit-0791-0c65',),
                  '0791:15B9': ('omit-0791-15b9',), '0791:A4A1': ('budget-kind-inverted',), '0791:B602': ('scorer-draw-29', 'credit-twice'),
                  '0791:D47E': ('goal-plus-one',), '0791:D050': ('winner-count-two',),
                  '1771:3558': ('rolled-energy-plus-one',), '1771:3651': ('recovered-energy-plus-one',)}
PRESS_VARIANTS = {'000E:01FA': ('unmanage-manager-write-dropped',), '000E:045D': ('crowd-draw-dropped',),
                  '000E:11D9': ('result-draw-dropped', 'result-text-inverted'), '000E:26F2': ('secondary-draw-dropped', 'secondary-text-byte-flipped'),
                  '000E:319B': ('headline-draw-dropped', 'sack-threshold-minus-one'), '000E:3CC8': ('statistics-draw-dropped',),
                  '000E:4440': ('statistics-draw-dropped',), '000E:4A87': ('statistics-draw-dropped',)}
LAST73_VARIANTS = {'000E:6685': ('news-second-draw-dropped',), '000E:6CA7': ('finals-mark-dropped', 'confidence-managed-only'),
                   '000E:50D4': ('retire-news-draw-dropped', 'retire-news-age-text-dropped', 'retire-news-flag-inverted'),
                   '000E:54F0': ('replacement-first-draw-dropped', 'replacement-pool-count-dropped', 'replacement-count-limit-off-by-one'),
                   '000E:56F3': ('retirement-flag-write-dropped', 'retirement-announce-dropped', 'retiree-record-not-cleared'),
                   '000E:57E5': ('scan-squad-ends-early', 'scan-pool-start-not-decremented'),
                   '1771:1B2E': ('rank-compare-inclusive-dropped', 'rank-shift-short'),
                   '000E:5AC5': ('finals-flag-write-dropped', 'finals-heading-draw-dropped'),
                   '000E:5CF4': ('finals-window-test-inverted', 'finals-manager-restore-dropped'),
                   '000E:772A': ('action-finals-before-retirements', 'action-next-manager-dropped'),
                   '1771:7E80': ('replacement-draw-dropped',),
                   '1771:80DA': ('year-branch-in-season', 'year-word-dropped', 'best-result-computer', 'best-result-inclusive', 'history-shift-reversed'),
                   '000E:60CB': ('stage-news-cursor-not-restored',),   # `stage-news-draw-dropped` drops a draw 60CB itself never makes
                   '1771:8208': ('ageing-gate-skipped', 'playoff-flag-from-4', 'stage-4-one-round')}
SCREEN_VARIANTS = {'0791:B19D': ('trial-no-goal',), '0791:D733': ('energy-no-decay', 'stats-no-shot')}


def row_variants(address):
    """The port variant a row's odd seeds ask for (none for most rows)."""
    return DEAD_VARIANTS[address] if address in DEAD_VARIANTS else ('wrap-high-inclusive',) if address in ('214B:1C86', '214B:1D6F') else ('probe-alt',) if address == '0791:FFF2' else ('centering-width-minus-one',) if address == '000E:03C4' else ('clamp-high-uses-lo',) if address == '214B:2000' else ('omit-214b-00db',) if address == '214B:00DB' else ('omit-214b-1e09',) if address == '214B:1E09' else ('omit-214b-13c5',) if address == '214B:13C5' else ('omit-0791-0481',) if address == '0791:0481' else ('omit-0791-a699',) if address == '0791:A699' else ('omit-1771-3ae2',) if address == '1771:3AE2' else ('retirement-threshold-plus-one',) if address == '1771:7F40' else ('penalty-strip-4',) if address == '0791:2E82' else ('three-builds-four', 'four-builds-three') if address == '1771:76B1' else ('omit-1771-11e1',) if address == '1771:11E1' else ('confidence-plus-one',) if address == '0791:B364' else ('omit-0791-04c9',) if address == '0791:04C9' else {**NEXT_VARIANTS, **TINY_VARIANTS, **MID_VARIANTS, **GEO_VARIANTS, **ORD_VARIANTS, **TAK_VARIANTS, **CARD_VARIANTS, **SHOOT_VARIANTS, **PROMPT_VARIANTS, **STOP_VARIANTS, **KICK_VARIANTS, **PASS_VARIANTS, **LEAF_VARIANTS, **SWAP_VARIANTS, **FOUL_VARIANTS, **GOAL_VARIANTS, **VIEW_VARIANTS, **LAST_VARIANTS, **SCREEN_VARIANTS, **MATCH_VARIANTS, **PRESS_VARIANTS, **LAST73_VARIANTS}.get(address, ())


def case_texts(address, far, count, chain=False, variants=()):
    """The cases of one row, in seed order: what `one` runs and what its `case_digest` covers (PR #81 review F2: a test recomputes the
    digests of a receipt from the committed generator with this)."""
    for seed in range(count):
        extra = list(cases.chain_lines(seed)) if chain else []
        if variants and seed % 2:
            extra.append(f'variant {variants[(seed // 2) % len(variants)]}')       # T49: a row with two variants runs both (one variant: the first, as before)
        yield cases.case_text(address, far, seed, chain=extra)


def one(address, far, name, count, tmp, chain=False, variants=()):
    calls = collections.Counter()
    paths = set()
    errors = collections.Counter()
    diffs = []
    same = 0
    ends = collections.Counter()
    digest = hashlib.sha256()                      # T36 review F1: the cases themselves, so a receipt shows what was generated
    for seed, text in enumerate(case_texts(address, far, count, chain, variants)):
        path = Path(tmp) / 'c.case'
        path.write_text(text)
        digest.update(text.encode())
        expected = oracle.run(oracle.parse(text))
        log = expected.splitlines()
        calls[sum(1 for l in log if l.startswith('call '))] += 1
        paths.add(tuple(l.split()[1] for l in log if l.startswith('call ')) + tuple(l[:48] for l in log if l.startswith('error ')))
        for l in log:
            if l.startswith('error '):
                errors[l[:48]] += 1
            if l in ('stopped', 'not-returned', 'capped'):
                ends[l] += 1
        problem = compare.compare(path, expected)
        if problem:
            diffs.append((seed, problem))
        else:
            same += 1
    row = dict(name=name, cases=count, same=same, guest_calls_per_case=dict(sorted(calls.items())), distinct_call_sequences=len(paths),
               errors=dict(errors), differences=diffs[:5], case_digest=digest.hexdigest())
    if chain:
        row['chain_ends'] = dict(ends)
    print(f'{address} {name:26s} {"chain " if chain else ""}{same}/{count} equal  sequences {len(paths):3d}  guest calls per case {dict(sorted(calls.items()))}'
          + (f'  errors {dict(errors)}' if errors else '') + (f'  ends {dict(ends)}' if chain else ''), flush=True)
    return row, bool(diffs)


def all_rows(only=()):
    """The rows of a whole run, in the order they run: (section of the receipt, address, far, name)."""
    names = {a: n for a, _, n in ROUTINES + PROBES}
    rows = [('routines', address, far, name) for address, far, name in ROUTINES]
    rows += [('probes', address, far, name) for address, far, name in PROBES]
    rows += [('chain', address, cases.ENTRIES[address], names[address]) for address in CHAIN]
    return [row for row in rows if not only or row[1] in only]


def shard(spec, rows):
    """T69: `k/n` keeps every n-th row from the k-th, so the n shards partition the rows; no spec keeps them all."""
    if not spec:
        return rows
    k, _, n = spec.partition('/')
    k, n = int(k), int(n)
    if not 0 <= k < n:
        raise ValueError(f'SHARD {spec}: want k/n with 0 <= k < n')
    return rows[k::n]


def main(count, out):
    only = set(os.environ.get('ROWS', '').split(',')) - {''}     # T36: ROWS=addr,addr runs only those rows (a re-run after a generator change)
    spec = os.environ.get('SHARD', '')                           # T69: SHARD=k/n runs one of n disjoint parts of them (CI's `cases` job)
    report = {'routines': {}, 'probes': {}, 'chain': {}}
    failed = False
    with tempfile.TemporaryDirectory() as tmp:
        for section, address, far, name in shard(spec, all_rows(only)):
            if section == 'routines':
                assert cases.ENTRIES.get(address, far) == far, address
            if section == 'chain':
                row, bad = one(address, far, name, count, tmp, chain=True)
            else:
                row, bad = one(address, far, name, count, tmp, variants=row_variants(address))
            report[section][address] = row
            failed |= bad
    # T36 review F12: a receipt says whether it is a whole run or a ROWS subset (the older receipts have no such key)
    report['meta'] = receipt_meta(count, only, spec)
    with open(out, 'x') as f:
        json.dump(report, f, indent=1, sort_keys=True)
    sys.exit(1 if failed else 0)


if __name__ == '__main__':
    main(int(sys.argv[1]), sys.argv[2])
