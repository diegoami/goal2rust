"""T40: the disposition of the 26 blocking helper functions and the 52 library names of `out/T38/survey-v1.json`.

    python tools/t40_audit.py OUT.json

The survey's two lists are read from the receipt; the dispositions below are judgments (labelled so in the receipt), each made from the
oracle's source and the core's. `rust` names the Rust item where the disposition says there is one, and the harness test
`test_harness.T40Audit` checks that each named item exists in `crates/core/src`. Counts and names only: no byte of the original game.
"""
import hashlib
import json
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parents[1]

DISPOSITIONS = ('in_core', 'added_t40', 'module_plumbing', 'routine_wave', 'python_construct', 'typed_accessor', 'with_module')

# (disposition, rust item or None, note)
HELPERS = {
    'port/contests:_5049_end': ('routine_wave', None, 'an epilogue of routine 0791:5049, a generator only to be called with `yield from`'),
    'port/display:write_buffer_text': ('module_plumbing', None, 'the listing text call of `display`: `guest` with a fixed DI and a held-word SP shift'),
    'port/duels:_5b36_catch': ('routine_wave', None, '100 lines, the body of the keeper catch of 0791:5B36'),
    'port/frame:go': ('module_plumbing', None, 'a call through the `SITES` table of `frame`'),
    'port/news:_result_call': ('module_plumbing', None, 'a guest call that pops the callee words first; has the `result-draw-dropped` variant'),
    'port/positioning:guest': ('module_plumbing', None, '`guest` with AX / DX preset and the result masked to 16 bits'),
    'port/positioning:near': ('module_plumbing', None, '`positioning.guest` with far=False'),
    'port/positioning:push_word': ('added_t40', 'push_word', 'a push kept live across the next guest call, straight to SS:SP'),
    'port/positioning:same': ('module_plumbing', None, '`positioning.guest` with far=True and the 0791 segment'),
    'port/positioning:w16': ('added_t40', 'w16_at', 'a store at the linear address `address + k`'),
    'port/positioning:w8': ('added_t40', 'w8_at', 'a store at the linear address `address + k`'),
    'port/preplay:_callw': ('module_plumbing', None, 'a guest call that pops the callee words first, as `news._result_call`'),
    'port/quick:_call': ('module_plumbing', None, 'a guest call with its words popped first'),
    'port/route:at': ('module_plumbing', None, 'formats `000E:XXXX`'),
    'port/runtime:_py_concat': ('added_t40', 'py_concat', 'Pascal string concatenation saturating at 255'),
    'port/runtime:_py_copy': ('added_t40', 'py_copy', 'Pascal `Copy(s, index, count)`'),
    'port/runtime:str_of_long': ('added_t40', 'str_of_long', 'Pascal `Str(value:width, s)` without the guest-memory shell'),
    'port/runtime:str_of_long_core': ('routine_wave', None, '23E4:12F6 itself: runs guest code and stores into guest memory'),
    'port/runtime:unpack_to_buffer': ('routine_wave', None, '214B:0329: runs the screen unpacker through `invoke`'),
    'port/setup:guest': ('module_plumbing', None, '`guest` with a segment default for the target and the return address'),
    'port/setup:w8': ('in_core', 'wb', '`mem.w8(mem.addr(r.es, r.di + k), value & 0xFF, at)` is `idiom::wb`'),
    'port/setup:wd16': ('in_core', 'wds16', '`mem.wds16(off & M16, value & M16, at)`'),
    'port/setup:wd8': ('in_core', 'wds8', '`mem.wds8(off & M16, value & 0xFF, at)`'),
    'port/silent:_at': ('module_plumbing', None, 'formats `SEG:XXXX`'),
    'port/stages:_stage_qualified': ('routine_wave', None, '134 lines, the body of a news stage'),
    'port/takers:guest': ('module_plumbing', None, '`guest` that first takes the earlier argument words of the site from the `EARLIER_ARGS` table'),
}

