"""T76: faults planted in the Rust kit, each to be caught by playing recorded matches and comparing everything it produces.

    python3 kit_mutants.py MATCHES OUT.json [--part I/N] [--t78|--t80|--t81|--t82]   run (that task's list) (in a tree of its own: it edits the sources)
    python3 kit_mutants.py --check RECEIPT...                every planted text still occurs once and every fault was caught

MATCHES is a folder of matches recorded with `match_record.py --kit` (private). A fault is caught when some match's digest, memory,
registers, events, result or `records_after` differ, or the kit fails; the run stops at the first. The T76 matches are tried first."""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HARNESS = Path(__file__).resolve().parent
sys.path.insert(0, str(HARNESS))
import career_record  # noqa: E402
import match_receipt  # noqa: E402

CRATE = HARNESS.parent
ROOT = CRATE.parents[1]

K = 'src/kit/mod.rs'
S = 'src/kit/screens.rs'
I = 'src/kit/image.rs'
MUTANTS = [
    # -- set-up
    (K, 'at, &index.to_le_bytes())?;\n        self.fixture_ptr', 'at, &(index + 1).to_le_bytes())?;\n        self.fixture_ptr', 'set-up: the next fixture index'),
    (K, 'let mut rec = vec![0xFE, 0, kind, 0];', 'let mut rec = vec![0xFD, 0, kind, 0];', 'set-up: the watch mark'),
    (K, 'self.declare(&format!("manager 1\'s country := {managed}"), mgr, &[managed as u8])?;', '', 'set-up: manager 1 not moved'),
    (K, '&[0x81])?;\n        let _ = other;', '&[0x82])?;\n        let _ = other;', 'set-up: another manager byte'),
    (K, 'kit.declare("delay calibration dword DS:A9FF", at, &20u32.to_le_bytes())?;', 'kit.declare("delay calibration dword DS:A9FF", at, &21u32.to_le_bytes())?;', 'set-up: the delay calibration'),
    (K, 'self.set16(EBP, ENTRY_BP);', 'self.set16(EBP, ENTRY_BP + 2);', 'set-up: BP at the call'),
    (K, 'off as u16, seg]; // reversed(args)', 'seg, off as u16]; // reversed(args)', 'set-up: the arguments the other way'),
    (K, 'self.st.players_before = self.players_now()?;', 'self.st.players_before = vec![];', 'set-up: no players before'),
    (K, 'if let Some(countries) = o.countries.clone() {', 'if let Some(countries) = o.countries.clone().filter(|_| false) {', 'set-up: country records not written'),
    (K, 'kit.declare("goal2\'s player records [DS:A91B]", at, &players)?;', 'let _ = (at, players);', 'set-up: player records not written'),
    # -- hooks
    (K, 'self.st.ticks += 1;', 'self.st.ticks += 2;', 'tick: counted twice'),
    (K, 'self.st.notice = None; // a notice', 'let _ = 0; // a notice', 'tick: a notice kept'),
    (K, '            self.emit("tick", json!({"subtick": subtick}))?;', '            self.emit("tick", json!({"subtick": subtick + 1}))?;', 'tick event: the subtick'),
    (K, 'self.st.recording = false;\n            self.emit("full_time", board)?;', 'self.emit("full_time", board)?;', 'board: the draws recorded on'),
    (K, 'self.st.half_time_score = Some(self.st.score);', 'self.st.half_time_score = Some([self.st.score[1], self.st.score[0]]);', 'board: half-time score swapped'),
    (K, 'self.st.live = false;', 'let _ = 0;', 'full time: still live'),
    (K, 'plan.last_message = Some(text.clone());', 'let _ = plan;', 'message: not told to the plan'),
    (K, 'self.st.message = Some(text);', 'let _ = text;', 'message: not kept'),
    (K, 'self.st.shootout = true;\n        self.st.score_120 = Some(score);', 'self.st.shootout = true;\n        self.st.score_120 = Some([score[0], 0]);', 'shoot-out: its starting score'),
    (K, '.count() + 1;', '.count();', 'kick: the round'),
    (K, 'if !scored {\n            let [minute, a, b] = self.stamp()?;', 'if scored {\n            let [minute, a, b] = self.stamp()?;', 'kick: the misses'),
    (K, 'let who = self.word_at(pitch + 0xD)?;', 'let who = self.word_at(pitch + 0xE)?;', 'cards: the player'),
    (K, 'if self.st.prompt.is_some_and', 'if self.st.prompt.is_none_or', 'unused'),
    (K, '} else if self.opts.set_piece && Some(side) == self.side && (2..=5).contains(&role) {', '} else if self.opts.set_piece && Some(side) == self.side && (3..=5).contains(&role) {', 'prompt: one taker role missed'),
    (K, 'if taker && self.stack_word(0)? == 0xCED9 {', 'if taker && self.stack_word(0)? == 0xCED8 {', 'wait: the taker prompt'),
    (K, 'self.declare("main seed DS:7B62 at the captain prompt", at, &seed.to_le_bytes())?;', 'let _ = (at, seed);', 'wait: the seed not written'),
    (K, 'let at = self.far(GAME_PTR)? + 0x3F;\n            self.declare("delay byte [A923]+0x3F at the captain prompt"', 'let at = self.far(GAME_PTR)? + 0x3E;\n            self.declare("delay byte [A923]+0x3F at the captain prompt"', 'wait: the speed byte'),
    (K, 'let want = if p.role == 1 { if p.initial { initial } else { None } } else { p.target };', 'let want = if p.role == 1 { None } else { p.target };', 'captain: the chosen one ignored'),
    (K, 'self.emit("set_piece", json!({"role": role, "player": player, "team": self.side}))?;', 'self.emit("set_piece", json!({"role": role, "player": player + 1, "team": self.side}))?;', 'taker event: the player'),
    (K, 'self.declare("substitution budget DS:9B3A (team 0, team 1) after the set-up\'s (A605)", ds + u32::from(screens::SUBS_LEFT), &budget)?;', 'let _ = budget;', 'play: the budget not written'),
    (K, 'self.st.budget = Some([b[0], b[1]]);', 'self.st.budget = Some([b[0], b[0]]);', 'play: the budget reported'),
    # -- watched writes
    (K, 'if n != 0 && n != u16::from_le_bytes([old[0], old[1]]) {', 'if n > 1 && n != u16::from_le_bytes([old[0], old[1]]) {', 'commentary: the first line missed'),
    (K, 'for _ in 0..new[k].saturating_sub(old[k]) {', 'for _ in 0..new[k].saturating_sub(old[k]).min(u8::from(k != 0)) {', 'cards: bookings missed'),
    (K, 'if self.pc() == self.lin(EXTRA_TIME_CLOCK) {', 'if self.pc() == self.lin(EXTRA_TIME_CLOCK) + 1 {', 'minute: extra time not seen'),
    (K, 'if new[t] < old[t] {', 'if new[t] < old[t] && t == 0 {', 'substitutions: one team missed'),
    (K, 'self.st.quick = Some([u16::from(old[0]), u16::from(old[1])]);', 'self.st.quick = Some([u16::from(new[0]), u16::from(new[1])]);', 'quick engine: the committed score'),
    (K, 'for _ in 0..u16::from(new[t]) - saved[t] {', 'for _ in 0..(u16::from(new[t]) - saved[t]).min(1) {', 'quick engine: one goal a commit'),
    (K, 'if result.is_ok() && draw {', 'if result.is_ok() && draw && data.len() > 2 {', 'draws: not recorded'),
    # -- events
    (K, 'join_words(&t.replace(\'\\x01\'', 'join_words(&t.replace(\'\\x03\'', 'flush: a name not put in the text'),
    (K, 'swaps[team] = off.zip(on).map(|(&a, &b)| (a, b)).collect();', 'swaps[team] = off.zip(on).map(|(&a, &b)| (b, a)).collect();', 'flush: a substitution the other way'),
    (K, 'let row = if !taken_back { rows[team].pop_front() } else { None };', 'let row = if !taken_back { rows[team].pop_back() } else { None };', 'flush: two goals at once, scorers crossed'),
    (K, 'if self.st.extra_time && !self.st.shootout {', 'if self.st.extra_time {', 'flush: a shoot-out entry marked extra time'),
    (K, 'Card::Injury => self.st.injuries.push((team, w, entry)),', 'Card::Injury => self.st.injuries.push((1 - team, w, entry)),', 'flush: an injury to the other side'),
    # -- decisions
    (K, '.filter(|(team, p, _)| *team == usize::from(side) && squad[..11].contains(p))', '.filter(|(team, p, _)| *team == usize::from(side) && squad.contains(p))', 'decision: injured off the pitch listed'),
    (K, 'data.insert("substitutions_left".into(), json!(self.rd(screens::SUBS_LEFT + u16::from(side), 1)?));', 'data.insert("substitutions_left".into(), json!(self.rd(screens::SUBS_LEFT + u16::from(1 - side), 1)?));', 'decision: the other side\'s substitutions'),
    (K, 'data.insert("half".into(), json!(self.st.menu_half.max(1)));', 'data.insert("half".into(), json!(1));', 'decision: always the first half of extra time'),
    (K, 'data.insert("substitutions_now".into(), json!(allowed));', 'data.insert("substitutions_now".into(), json!(true));', 'decision: substitutions always now'),
    (K, 'let keeper = self.stack_word(2)? & 0xFF != 0;', 'let keeper = self.stack_word(2)? & 0xFF == 0;', 'notice: the keeper flag'),
    (K, 'self.st.decisions.push(json!({"context": "shootout_order",', 'self.st.decisions.push(json!({"context": "shoot-out",', 'result decisions: the order\'s context'),
    # -- menus and keys
    (K, 'let item = self.frame_word(u32::from(self.frame_word(bp, 0)?), screens::MENU_ITEM_BP)?;', 'let item = self.frame_word(u32::from(self.frame_word(bp, 0)?), screens::MENU_ITEM_BP + 1)?;', 'menu: the highlighted item misread'),
    (K, 'let decided = matches!(context.as_str(), "half_time" | "pause" | "extra_time") ||', 'let decided = matches!(context.as_str(), "half_time" | "extra_time") ||', 'menu: a pause not decided'),
    (K, 'if self.rd(screens::SUBS_ALLOWED, 1)? == 0 && !answer.substitutions.is_empty() {', 'if false && !answer.substitutions.is_empty() {', 'pause: the request not remembered'),
    (K, 'let key = if speed < now { screens::RIGHT } else { screens::LEFT };', 'let key = if speed > now { screens::RIGHT } else { screens::LEFT };', 'speed: the other arrow'),
    (K, 'if a.quick {\n            self.st.poll_keys.push(screens::KEY_R);', 'if a.quick {\n            self.st.poll_keys.push(screens::KEY_T);', 'quick: another key'),
    (K, 'self.st.pending_subs.retain(|&(a, b)| !done.contains(&screens::Job::Sub(a, b)));', 'self.st.pending_subs.retain(|_| true);', 'close: made substitutions still pending'),
    (K, 'data.insert("byte".into(), json!(byte));', 'data.insert("byte".into(), json!(byte ^ 1));', 'tactics event: the byte'),
    (K, 'self.emit("refused", json!({"job": job.kind(), "player": job.player(), "target": target, "reason": why}))?;', 'let _ = (target, why);', 'refused event: not emitted'),
    (K, 'answer.substitutions = self.st.pending_subs.clone(); // default: what was asked for', 'let _ = 0; // default: what was asked for', 'notice: the requested substitution not offered'),
    (K, 'KP_WAIT => {\n                // inside 0791:CC2E', 'KP_POLL => {\n                // inside 0791:CC2E', 'key poll: the prompt\'s wait'),
    (K, 'return Ok(Some(self.st.poll_keys.remove(0)));', 'return Ok(self.st.poll_keys.pop());', 'keys: the queue read from its end'),
    (S, 'let base: u16 = if self.side == 0 { 6 } else { 1 };', 'let base: u16 = if self.side == 0 { 1 } else { 6 };', 'plan: the other team\'s menu'),
    (S, 'let target = (1..9).find(|&r| element_of_row[r] == element)', 'let target = (1..9).find(|&r| element_of_row[r] == element % 8 + 1)', 'plan: another tactics row'),
    (S, 'if s.request == 0 && s.subs_left != 0 && !self.requested {', 'if s.request != 0 && s.subs_left != 0 && !self.requested {', 'plan: the request latch'),
    (S, 'return Ok(self.act(KEY_R));', 'return Ok(self.act(ENTER));', 'plan: the position key'),
    (S, 'let has = own_set >> (e + 3) & 1 != 0;', 'let has = own_set >> (e + 2) & 1 != 0;', 'plan: whether he has a setting'),
    (S, 'return self.moved(row, 5);\n                }\n                self.presses', 'return self.moved(row, 4);\n                }\n                self.presses', 'plan: the marking row'),
    (S, 'self.refused.push((job, why));\n                self.own_failed = true;', 'self.own_failed = true;', 'unused'),
    (K, 'want.pop_front();', 'want.pop_back();', 'shoot-out order: the takers crossed'),
    # -- result and records_after
    (K, '"winner": fx[3],', '"winner": fx[1],', 'result: the winner'),
    (K, '"suspended": a.is_some_and(|a| a[3] & u16::from(SUSPENDED) != 0),', '"suspended": a.is_some_and(|a| a[3] & u16::from(SENT_OFF) != 0),', 'result: suspended'),
    (K, 'json!([stats[k], stats[10 + k]])', 'json!([stats[k], stats[9 + k]])', 'board: the statistics'),
    (K, 'bars.push(json!([self.rd(b, 2)?, self.rd(b + 2, 2)?]));', 'bars.push(json!([self.rd(b, 2)?, self.rd(b, 2)?]));', 'board: the bars'),
    (K, 'final_score[t].as_i64().unwrap_or(0) - i64::from(score_120[t])', 'final_score[t].as_i64().unwrap_or(0)', 'result: the shoot-out score'),
    (I, 'memory[module..module + MODULE_SIZE].fill(0);', 'memory[module..module + MODULE_SIZE - 16].fill(0);', 'state out: the module not all left out'),
    (I, 'code.push(json!([off + i, memory[module + off + i]]));', 'code.push(json!([off + i, b]));', 'state out: the changed code bytes'),
    (I, 'memory[ds + off] = value;', 'let _ = (off, value);', 'state in: the changed initialised bytes'),
]
MUTANTS = [m for m in MUTANTS if m[3] != 'unused']

