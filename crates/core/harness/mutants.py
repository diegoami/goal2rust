"""T31 M2: the harness has teeth. Each mutant changes one line of the Rust core, rebuilds, and runs the cases of the
routine(s) it touches; the harness must report a difference. The source files are restored from their saved contents
after every mutant (and at the end), never by git.

    python mutants.py N OUT.json
"""
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE.parent
sys.path.insert(0, str(HERE))
import cases  # noqa: E402
import compare  # noqa: E402

MUTANTS = [
    ('real.rs', 'q.flags ^= CF;', 'q.flags |= CF;', ['23E4:0C93'], 'a flag toggle made a set (add_real, subtract path)'),
    ('real.rs', 'let v = q.sub(cx, 0x8081, 16, 0);', 'let v = q.sub(cx, 0x8082, 16, 0);', ['23E4:0CA5'], 'a constant in multiply_real'),
    ('restarts.rs', 'wds8(h, 0x830C, 0, "6ABF")?;', 'wds8(h, 0x830C, 1, "6ABF")?;', ['0791:6AAD'], 'a written value (kickoff_taken)'),
    ('restarts.rs', 'guest!(cx, r, "2CC5", [seg, off], "7106", true);', 'guest!(cx, r, "2CC5", [seg, off], "7107", true);',
     ['0791:70F6'], 'a return address (corner_taker)'),
    ('restarts.rs', 'set_al(h, &mut r, if s8(a) > 0 { 1 } else { 0 })?;', 'set_al(h, &mut r, if s8(a) >= 0 { 1 } else { 0 })?;',
     ['0791:6E6E'], 'a signed comparison (dead_ball_corner)'),
    ('idiom.rs', 'let es = ss16(h, r, bp + 8)?;\n    let bp = get(h, r, Reg::Bp)?;\n    let off = ss16(h, r, bp + 6)?;',
     'let off = ss16(h, r, bp + 6)?;\n    let bp = get(h, r, Reg::Bp)?;\n    let es = ss16(h, r, bp + 8)?;', ['0791:715A'],
     'EQUIVALENT: the order of two untapped stack reads (own): the oracle contract cannot see it'),
    ('restarts.rs', '            wds8(h, 0x9B55, 1, "6ABA")?;\n            wds8(h, 0x830C, 0, "6ABF")?;\n            wds8(h, 0x8323, 0, "6AC4")?;\n            let word = ds16(h, 0x824)?;\n            let (seg, off) = own(h, &mut r)?;',
     '            let (seg, off) = own(h, &mut r)?;\n            wds8(h, 0x9B55, 1, "6ABA")?;\n            wds8(h, 0x830C, 0, "6ABF")?;\n            wds8(h, 0x8323, 0, "6AC4")?;\n            let word = ds16(h, 0x824)?;',
     ['0791:6AAD'], 'the order of a tapped read and three writes (kickoff_taken)'),
    ('idiom.rs', 'r.set(Reg::Di, a + 0x80E8);', 'r.set(Reg::Di, a + 0x80E9);', ['0791:6FB6'], 'a table base (holder_record)'),
    ('frame.rs', 'words.push(roff);', 'words.insert(0, roff);', ['0791:6DEA'], 'the word order of a call (return address first)'),
    ('frame.rs', 'h.set_reg(Reg::Sp, (sp + 2 + self.entry.pop) & 0xFFFF)?;', 'h.set_reg(Reg::Sp, (sp + 4 + self.entry.pop) & 0xFFFF)?;',
     ['0791:6FB6'], 'the stack pointer after a near return'),
    ('frame.rs', 'self.expect_sp = if !c.caller_pops {', 'self.expect_sp = if c.caller_pops || true {', ['0791:6FB6'],
     'EQUIVALENT: expect_sp for caller_pops, which none of these routines sets'),
]


def build():
    subprocess.run(['cargo', 'build', '--release', '--quiet'], cwd=CRATE, check=True, capture_output=True)


def main(count, out):
    report = []
    saved = {}
    try:
        for name, old, new, routines, what in MUTANTS:
            path = CRATE / 'src' / name
            saved.setdefault(name, path.read_text())
            text = saved[name]
            assert text.count(old) == 1, (name, old[:40], text.count(old))
            path.write_text(text.replace(old, new))
            build()
            detected = {}
            with tempfile.TemporaryDirectory() as tmp:
                for routine in routines:
                    far = cases.ENTRIES.get(routine, True)
                    bad = 0
                    for seed in range(count):
                        p = Path(tmp) / 'c.case'
                        p.write_text(cases.case_text(routine, far, seed))
                        bad += compare.compare(p) is not None
                    detected[routine] = bad
            path.write_text(saved[name])
            report.append(dict(file=name, what=what, routines=detected, cases=count,
                               equivalent=what.startswith('EQUIVALENT')))
            print(f'{name:12s} {what:70s} differing cases {detected}', flush=True)
    finally:
        for name, text in saved.items():
            (CRATE / 'src' / name).write_text(text)
        build()
    with open(out, 'x') as f:
        json.dump(report, f, indent=1)


if __name__ == '__main__':
    main(int(sys.argv[1]), sys.argv[2])
