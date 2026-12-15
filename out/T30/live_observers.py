"""Six-scenario T30 live-callback matrix.

In canonical mode no source or artifact may change while running; --development keeps the
earlier development-only report. Keep every failed epoch before retrying.

Each scenario injects a callback through the real site/write listener APIs at
a defined moment of a controlled run, requires the oracle and the candidate
to stay equal and record the same hits, and requires a mutation-disabled
reference to differ in a witness tied to the intended read, guest packet or
result (not in any byte, which the fixture itself may change). The 333F root
hook sets the DS:8325 gate in the mutated run AND in its mutation-disabled
baseline, so both start from the same conditions and every case walks the
full path.
"""
import argparse, hashlib, json, os, sys, time
from pathlib import Path
sys.path[:0] = [str(Path(__file__).resolve().parent)]
import capture_support as pure
sys.path[:0] = [str(pure.BASE / 'engine/tests'), str(pure.BASE / 'engine/python')]
from test_offside_candidate import *
from cloud_gate import wait_idle

SCENARIOS = (
    'parent-frame-pointer-reread-through-live-SS-at-3365',
    'resume-AX-captured-by-cbw-before-live-mutation',
    'loop-local-word-reread-in-changed-live-SS',
    'upper-local-word-reread-in-changed-live-SS',
    'seg-reread-split-from-off-capture-at-second-launch',
    'captured-index-word-mutated-after-capture-at-30F9',
)
ROOT_333F, ROOT_30EA = '0791:333F', '0791:30EA'
STUB = (0, 1, 0xffff, 0x8000)
OLD_AT = {c: c.at for c in (Oracle, PortMachine)}
OLD_WRITE = {c: c.on_write for c in (Oracle, PortMachine)}
ctx = {}
def put(m, a, v, n=1): m._memory[a:a+n] = (v & ((1 << (8*n))-1)).to_bytes(n, 'little')
def hit(key): ctx['hits'][key] = ctx['hits'].get(key, 0) + 1
def at(m, site, fn):
    def wrapped(replay):
        fn(replay)
        if replay or ctx['scenario'] is None:
            return
        regs = m._registers
        if site == ROOT_333F and not replay:
            ss = (regs['ss'] & 65535) * 16
            sp = regs['esp'] & 65535
            ctx.update(ss=ss, sp=sp, ds=m.DS * 16, parent=(sp + 0x42) & 65535)
            put(m, ctx['ds'] + 0x8325, 1)       # the same fixture in the mutated run and its baseline
        if site == ROOT_30EA and not replay and ctx['scenario'] == SCENARIOS[5]:
            ctx.update(ss=(regs['ss'] & 65535) * 16, sp=regs['esp'] & 65535)
        if site == '0791:3365' and not replay and ctx['mutate'] and 'ss' in ctx:
            if ctx['scenario'] == SCENARIOS[0]:
                put(m, ctx['ss'] + ((ctx['parent'] + 6) & 65535), 0x300, 2)
                put(m, ctx['ss'] + ((ctx['parent'] + 8) & 65535), 0x7000, 2)
                hit('parent-pointer-live-reread')
            if ctx['scenario'] == SCENARIOS[4]:
                ctx['at3365'] = True; ctx['ss_count'] = 0
        if site == '0791:30F9' and not replay and ctx['mutate'] and ctx['scenario'] == SCENARIOS[1]:
            stub = STUB[ctx['case'] % 4]
            regs['eax'] = (regs['eax'] & 0xffff0000) | (1 if stub != 1 else 0)
            hit('AX-captured-at-2974-resume')
        if site == '0791:30F9' and not replay and ctx['mutate'] and ctx['scenario'] == SCENARIOS[5]:
            # 30EA captured its index argument at entry (mem.arg(2)); rewrite the stack word afterwards.
            at_word = ctx['ss'] + ((ctx['sp'] + 4 + 4) & 65535)
            old = int.from_bytes(m._memory[at_word:at_word+2], 'little')
            put(m, at_word, (old + 7) & 65535, 2)
            hit('index-word-rewritten-after-capture')
    return OLD_AT[type(m)](m, site, wrapped)