# Planted changes that change nothing the kit produces, each with the reason. One of these caught would show its reason wrong.
EQUIVALENT = {
    'quick engine: one goal a commit': 'one call of the quick engine commits at most one goal (record_goal 6443 adds 1 to the saved word; match.py '
        'QUICK_COMMIT), so the loop over the difference never runs twice',
    'flush: two goals at once, scorers crossed': 'the match loop (0791:976E on) calls the quick engine once and the clock 970C once a pass, the '
        'quick engine commits at most one goal a call and a watched goal stops play, so the flush at each tick never holds two goals of one team',
    'full time: still live': 'after 0791:F2E3 no watched byte changes in any recorded match (the rest of run_match and the post-match update write '
        'records, not the match\'s counters); not shown for matches that were not recorded',
    'refusal: names alone at a closed bench': 'the original\'s bench is open at every half time and substitution stoppage of the recorded '
        'matches (268 decisions), so the second arm is never needed; it repeats the Python kit\'s guard; not shown beyond them',
    'refusal: any position code at a pause': 'the general check of positions below refuses the same values (a code past 13, a player outside '
        'the squad), so the earlier check changes no outcome; it repeats the Python kit\'s order of checks',
    'extras: a selected extra also a pool player': 'an answer looks for an incoming player in the squad before the pool, and everything else asks '
        'whether he is in either, so leaving a selected extra in the pool list as well changes no outcome; it repeats the Python kit\'s filter',
    'flush: a shoot-out entry marked extra time': 'the mark is put on goals, cards and substitutions, and a shoot-out makes none of them: its kicks '
        'are events of their own, and the flush at its start runs before the shoot-out is noted',
}


