"""Wire the prepared offside-candidate path only after genuine capture and baseline audit."""
import hashlib
import json
from pathlib import Path
B = Path(__file__).resolve().parents[2]; O = B / 'out/T30'
sha = lambda p: hashlib.sha256(p.read_bytes()).hexdigest()
audit = json.loads((O / 'capture-input-audit-v1.json').read_text()); assert audit['pass_all']
saved = json.loads((B / '.cache/T30-baseline/baseline-snapshot-v1.json').read_text())
for src, dst in saved['source_map'].items(): assert sha(B / src) == sha(B / dst), src
for src, dst in [('prepared_offside_candidate.rs', 'engine/src/offside_candidate.rs'),
                 ('test_offside_candidate.py', 'engine/tests/test_offside_candidate.py')]:
    with (B / dst).open('xb') as f: f.write((O / src).read_bytes())
p = B / 'engine/src/lib.rs'; s = p.read_text(); needle = 'pub mod near_zone;'; assert s.count(needle) == 1
s = s.replace(needle, needle + '\npub mod offside_candidate;'); p.write_text(s)
p = B / 'engine/src/machine.rs'; s = p.read_text()
needle = '    SkillReturn(crate::skill::Saved),\n}'; assert s.count(needle) == 1
s = s.replace(needle, '    SkillReturn(crate::skill::Saved),\n    OffsideCandidate(crate::offside_candidate::Phase,crate::offside_candidate::Saved),\n}')
needle = '"0791:2FB1" => Some(NativeContinuation::NearestBall(crate::ball::Phase::Start)),'; assert s.count(needle) == 1
s = s.replace(needle, needle + '\n                "0791:333F" => Some(NativeContinuation::OffsideCandidate(crate::offside_candidate::Phase::Start,crate::offside_candidate::Saved::new(0))),\n                "0791:30EA" => Some(NativeContinuation::OffsideCandidate(crate::offside_candidate::Phase::Start,crate::offside_candidate::Saved::new(1))),')
needle = '                NativeContinuation::NearZone(saved)=>{'; assert s.count(needle) == 1
block = '''                NativeContinuation::OffsideCandidate(phase,saved)=>{
                    let first=phase==crate::offside_candidate::Phase::Start;
                    let reply=if first{0}else{sent.extract::<u16>()?};
                    let action=crate::offside_candidate::step(&mut h,phase,saved,reply)?;
                    if first{let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;*self.native_calls.borrow_mut().entry(address).or_insert(0)+=1;}
                    match action{
                        crate::offside_candidate::Action::Call(req)=>{let args=PyTuple::new(py,req.args)?;let call=self.call_type.bind(py).call1((req.target,args,req.ret_to,req.far,false))?;f.native=Some(NativeContinuation::OffsideCandidate(req.next,req.saved));Ok(Some(call.unbind()))}
                        crate::offside_candidate::Action::Done(value)=>{
                            let address:String=f.port.entry.bind(py).getattr("address")?.extract()?;
                            if self.mutant==445&&address=="0791:333F"{crate::marking::corrupt(&mut h)?;}
                            if self.mutant==446&&address=="0791:30EA"{crate::marking::corrupt(&mut h)?;}
                            if (447..461).contains(&self.mutant){
                                let reg=[Reg::Ax,Reg::Cx,Reg::Dx,Reg::Si,Reg::Di,Reg::Es,Reg::Eflags][((self.mutant-447) as usize)%7];
                                let old=h.reg(reg)?;h.set_reg(reg,old^if reg==Reg::Eflags{0x400}else{0x8000})?;
                            }
                            if let Some(v)=value{completed_value=v.into_pyobject(py)?.into_any().unbind();}
                            Ok(None)
                        }
                    }
                }
'''
s = s.replace(needle, block + needle)
needle = '            let t29_mutant=self.mutant==444 && ret_to=="0791:4500";'; assert s.count(needle) == 1
s = s.replace(needle, '            let t30_mutant=(461..466).contains(&self.mutant) && crate::offside_candidate::RETURNS[(self.mutant-461) as usize]==ret_to;\n' + needle)
needle = '            let corrupt = t29_mutant || t28_mutant ||'; assert s.count(needle) == 1
s = s.replace(needle, '            let corrupt = t30_mutant || t29_mutant || t28_mutant ||')
p.write_text(s)
print('Offside-candidate continuations/445-446 bodies/447-460 outputs/461-465 returns wired after capture audit')