def on_write(m, lo, hi, fn):
    original_io = m.io_tap
    def io(kind, a, value):
        original_io(kind, a, value)
        if not ctx['mutate']:
            return
        if ctx.get('swapped') and not ctx.get('restored') and kind == 'g' and a == 'ss':
            for off, v in ctx['mirror']:
                put(m, ctx['ss'] + off, v, 2)
            m._registers['ss'] = 0x2000
            ctx['restored'] = True
            return
        if not ctx.get('at3365') or kind != 'g':
            return
        if ctx['scenario'] == SCENARIOS[4] and a == 'ss':
            ctx['ss_count'] += 1
            if ctx['ss_count'] == 3:
                put(m, ctx['ss'] + ((ctx['parent'] + 8) & 65535), 0x7000, 2)
                hit('seg-reread-live-stack')
    def wrapped(a, n, value):
        fn(a, n, value)
        if not ctx['mutate'] or 'ss' not in ctx or ctx.get('swapped'):
            return
        stub = STUB[ctx['case'] % 4]
        if ctx['scenario'] == SCENARIOS[2] and a == ctx['ss'] + ((ctx['sp'] - 4) & 65535):
            alt = 0x90000
            m._memory[alt:alt+65536] = m._memory[ctx['ss']:ctx['ss']+65536]
            put(m, alt + ((ctx['sp'] - 4) & 65535), (stub + 3) & 65535, 2)
            put(m, alt + ((ctx['sp'] - 6) & 65535), (stub + 3) & 65535, 2)
            m._registers['ss'] = 0x9000
            ctx['swapped'] = True
            ctx['mirror'] = [((ctx['sp'] - 4) & 65535, (stub + 3) & 65535), ((ctx['sp'] - 6) & 65535, (stub + 3) & 65535)]
            hit('loop-local-live-SS-swap')
        if ctx['scenario'] == SCENARIOS[3] and a == ctx['ss'] + ((ctx['sp'] - 6) & 65535):
            alt = 0x90000
            m._memory[alt:alt+65536] = m._memory[ctx['ss']:ctx['ss']+65536]
            put(m, alt + ((ctx['sp'] - 6) & 65535), (stub + 3) & 65535, 2)
            m._registers['ss'] = 0x9000
            ctx['swapped'] = True
            ctx['mirror'] = [((ctx['sp'] - 6) & 65535, (stub + 3) & 65535)]
            hit('upper-local-live-SS-swap')
    OLD_WRITE[type(m)](m, 0, 0x10ffff, wrapped)
    m.io_tap = io
def run(cls, case, scenario, mutate):
    ctx.clear(); ctx.update(scenario=scenario, mutate=mutate, case=case, hits={})
    root = ROOT_30EA if scenario in (SCENARIOS[1], SCENARIOS[5]) else ROOT_333F
    result, _, _ = exercise(cls, case, root=root, controlled=True, tapped=True, listener=True, loop_skip=False)
    assert result['error'] is None, (cls.__module__, case, scenario, result['error'])
    if mutate:
        assert ctx['hits'], (case, scenario)
        packets = [row[2] for row in result['log'] if row[0] == 'abi' and row[1] == '0791:30EA']
        if scenario == SCENARIOS[0]:
            assert len(packets) == 2 and packets[1][1] == 0x7000 and packets[1][2] == 1, (case, packets)
        if scenario == SCENARIOS[2] or scenario == SCENARIOS[3]:
            assert result['regs']['ss'] == 0x2000, (case, scenario)
        if scenario == SCENARIOS[4]:
            assert len(packets) == 2 and packets[1][1] == 0x7000, (case, packets)
    return result, dict(ctx['hits'])
def ax(result): return result['regs']['eax'] & 0xffff
def abi_rows(result): return [row[1:] for row in result['log'] if row[0] == 'abi']
def second_packet(result):
    rows = abi_rows(result)
    return rows[1] if len(rows) > 1 else None