# T78: faults in the stopped-menu edits, the rename and quick(). A list of their own: T76's receipt stays that of its own list.
T78_MUTANTS = [
    (K, 'self.st.editing_menu = true;\n                let requested', 'let requested', 'edit: the menu not kept open'),
    (K, 'self.st.editing_menu = true;\n                return Ok(Some(screens::ESC));', 'return Ok(Some(screens::ESC));', 'edit in the squad: tactics lose the parent menu'),
    (K, 'if !answer.tactics.is_empty() {\n                // team tactics', 'if false {\n                // team tactics', 'edit in the squad: tactics stay in the squad screen'),
    (K, 'let edit_done = plan.edit_only && key == Ok(screens::ESC);', 'let edit_done = false;', 'edit in the squad: the screen is left'),
    (K, 'data.insert("edited".into(), json!(true));\n        self.decide(&context, data)\n', 'self.decide(&context, data)\n', 'edit in the squad: the decision not marked edited'),
    (K, 'data.insert("requested".into(), json!(requested));\n                data.insert("edited"', 'data.insert("edited"', 'edit at the menu: no requests listed'),
    (K, '|| self.st.editing_menu\n', '\n', 'edit: the next visit does not ask again'),
    (K, 'plan.edit_only = a.edit_only;', 'plan.edit_only = false;', 'edit: plays on'),
    (K, 'plan.require_protected_mark = a.edit_only && self.st.menu_context.as_deref() == Some("pause");', 'plan.require_protected_mark = false;', 'pause: protected zone left automatic'),
    (K, 'self.menu.as_mut().expect("checked").mark_status = status;', 'self.menu.as_mut().expect("checked").mark_status = status | 0x40;', 'pause: every mark read as explicit'),
    (S, 'pub const KEY_F2: u8 = 0xA0;', 'pub const KEY_F2: u8 = 0xA1;', 'rename: another key'),
    (S, 'self.name_keys = text.bytes().chain([ENTER]).collect();\n                    return', 'self.name_keys = text.bytes().chain([ESC]).collect();\n                    return', 'rename: the editor ended by Esc'),
    (S, 'self.name_keys = text.bytes().chain([ENTER]).collect();\n                    return', 'self.name_keys = text.bytes().skip(1).chain([ENTER]).collect();\n                    return', 'rename: a character lost'),
    (K, 'let initial = char::from(self.byte(self.far(INITIALS_PTR)? + u32::from(p))?);', "let initial = char::from(self.byte(self.far(INITIALS_PTR)? + u32::from(p) + 1)?);", 'rename: the next initial'),
    (K, 'self.emit("player_name", json!({"player": p, "initial": initial.to_string(), "name": name}))?;', 'let _ = (initial, name);', 'rename: no event'),
    (K, 'recorded["edit_only"] = json!(true);', '', 'result: an edit not recorded as one'),
    (K, 'recorded["names"] = Value::Array(renamed.iter().map(|(p, t)| json!([p, t])).collect());', '', 'result: the names not recorded'),
    (K, '&& (allowed || (given("names") && !any(', '&& (allowed || (false && !any(', 'refusal: names alone at a closed bench'),
    (K, 'let paused_tactics = (pause || context == "extra_time") && (tactics_given || given("names"))', 'let paused_tactics = (pause || context == "extra_time") && (tactics_given)', 'refusal: names not an edit at a pause'),
    (K, 'if !(legal_bench || paused_tactics || paused_personal || paused_positions || pre_match || request.is_some()) || play_on {', 'if !(legal_bench || paused_tactics || paused_personal || paused_positions || pre_match || request.is_some() || pause) || play_on {', 'refusal: any edit at a pause'),
    (K, 'if !(legal_bench || paused_tactics || paused_personal || paused_positions || pre_match || request.is_some()) || play_on {', 'if !(legal_bench || paused_tactics || paused_personal || paused_positions || pre_match || request.is_some()) {', 'refusal: an edit with a quick result'),
    (K, 'if p == 0 || !managed.contains(&p) || !v.as_u64().is_some_and(|c| c <= 13) {', 'if p == 0 || !managed.contains(&p) {', 'refusal: any position code at a pause'),
    (K, 'if p == 0 || !personal_squad.contains(&p) || position < 2 ||', 'if p == 0 || !personal_squad.contains(&p) ||', 'refusal: the keeper marks'),
    (K, 'if p == 0 || names.iter().any(|(q, _)| *q == p) || !(squad.contains(&p) || (before_kick_off && pool.contains(&p))) {', 'if p == 0 {', 'refusal: any player renamed'),
    (K, '!(1..=screens::NAME_MAX).contains(&text.len())', '!(0..=screens::NAME_MAX + 1).contains(&text.len())', 'refusal: the name length'),
    (K, "|| text.starts_with(' ') {", "{", 'refusal: a leading space'),
    (K, '!(0x20..=0x7E).contains(&c)', '!(0x20..=0xFF).contains(&c)', 'refusal: a name past ASCII'),
    (K, 'if !empty("names") && (!edit_only ||', 'if !empty("names") && (false ||', 'refusal: names without an edit'),
    (K, 'if personal && !v.as_object()', 'if false && !v.as_object()', 'refusal: own tactics that change nothing'),
    (K, 'if !self.st.poll_keys.contains(&screens::KEY_R) {\n            self.st.poll_keys.push(screens::KEY_R);', 'if !self.st.poll_keys.contains(&screens::KEY_R) {\n            self.st.poll_keys.push(screens::KEY_T);', 'quick(): another key'),
    (K, 'return Err("a decision is waiting: answer it (with quick for the quick result)".to_string());', '', 'quick(): taken while a decision waits'),
    (K, 'Hook::NameReturn => self.on_name_return(replay),', 'Hook::NameReturn => Ok(()),', 'rename: the return not witnessed'),
]

