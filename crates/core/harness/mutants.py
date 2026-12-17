"""T31 M2: the harness has teeth. Each mutant changes one line of the Rust core, rebuilds, and runs the cases of the
routine(s) it touches; the harness must report a difference. The source files are restored from their saved contents
after every mutant (and at the end), never by git.

    python mutants.py N OUT.json [SELECT]       run (rebuilds the core per mutant); SELECT: only mutants whose text contains it
    python mutants.py --check RECEIPT.json ...  no rebuild: the gate over receipts already written (CI runs this)

The gate (PR #79 review F2): every mutant not labelled EQUIVALENT must differ in at least one case, and a mutant
labelled EQUIVALENT must differ in none. A violation exits 1 (after the receipt is written).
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
    ('frame.rs', 'self.expect_sp = if !c.caller_pops {', 'self.expect_sp = if c.caller_pops || true {', ['0791:6FB6', '0791:FFF0'],
     'T34 caller_pops ignored (was EQUIVALENT in T31, where no routine sets it: caught through the synthetic probe_long)'),
    # ---- T34: the four routines of the second sample and the entry forms they and the probes exercise -------------------
    ('rtl.rs', 'if dividend_negative != divisor_negative {', 'if dividend_negative == divisor_negative {', ['23E4:0294'],
     'T34 the quotient sign test of sys_long_div'),
    ('rtl.rs', 'if (value & 0xFF).count_ones() % 2 == 0 {', 'if (value & 0xFFFF).count_ones() % 2 == 0 {', ['23E4:0294'],
     'T34 the parity flag of the pushed flags words (or_flags)'),
    ('rtl.rs', 'r.set(Reg::Sp, sp + 6);', 'r.set(Reg::Sp, sp + 8);', ['23E4:0294'],
     'EQUIVALENT: sys_long_div sets SP, but Regs.store without stack never stores SP and nothing taps it'),
    ('rtl.rs', 'lo > t_lo\n    };\n    if !wrap {\n        return ((v + delta) & M16, delta & M16, 0, "214B:1D2A"', 'lo >= t_lo\n    };\n    if !wrap {\n        return ((v + delta) & M16, delta & M16, 0, "214B:1D2A"',
     ['214B:1C86', '214B:1D6F'], 'T34 the lower-bound compare of wrap_add (negative delta)'),
    ('rtl.rs', 'variant == Some("wrap-high-inclusive")', 'variant == Some("wrap-high-inclusive-x")', ['214B:1C86', '214B:1D6F'],
     'T34 the port variant is ignored (wrap-high-inclusive)'),
    ('rtl.rs', '&[ss, local, lo & 0xFF, hi & 0xFF, delta]', '&[ss, local, lo & 0xFF, hi, delta]', ['214B:1D6F'],
     'T34 a pushed argument of the nested invoke is not masked to a byte'),
    ('rtl.rs', 'let at = code_at(h, "214B:1D9E");', 'let at = code_at(h, "214B:1D9F");', ['214B:1D6F'], 'T34 the instruction named by the final byte write'),
    ('regs.rs', 'r.push(h, ret_ip as u32)?;', 'r.push(h, ret_ip as u32 + 1)?;', ['214B:1D6F'], 'T34 the return word invoke pushes'),
    ('dos.rs', 'r.set(Reg::Bx, 0x45);', 'r.set(Reg::Bx, 0x46);', ['235C:0000'], 'T34 the word pushed as the interrupt return offset'),
    ('dos.rs', 'r.set(Reg::Bx, number << 2);', 'r.set(Reg::Bx, number << 1);', ['235C:0000'], 'T34 the vector number times four'),
    ('dos.rs', 'Call::new(&target, &[saved_flags], "235C:0045", true)', 'Call::new(&target, &[saved_flags], "235C:0046", true)',
     ['235C:0000'], 'T34 the interrupt call return address'),
    ('dos.rs', 'h.set_reg(Reg::Ds, restored_ds)?;', 'h.set_reg(Reg::Ds, input_ds)?;', ['235C:0000'], 'T34 the DS restored at the end'),
    ('dos.rs', 'store(h, &mut r, v, "0055")?;', 'store(h, &mut r, v, "0056")?;', ['235C:0000'], 'T34 the instruction named by a record write'),
    ('frame.rs', '(self.sp as i64 + self.entry.return_stack_delta as i64)', '(self.sp as i64 - self.entry.return_stack_delta as i64)',
     ['235C:0000', '0791:FFF2'], 'T34 return_stack_delta: the sign (dos_msdos -2, probe_delta +2)'),
    ('frame.rs', '(self.sp as i64 + self.entry.return_stack_delta as i64)', '(self.sp as i64 + 0 * self.entry.return_stack_delta as i64)',
     ['235C:0000'], 'T34 return_stack_delta dropped (the one real routine that uses it)'),
    ('frame.rs', 'if self.entry.long {', 'if false {', ['0791:FFF0'], 'T34 long: DX not set from the value (only the probe returns a value with long)'),
    ('frame.rs', '((v >> 16) & 0xFFFF) as u32)?;', '((v >> 8) & 0xFFFF) as u32)?;', ['0791:FFF0'], 'T34 long: the high word taken from the wrong shift'),
    ('frame.rs', 'Ok(h.reg(Reg::Ss)? == self.ss && h.reg(Reg::Sp)? == self.expect_sp)', 'Ok(h.reg(Reg::Ss)? == self.ss && (h.reg(Reg::Sp)? == self.expect_sp || true))',
     [('0791:717F', 'chain'), ('0791:6FB6', 'chain')], 'T34 `returned` accepts a return with SP off (the badret chain cases)'),
    ('frame.rs', 'self.after_sp.wrapping_sub(2 * c.args.len() as u32) & 0xFFFF', 'self.after_sp.wrapping_sub(2 * c.args.len() as u32 + 2) & 0xFFFF',
     ['0791:FFF0'], 'T34 caller_pops: the stack pointer the call returns to'),
    ('probe.rs', 'variant == Some("probe-alt")', 'variant == Some("probe-alt-x")', [('0791:FFF2', 'variant:probe-alt')], 'T34 the variant of the probe is ignored'),
    # ---- PR #79 review F3: the helper `nested` (the caller's frame), read only by the restart routines -----------------
    ('idiom.rs', 'let v = ss16(h, r, bp + 4)?;\n    r.set(Reg::Di, v);\n    for _', 'let v = ss16(h, r, bp + 6)?;\n    r.set(Reg::Di, v);\n    for _',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the frame pointer read one word off (bp + 4 -> bp + 6)'),
    ('idiom.rs', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);', 'let es = ss16(h, r, di + 10)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the far pointer segment read one word off (di + 8 -> di + 10)'),
    ('idiom.rs', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 6)?;\n    r.set(Reg::Es, es);', 'let es = ss16(h, r, di + 8)?;\n    let off = ss16(h, r, di + 4)?;\n    r.set(Reg::Es, es);',
     ['0791:70F6', '0791:6FEE', '0791:71E8'], 'F3 nested: the far pointer offset read one word off (di + 6 -> di + 4)'),
]


def build():
    subprocess.run(['cargo', 'build', '--release', '--quiet'], cwd=CRATE, check=True, capture_output=True)


def violations(report):
    """The mutants a receipt shows to be uncaught although not labelled equivalent, or caught although labelled so."""
    out = []
    for row in report:
        differing = sum(row['routines'].values())
        if row['equivalent'] and differing:
            out.append(f"{row['file']}: labelled EQUIVALENT but differs in {differing} cases: {row['what']}")
        if not row['equivalent'] and not differing:
            out.append(f"{row['file']}: not labelled EQUIVALENT but caught in no case: {row['what']}")
    return out


def check(paths):
    bad = []
    for path in paths:
        report = json.loads(Path(path).read_text())
        found = violations(report)
        print(f'{path}: {len(report)} mutants, {sum(1 for r in report if r["equivalent"])} equivalent, {len(found)} violations')
        bad += [f'{path}: {v}' for v in found]
    for line in bad:
        print('VIOLATION', line)
    return 1 if bad else 0


def main(count, out, select=None):
    report = []
    saved = {}
    try:
        for name, old, new, routines, what in MUTANTS:
            if select and select not in what and select not in old:
                continue
            path = CRATE / 'src' / name
            saved.setdefault(name, path.read_text())
            text = saved[name]
            assert text.count(old) == 1, (name, old[:40], text.count(old))
            path.write_text(text.replace(old, new))
            build()
            detected = {}
            with tempfile.TemporaryDirectory() as tmp:
                for spec in routines:
                    routine, mode = (spec, None) if isinstance(spec, str) else spec
                    far = cases.ENTRIES.get(routine, True)
                    bad = 0
                    for seed in range(count):
                        p = Path(tmp) / 'c.case'
                        extra = cases.chain_lines(seed) if mode == 'chain' else [f'variant {mode[8:]}'] if mode and mode.startswith('variant:') and seed % 2 else []
                        p.write_text(cases.case_text(routine, far, seed, chain=extra))
                        bad += compare.compare(p) is not None
                    detected[routine + (f' ({mode})' if mode else '')] = bad
            path.write_text(saved[name])
            report.append(dict(file=name, what=what, routines=detected, cases=count,
                               equivalent=what.startswith('EQUIVALENT:')))
            print(f'{name:12s} {what:70s} differing cases {detected}', flush=True)
    finally:
        for name, text in saved.items():
            (CRATE / 'src' / name).write_text(text)
        build()
    return finish(report, out)


def finish(report, out):
    """Write the receipt, then the gate: the exit status of a run (1 for a violation)."""
    with open(out, 'x') as f:
        json.dump(report, f, indent=1)
    found = violations(report)
    for line in found:
        print('VIOLATION', line)
    return 1 if found else 0


if __name__ == '__main__':
    if sys.argv[1] == '--check':
        sys.exit(check(sys.argv[2:]))
    sys.exit(main(int(sys.argv[1]), sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else None))