NAMES = {
    'c:builtin:int': ('python_construct', None, 'integer conversion: a Rust cast'),
    'n:Continue': ('python_construct', None, '`continue`'),
    'c:mem.enter': ('in_core', 'enter', '`Regs::enter` (push bp; mov bp, sp; sub sp, size)'),
    'c:mem.arg': ('in_core', 'arg16', '`idiom::arg16` / `arg8`, and `host::args`'),
    'c:mem.wds16': ('in_core', 'wds16', '`idiom::wds16`'),
    'c:builtin:AssertionError': ('python_construct', None, '`assert!` or an error value'),
    'n:FloorDiv': ('in_core', 'floor_div', '`floor::floor_div` (T36)'),
    'sp:floordiv_data': ('in_core', 'floor_div', '`floor::floor_div` and `floor_mod` (T36)'),
    'n:Or': ('python_construct', None, '`||` (the operands are bools in the routines that use it)'),
    'c:Regs.arith': ('in_core', 'arith', '`Regs::arith`'),
    'c:obj.w16': ('in_core', 'write', '`Host::write` of two bytes, or `idiom::ww` / `wds16`'),
    'c:obj.u8': ('in_core', 'u8', '`Host::u8`'),
    'n:List': ('python_construct', None, 'a `Vec` or an array'),
    'c:builtin:getattr': ('typed_accessor', 'get', 'owner decision 2026-12-18: the register is named at translation time and read with `Regs::get`'),
    'y:from:far': ('module_plumbing', None, 'a `yield from` of a far guest call: `idiom::guest` with far = true'),
    'c:builtin:abs': ('python_construct', None, '`i32::abs` on a signed word'),
    'c:builtin:setattr': ('typed_accessor', 'set', 'owner decision 2026-12-18: the register is named at translation time and written with `Regs::set`'),
    'c:obj.w8': ('in_core', 'write', '`Host::write` of one byte, or `idiom::wb` / `wds8`'),
    'c:unknown:Rec': ('with_module', None, 'a record class local to a module: written with its module'),
    'c:builtin:bytes': ('python_construct', None, 'a `Vec<u8>`'),
    'y:from:near': ('module_plumbing', None, 'a `yield from` of a near guest call: `idiom::guest` with far = false'),
    'c:Regs._put': ('added_t40', 'put16', '`Regs::put8` / `put16`: a pending stack write at any SS offset'),
    'c:obj.u16': ('in_core', 'u16', '`Host::u16`'),
    'y:go': ('module_plumbing', None, 'a `yield from` of `frame.go`: a call through the `SITES` table of `frame`'),
    'c:mem.site': ('with_module', None, 'names an instruction for a tap: the `at` argument of the stores (`idiom::code_at`)'),
    'c:builtin:min': ('python_construct', None, '`Ord::min`'),
    'c:builtin:ord': ('python_construct', None, '`as u32` on a byte'),
    'y:from:other': ('module_plumbing', None, 'a `yield from` of a module-local generator: its own async fn'),
    'c:builtin:divmod': ('in_core', 'floor_mod', '`floor::floor_div` and `floor_mod`'),
    'c:builtin:enumerate': ('python_construct', None, '`Iterator::enumerate`'),
    'c:obj.lin': ('in_core', 'lin', '`mem::lin`'),
    'c:lib:.._display_finals._call': ('with_module', None, 'a call helper local to `_display_finals`'),
    'c:mem.ds_far': ('with_module', None, 'a far pointer read at a DS offset: written with its module'),
    'c:mem.frame': ('with_module', None, 'the frame of the running routine: the executor of the module'),
    'c:obj.inc': ('in_core', 'arith', '`Regs::arith`'),
    'c:obj.pop': ('in_core', 'pop', '`idiom::pop`'),
    'c:obj.push': ('in_core', 'push', '`Regs::push`'),
    'c:obj.sub': ('in_core', 'arith', '`Regs::arith`'),
    'c:unknown:_result_call': ('module_plumbing', None, '`news._result_call`, in the table of helpers above'),
    'c:unknown:sub_flags': ('in_core', 'sub_flags', '`regs::sub_flags`'),
    'y:from:same': ('module_plumbing', None, 'a `yield from` of `positioning.same`'),
    'c:Regs.std': ('in_core', 'std', '`Regs::std`'),
    'c:builtin:len': ('python_construct', None, '`len()`'),
    'c:builtin:str': ('python_construct', None, 'a `String`'),
    'c:builtin:zip': ('python_construct', None, '`Iterator::zip`'),
    'c:mem.keypressed': ('with_module', None, 'a kit service (keyboard): written with the module that reads keys'),
    'c:mem.read_key': ('with_module', None, 'a kit service (keyboard): written with the module that reads keys'),
    'c:obj.add': ('in_core', 'arith', '`Regs::arith`'),
    'c:obj.append': ('python_construct', None, '`Vec::push`'),
    'c:obj.shr': ('python_construct', None, '`>>`'),
    'c:unknown:PortError': ('python_construct', None, 'an error value (`H::Err`) from `port_error`'),
    'c:unknown:member': ('with_module', None, 'a module-local helper: written with its module'),
}


def build():
    survey = json.loads((BASE / 'out/T38/survey-v1.json').read_text())
    helpers = survey['classification']['hand_written_blocking_helpers']['functions']
    names = list(survey['classification']['scenario_B_MP']['outside_token_routines_of_unblocked'])
    assert sorted(helpers) == sorted(HELPERS), sorted(set(helpers) ^ set(HELPERS))
    assert sorted(names) == sorted(NAMES), sorted(set(names) ^ set(NAMES))
    rows = lambda table, order: [dict(name=n, disposition=table[n][0], rust=table[n][1], note=table[n][2]) for n in order]
    tally = {}
    for table in (HELPERS, NAMES):
        for d, _, _ in table.values():
            tally[d] = tally.get(d, 0) + 1
    return dict(
        schema='t40-audit-v1', survey='out/T38/survey-v1.json', oracle=survey['oracle'],
        note='dispositions are judgments, made from the oracle source and the core; the rust item is checked to exist by test_harness.T40Audit',
        helpers=rows(HELPERS, helpers), names=rows(NAMES, names), tally=dict(sorted(tally.items())))


if __name__ == '__main__':
    out = Path(sys.argv[1])
    data = json.dumps(build(), indent=1, sort_keys=True) + '\n'
    with out.open('x') as f:
        f.write(data)
    out.with_name(out.name + '.sha256').write_text(f'{hashlib.sha256(data.encode()).hexdigest()}  {out.name}\n')
    print(out, len(HELPERS), 'helpers', len(NAMES), 'names')