# T80: faults in the route entry, the season's decisions and the substitution offer, shown by T79's career records and T80's matches.
T80_MUTANTS = [
    (K, 'let at = kit.far(MANAGERS_PTR)? + 3 * (128 + u32::from(kit.byte(game + 1)?));', 'let at = kit.far(MANAGERS_PTR)? + 3 * (127 + u32::from(kit.byte(game + 1)?));', "entry: another manager's country in a computer match"),
    (K, '(o.first, o.second, o.index, o.kind, o.tail) = (entry.first, entry.second, Some(index), entry.kind, false);', '(o.first, o.second, o.index, o.kind, o.tail) = (entry.first, entry.second, Some(index), entry.kind, true);', 'entry: the player update run here'),
    (K, 'kit.fixture_ptr = (segment, u32::from(offset));', 'kit.fixture_ptr = (segment, u32::from(offset) + 1);', 'entry: the fixture record a byte on'),
    (K, 'data.insert("pre_match".into(), json!(true));', 'data.insert("pre_match".into(), json!(false));', 'pre-match: not said to be'),
    (K, 'data.insert("pool".into(), json!(self.pool()?));', '', 'pre-match: no pool'),
    (K, '(0..80).map(|i| self.word_at(words + 2 * (base + i))).collect()', '(0..80).map(|i| self.word_at(words + 2 * (base + i + 1))).collect()', "pre-match: the pool a word on"),
    (K, 'data.insert("request_substitution".into(), json!(self.rd(screens::SUBS_REQUEST, 1)? != 0));', 'data.insert("request_substitution".into(), json!(self.rd(screens::SUBS_REQUEST, 1)? == 0));', 'decision: the request inverted'),
    (K, 'records.push(json!([w, raw.iter().map(|b| format!("{b:02x}")).collect::<String>()]));', 'records.push(json!([w, raw.iter().skip(1).map(|b| format!("{b:02x}")).collect::<String>()]));', 'records: a byte lost'),
    (K, '"sides": [self.rd(0x9B34, 2)?, self.rd(0x9B36, 2)?]}));', '"sides": [self.rd(0x9B36, 2)?, self.rd(0x9B34, 2)?]}));', 'records: the sides swapped'),
    (K, 'data.insert("board".into(), self.st.board.clone().unwrap_or(Value::Null));', 'data.insert("board".into(), Value::Null);', 'review: no board'),
    (K, '} else if context == "post_match" && self.opts.post_match_review {', '} else if context == "post_match" && !self.opts.post_match_review {', 'review: not asked'),
    (K, 'if context == "pre_match" && self.opts.pre_match_edits {\n                        // the menu', 'if context == "pre_match" && !self.opts.pre_match_edits {\n                        // the menu', 'pre-match: not asked'),
    (K, 'let keeper = self.stack_word(4)? & 0xFF != 0;', 'let keeper = self.stack_word(2)? & 0xFF != 0;', 'offer: the wrong word for the keeper'),
    (K, 'data.insert("timeout_polls".into(), json!(self.rd(0x087C + 2 * u16::from(keeper), 2)?));', 'data.insert("timeout_polls".into(), json!(self.rd(0x087C + 2 * u16::from(!keeper), 2)?));', "offer: the other wait's length"),
    (K, '"accept" => Some(screens::ENTER),\n                "dismiss" => Some(screens::ESC),', '"accept" => Some(screens::ESC),\n                "dismiss" => Some(screens::ESC),', 'offer: accept presses Esc'),
    (K, '"accept" => Some(screens::ENTER),\n                "dismiss" => Some(screens::ESC),', '"accept" => Some(screens::ENTER),\n                "dismiss" => Some(screens::ENTER),', 'offer: dismiss presses Enter'),
    (K, '"dismiss" => Some(screens::ESC),\n                _ => None,', '"dismiss" => Some(screens::ESC),\n                _ => Some(screens::ENTER),', 'offer: a timeout presses Enter'),
    (K, 'let key = if self.opts.substitution_control { self.st.prompt.as_ref().and_then(|p| p.key) } else { Some(screens::ENTER) };', 'let key = Some(screens::ENTER);', 'offer: the answered key not used'),
    (K, 'self.st.decisions.push(json!({"context": context, "minute": self.st.minute, "answer": {"opportunity": response}}));', '', 'offer: not recorded in the result'),
    (K, '|| (context == "substitution" && (self.st.refused.is_some() || self.opts.substitution_control));', '|| (context == "substitution" && self.st.refused.is_some());', 'offer: the menu after it not asked'),
    (K, 'if !self.opts.substitution_control || context != "substitution_opportunity" || !["accept", "dismiss", "timeout"].contains(&response)', 'if !self.opts.substitution_control || context != "substitution_opportunity"', 'refusal: any answer to an offer'),
    (K, '|| besides("opportunity") {', '{', 'refusal: an offer answered with more'),
    (K, 'if context != "post_match" || map.get("post_match_exit") != Some(&Value::Bool(true)) || besides("post_match_exit") {', 'if map.get("post_match_exit") != Some(&Value::Bool(true)) || besides("post_match_exit") {', 'refusal: an exit anywhere'),
]