# What each scenario's mutation must change, against the same-fixture baseline: the intended guest
# packet or returned AX, never an arbitrary byte (the fixture and the mutation itself write bytes).
WITNESS = {
    SCENARIOS[0]: lambda p, b: second_packet(p) is not None and second_packet(p) != second_packet(b),
    SCENARIOS[1]: lambda p, b: ax(p) != ax(b),
    SCENARIOS[2]: lambda p, b: abi_rows(p) != abi_rows(b) or ax(p) != ax(b),
    SCENARIOS[3]: lambda p, b: abi_rows(p) != abi_rows(b) or ax(p) != ax(b),
    SCENARIOS[4]: lambda p, b: second_packet(p) is not None and second_packet(p) != second_packet(b),
    # The index is captured at entry: the rewritten word must not change the returned AX or any guest packet.
    SCENARIOS[5]: lambda p, b: p['memory'] != b['memory'] and ax(p) == ax(b) and abi_rows(p) == abi_rows(b),
}
def main():
    parser = argparse.ArgumentParser(); parser.add_argument('--out', required=True)
    parser.add_argument('--development', action='store_true'); args = parser.parse_args()
    pure.verify(); wait_idle(); dest = Path(args.out); assert not dest.exists(); import goal2rust_engine
    sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
    files = sorted((pure.BASE / 'engine/src').glob('*.rs')) + [Path(__file__), pure.BASE / 'engine/tests/test_offside_candidate.py'] + sorted(Path(goal2rust_engine.__file__).parent.glob('*.so'))
    saved = {}
    if args.development:
        before = {str(p.relative_to(pure.BASE)): sha(p) for p in files}; folder = pure.BASE / '.cache/T30-development-sources'; folder.mkdir(exist_ok=True)
        for p in files:
            target = folder / sha(p)
            if not target.exists():
                with target.open('xb') as f: f.write(p.read_bytes())
            assert sha(target) == sha(p); saved[str(p.relative_to(pure.BASE))] = str(target.relative_to(pure.BASE))
    else:
        import evidence as e
        before = e.hashes()
    started = time.monotonic(); rows = {}
    for cls in (Oracle, PortMachine): cls.at = at; cls.on_write = on_write
    try:
        for scenario in SCENARIOS:
            row = rows[scenario] = dict(comparisons=0, effect_witnesses=0, hits={})
            for case in range(160):
                p, ph = run(Oracle, case, scenario, True); r, rh = run(PortMachine, case, scenario, True)
                assert p == r and ph == rh, (case, scenario, [key for key in p if p[key] != r[key]], ph, rh)
                baseline, _ = run(Oracle, case, scenario, False)
                row['comparisons'] += 1
                row['effect_witnesses'] += bool(WITNESS[scenario](p, baseline))
                for key, value in ph.items(): row['hits'][key] = row['hits'].get(key, 0) + value
            assert row['comparisons'] == row['effect_witnesses'] == 160 and all(row['hits'].values()), row
            print(scenario, row, flush=True)
    finally:
        for cls in (Oracle, PortMachine): cls.at = OLD_AT[cls]; cls.on_write = OLD_WRITE[cls]
    total = 160 * len(SCENARIOS)
    report = dict(pass_all=True, comparisons=total, scenarios=rows, pid=os.getpid(), pgid=os.getpgrp(),
                  script_sha256=sha(Path(__file__)), wall_s=time.monotonic() - started)
    if args.development:
        assert before == {str(p.relative_to(pure.BASE)): sha(p) for p in files}
        report.update(development_only=True, accepted_canonical_evidence=False,
                      executed_source_sha256=before, preserved_source_map=saved)
        with dest.open('x') as f: json.dump(report, f, indent=2, sort_keys=True); f.write('\n')
    else:
        e.write(dest, report, before)
    print('Live callback matrix passes', total, 'comparisons with positive witnesses', flush=True)
if __name__ == '__main__':
    main()