T81_MUTANTS = [
    # -- the plan before kick-off (screens.rs)
    (S, 'let at = plan.jobs.iter().position(|j| matches!(j, Job::Own(..) | Job::Name(..))).unwrap_or(plan.jobs.len());',
     'let at = plan.jobs.len();', 'before kick-off: positions after the own tactics'),
    (S, 'if self.pre().pool_pane {\n                self.pre().pool_pane = false;', 'if false {\n                self.pre().pool_pane = false;',
     'before kick-off: the pool pane left open'),
    (S, ".expect(\"checked\") as u16 + 2;\n            if here != target {", ".expect(\"checked\") as u16 + 3;\n            if here != target {",
     'before kick-off: the pool row one down'),
    (S, 'return Ok(self.act(KEY_C));', 'return Ok(self.act(KEY_R));', "before kick-off: the club's position key"),
    (S, 'let want = if self.sub_marked { off } else { on };', 'let want = if self.sub_marked { on } else { off };',
     'before kick-off: the outgoing player marked first'),
    (S, 'if self.pre().pool_pane == marked {', 'if self.pre().pool_pane != marked {', 'before kick-off: the pool pane for the wrong half of a pool swap'),
    (S, 'squad.swap(i, j);', '', 'before kick-off: a swap inside the twenty not expected'),
    (S, 'v.map_or(!has, |v| has && value == v)', 'v.map_or(true, |v| has && value == v)', "before kick-off: the team's setting not put back"),
    (S, 'if row != 5 {\n                        return self.moved(row, 5);', 'if row != 4 {\n                        return self.moved(row, 4);',
     'before kick-off: the marking row'),
    (S, 'None => status & 64 == 0,', 'None => true,', 'before kick-off: the default mark not put back'),
    (S, 'self.name_keys = text.bytes().chain([ENTER]).collect();\n                Ok(', 'self.name_keys = text.bytes().skip(1).chain([ENTER]).collect();\n                Ok(',
     "before kick-off: a name's first character not typed"),
    # -- the kit (mod.rs)
    (K, 'if self.st.menu_context.as_deref() == Some("pre_match") && self.opts.pre_match_edits {\n            MenuPlan::before_kick_off',
     'if self.st.menu_context.as_deref() == Some("pre-match") && self.opts.pre_match_edits {\n            MenuPlan::before_kick_off',
     "before kick-off: a stopped menu's plan"),
    (K, 'PLAYER_SIZE * usize::from(p) + 7).copied()', 'PLAYER_SIZE * usize::from(p) + 6).copied()', "before kick-off: the club position's byte"),
    (K, 'self.word_at(at + 0x52)?', 'self.word_at(at + 0x54)?', "before kick-off: the pool's scroll word"),
    (K, 'let code = if code == screens::CLUB { u16::from(self.player(p, PLAYER_POSITION)?) } else { code };', '',
     "before kick-off: the club position's event"),
    (K, 'let initial = self.st.kickoff_captain.unwrap_or(self.opts.captain);', 'let initial = self.opts.captain;', 'captain: the choice ignored'),
    (K, 'let initial = self.st.kickoff_captain.unwrap_or(self.opts.captain);', 'let initial = self.st.kickoff_captain.unwrap_or(None);',
     'captain: the configured one ignored'),
    (K, 'if !self.squad(self.managed)?[..11].contains(&w) || !self.available(w)? {', 'if !self.squad(self.managed)?.contains(&w) || !self.available(w)? {',
     'captain: a bench player taken'),
    (K, '(o.managed, o.seed, o.delay_byte', 'o.captain = None;\n        (o.managed, o.seed, o.delay_byte', "captain: the route entry's dropped"),
    (K, '(Some(i), Some(j), _) if on != 0 && off != on => live_squad.swap(i, j),', '(Some(i), Some(j), _) if on != 0 => live_squad.swap(i, j),',
     'answer: a player swapped with himself'),
    (K, '&& (tactics_given || any(&["substitutions", "positions", "own_tactics", "marking", "names"]));',
     '&& (tactics_given || any(&["substitutions", "positions", "own_tactics", "marking"]));', 'answer: a rename alone before kick-off'),
    (K, 'let code = match v.as_u64().filter(|&c| c <= 13) {', 'let code = match v.as_u64().filter(|&c| c <= 14) {', 'answer: position 14'),
    (K, '&& !before_kick_off {\n            return Err("pre-match personal inputs', '&& false {\n            return Err("pre-match personal inputs',
     'answer: personal edits without edit_only'),
    (K, '|| position < 2 || !self.available(p)?', '|| position < 1 && p == 0 || !self.available(p)?', 'answer: a keeper given a mark'),
    (K, 'if !other[1..11].contains(&o) || !self.available(o)? {', 'if !other[..11].contains(&o) || !self.available(o)? {',
     "answer: the other keeper marked"),
    (K, 'if c == screens::CLUB { json!([p, "club"]) } else { json!([p, c]) }', 'json!([p, c])', "answer: the club position as recorded"),
    (K, 'const NAME_CONTEXTS: [&str; 5] = ["pre_match", ', 'const NAME_CONTEXTS: [&str; 4] = [', 'answer: no rename before kick-off'),
]


T82_MUTANTS = [
    # -- the request
    (S, 'if !self.request_attempted && (s.request != 0) != goal {', 'if !self.request_attempted {', 'request: Enter pressed when it already stands'),
    (S, 'self.request_attempted = true;\n                return Ok(self.act(ENTER));', 'self.request_attempted = true;\n                return Ok(self.act(ESC));',
     'request: the wrong key'),
    (K, 'plan.request(goal);', 'let _ = goal;', 'request: not made'),
    (K, 'let ordinary = self.opts.substitution_control && context == "pause"', 'let ordinary = context == "pause"', 'request: taken without the offers'),
    (K, '&& !["substitutions", "positions", "marking", "own_tactics", "names"].iter().any(|k| !empty(k))\n                    && !map.get("quick")',
     '&& !map.get("quick")', 'request: taken with a player edit'),
    (K, 'recorded["request_substitution"] = json!(goal);', '', 'request: not recorded'),
    # -- the 22-player squad
    (K, 'Ok(Some(core.iter().chain(extras).copied().collect()))', 'Ok(Some(core.iter().copied().collect()))', 'extras: the roster without them'),
    (K, 'if self.st.national_roster.is_some() {\n            data.insert("national_squad"', 'if false {\n            data.insert("national_squad"',
     "extras: the decision's squad not shown"),
    (K, 'let squad = self.selected_squad()?;\n        if self.st.national_roster', 'let squad = self.squad(self.managed)?;\n        if self.st.national_roster',
     'extras: a decision without them'),
    (K, 'let squad = self.selected_squad()?;\n        // at a configured edit', 'let squad = self.squad(self.managed)?;\n        // at a configured edit',
     'extras: an answer may not name them'),
    (K, 'let choices: Vec<usize> = (11..20).rev()', 'let choices: Vec<usize> = (11..20)', 'extras: the first bench place, not the last'),
    (K, 'if !self.available(core[i])? {\n                    slot', 'if false {\n                    slot', 'extras: the unavailable not replaced first'),
    (K, '.filter(|&i| !protected.contains(&core[i])).collect();', '.collect();', 'extras: the player wanted with him displaced'),
    (K, 'self.declare("extended selected bench input: displaced word", pool_at, &old.to_le_bytes())?;', '', "extras: the displaced not put in the pool"),
    (K, 'if self.st.national_roster.is_some() {\n            pool.retain', 'if false {\n            pool.retain', 'extras: a selected extra also a pool player'),
    (K, 'Some(i) => self.st.national_roster.as_mut().expect("checked")[i] = on,', 'Some(_) => {}', 'extras: a player taken in not selected'),
    (K, 'result["national_squad_after"] = json!(self.selected_squad()?);', '', "extras: the result's squad"),
    (S, 's.select(word, &protected)?;', '', 'extras: none brought to the bench before kick-off'),
    (S, 's.select(want, &protected)?;', '', 'extras: none brought to the bench at a stopped menu'),
]


LISTS = (MUTANTS, T78_MUTANTS, T80_MUTANTS, T81_MUTANTS, T82_MUTANTS)


def list_of(rows):
    """The fault list a receipt is of."""
    return next((faults for faults in LISTS if [r['what'] for r in rows] == [m[3] for m in faults]), None)


def check(paths):
    problems = []
    for file, old, new, what in MUTANTS + T78_MUTANTS + T80_MUTANTS + T81_MUTANTS + T82_MUTANTS:
        if (CRATE / file).read_text().count(old) != 1:
            problems.append(f'{what}: its text does not occur once')
    for path in paths:
        rows = json.loads(Path(path).read_text())
        if list_of(rows) is None:
            problems.append(f'{path}: not the faults of this file')
        problems += [f"{path}: caught by no match: {r['what']}" for r in rows if not r['caught'] and r['what'] not in EQUIVALENT]
        problems += [f"{path}: classified equivalent but caught: {r['what']}" for r in rows if r['caught'] and r['what'] in EQUIVALENT]
        print(f'{path}: {len(rows)} faults, {sum(bool(r["caught"]) for r in rows)} caught, {sum(r["what"] in EQUIVALENT for r in rows)} equivalent')
    for p in problems:
        print(p)
    return 1 if problems else 0


def build():
    env = dict(os.environ, CARGO_PROFILE_RELEASE_LTO='off', CARGO_PROFILE_RELEASE_CODEGEN_UNITS='64', CARGO_PROFILE_RELEASE_INCREMENTAL='true',
               CARGO_PROFILE_RELEASE_OPT_LEVEL='1')
    return subprocess.run(['cargo', 'build', '-q', '--release', '--locked', '-p', 'goal2-core', '--bin', 'case'], cwd=ROOT, env=env,
                          capture_output=True, text=True).returncode == 0


def order(folder):
    """The matches tried first: T76's own, then the knockout and the set-piece taker, then quick ones, then the rest."""
    name = folder.name
    if name.startswith('kit-') or name in ('edit-each', 'extra-each'):          # the widest scripts of T81 and T82
        return 0, name
    for k, start in enumerate(('knockout', 'S_set-piece', 'R_quick', 'S_', 'O8', 'F40'), 1):
        if name.startswith(start):
            return k, name
    return 9, name


def shows(binary, match, work):
    if (match / 'handoff.json').exists():                       # a career record (T79): the season's handoff, not a kit match
        career_record.CASE = binary
        try:
            log = career_record.play_rust(match, work)
        except subprocess.TimeoutExpired:                       # a fault that loops is caught
            return True
        return bool(career_record.rust_differences(match, work, log))
    try:
        log = match_receipt.play_kit(binary, match, work)
    except subprocess.TimeoutExpired:
        return True
    return bool(match_receipt.differences(match, work, log))


def run(matches, out, part, faults=MUTANTS):
    index, parts = (int(x) for x in part.split('/'))
    folders = sorted((p.parent for p in Path(matches).glob('*/after.bin')), key=order)
    binary = ROOT / 'target' / 'release' / 'case'
    rows = json.loads(Path(out).read_text()) if Path(out).exists() else []
    done = {r['what'] for r in rows}
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        assert build(), 'the tree does not build'
        assert not shows(binary, folders[0], work), 'the tree without a fault differs'
        for file, old, new, what in faults[index::parts]:
            if what in done:
                continue
            path = CRATE / file
            text = path.read_text()
            assert text.count(old) == 1, what
            path.write_text(text.replace(old, new))
            try:
                if not build():
                    raise AssertionError(f'does not build: {what}')
                caught = next((m.name for m in folders if shows(binary, m, work)), None)
            finally:
                path.write_text(text)
            rows.append({'file': file, 'what': what, 'caught': caught})
            Path(out).write_text(json.dumps(rows, indent=1) + '\n')
            print(f'{what}: {caught or "NOT CAUGHT"}', flush=True)


if __name__ == '__main__':
    if sys.argv[1] == '--check':
        sys.exit(check(sys.argv[2:]))
    args = [a for a in sys.argv[1:] if a not in ('--t78', '--t80', '--t81', '--t82')]
    faults = next((f for flag, f in (('--t78', T78_MUTANTS), ('--t80', T80_MUTANTS), ('--t81', T81_MUTANTS), ('--t82', T82_MUTANTS)) if flag in sys.argv), MUTANTS)
    run(args[0], args[1], args[3] if len(args) > 3 and args[2] == '--part' else '0/1', faults)
