//! T76: the key drivers for the original's screens (`original_match/screens.py`): a manager's decision, pressed as the original's keys.
//! Each is closed-loop: at every key read it looks at the screen's own state and returns the next key.
use std::collections::VecDeque;

pub const ENTER: u8 = 0x0D;
pub const ESC: u8 = 0x1B;
pub const UP: u8 = 0xAC;
pub const DOWN: u8 = 0xB1;
pub const LEFT: u8 = 0xAE;
pub const RIGHT: u8 = 0xAF;
pub const KEY_R: u8 = b'R';
pub const KEY_T: u8 = b'T';
/// F2 on SELECT TEAM: the highlighted player's name editor (1771:4859).
pub const KEY_F2: u8 = 0xA0;
/// The characters 1771:4859 lets its editor take, the initial included.
pub const NAME_MAX: usize = 12;
pub const MENU_ITEM_BP: i32 = -7;
pub const TACTICS_ROW: u16 = 0x0D8E;
pub const TACTICS_ELEMENT_OF_ROW: u16 = 0x6BBF;
pub const SELECT_CURSOR: u16 = 0x0C1B;
pub const SUBS_REQUEST: u16 = 0x9B40;
pub const SUBS_ALLOWED: u16 = 0x9B41;
pub const SUBS_LEFT: u16 = 0x9B3A;
pub const OWN_ROW: u16 = 0x0F38;
pub const MARKING: u16 = 0x9A40;
pub const PROMPT_SLOT_BP: i32 = -5;
pub const N_POSITIONS: u32 = 14;
pub const MAX_MOVES: u32 = 40;

pub fn step_toward(current: u16, target: u16) -> u8 {
    if target > current { DOWN } else { UP }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    Sub(u16, u16),
    Position(u16, u16),
    /// player, {element: Some(on) or None for the team's}, in element order; the marked opponent
    Own(u16, Vec<(u8, Option<bool>)>, Option<u16>),
    /// player, the text typed into F2's editor
    Name(u16, String),
}

impl Job {
    pub fn kind(&self) -> &'static str {
        match self {
            Job::Sub(..) => "sub",
            Job::Position(..) => "position",
            Job::Own(..) => "own",
            Job::Name(..) => "name",
        }
    }
    pub fn player(&self) -> u16 {
        match self {
            Job::Sub(a, _) | Job::Position(a, _) | Job::Own(a, _, _) | Job::Name(a, _) => *a,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Tactics,
    Select,
    Play,
}

/// What SELECT TEAM shows at a key read.
pub struct SelectState<'a> {
    pub cursor: u16,
    pub squad: Vec<u16>,
    pub allowed: u16,
    pub request: u16,
    pub subs_left: u16,
    pub position: &'a dyn Fn(u16) -> u8,
}

/// One visit of the team menu, from a decision: tactics, then SELECT TEAM (substitutions, positions, own tactics and man-marking), then
/// play.
pub struct MenuPlan {
    pub side: u8,
    pub tactics: Vec<(u8, bool)>,
    pub jobs: Vec<Job>,
    pub steps: Vec<Screen>,
    pub in_screen: Option<Screen>,
    pub job: usize,
    sub_marked: bool,
    presses: u32,
    in_own: bool,
    own_failed: bool,
    pub done: Vec<Job>,
    pub refused: Vec<(Job, String)>,
    pub requested: bool,
    pub menu_reads_after_play: u32,
    pending_check: Option<Job>,
    pub last_message: Option<String>,
    moves: u32,
    pub closed: bool,
    /// the visit ends before Play, and the decision is asked again
    pub edit_only: bool,
    /// at an ordinary pause, protected zone must be chosen explicitly (status bit 0x40), not left automatic
    pub require_protected_mark: bool,
    pub mark_status: u8,
    in_name: bool,
    /// the editor's keys still to be read (214B:112B)
    pub name_keys: VecDeque<u8>,
    name_entered: bool,
    name_returned: bool,
}

pub type Own = Vec<(u16, Vec<(u8, Option<bool>)>)>;

impl MenuPlan {
    #[allow(clippy::too_many_arguments)]
    pub fn new(side: u8, tactics: &[(u8, bool)], subs: &[(u16, u16)], positions: &[(u16, u16)], marking: &[(u16, u16)], own: &Own,
               names: &[(u16, String)]) -> MenuPlan {
        let mut jobs: Vec<Job> = subs.iter().map(|&(a, b)| Job::Sub(a, b)).collect();
        jobs.extend(positions.iter().map(|&(p, c)| Job::Position(p, c)));
        let mut players: Vec<u16> = marking.iter().map(|&(p, _)| p).chain(own.iter().map(|(p, _)| *p)).collect();
        players.sort_unstable();
        players.dedup();
        for p in players {
            let settings = own.iter().find(|(q, _)| *q == p).map(|(_, s)| s.clone()).unwrap_or_default();
            jobs.push(Job::Own(p, settings, marking.iter().find(|(q, _)| *q == p).map(|&(_, o)| o)));
        }
        // a rename is the last job of a visit: the editor changes no squad order, position or marking
        jobs.extend(names.iter().map(|(p, t)| Job::Name(*p, t.clone())));
        let mut steps = Vec::new();
        if !tactics.is_empty() {
            steps.push(Screen::Tactics);
        }
        if !jobs.is_empty() {
            steps.push(Screen::Select);
        }
        steps.push(Screen::Play);
        MenuPlan { side, tactics: tactics.to_vec(), jobs, steps, in_screen: None, job: 0, sub_marked: false, presses: 0, in_own: false,
                   own_failed: false, done: vec![], refused: vec![], requested: false, menu_reads_after_play: 0, pending_check: None,
                   last_message: None, moves: 0, closed: false, edit_only: false, require_protected_mark: false, mark_status: 0, in_name: false,
                   name_keys: VecDeque::new(), name_entered: false, name_returned: false }
    }

    fn moved(&mut self, current: u16, target: u16) -> Result<u8, String> {
        self.moves += 1;
        if self.moves > MAX_MOVES {
            return Err(format!("the cursor does not reach {target} (it reads {current})"));
        }
        Ok(step_toward(current, target))
    }

    fn act(&mut self, key: u8) -> u8 {
        self.moves = 0;
        key
    }

    fn item(&self, step: Screen) -> u16 {
        let base: u16 = if self.side == 0 { 6 } else { 1 };
        base + match step {
            Screen::Tactics => 0,
            Screen::Select => 1,
            Screen::Play => 4,
        }
    }

    // -- the team menu -------------------------------------------------------------------------------
    pub fn menu_key(&mut self, item: u16) -> Result<u8, String> {
        if self.in_screen.is_some() {
            self.steps.remove(0);
            self.in_screen = None;
        }
        let step = self.steps[0];
        let target = self.item(step);
        if item != target {
            return self.moved(item, target);
        }
        if step == Screen::Play {
            self.menu_reads_after_play += 1;
        } else {
            self.in_screen = Some(step);
        }
        Ok(self.act(ENTER))
    }

    // -- the tactics screen ----------------------------------------------------------------------------
    pub fn tactics_key(&mut self, row: u16, element_of_row: &[u8], tactics_byte: u8) -> Result<u8, String> {
        for k in 0..self.tactics.len() {
            let (element, want) = self.tactics[k];
            if (tactics_byte >> (element - 1) & 1 != 0) != want {
                let target = (1..9).find(|&r| element_of_row[r] == element)
                    .ok_or_else(|| format!("tactic element {element} has no row on the tactics screen"))? as u16;
                if row != target {
                    return self.moved(row, target);
                }
                self.presses += 1;
                if self.presses > 2 * self.tactics.len() as u32 + 2 {
                    break;
                }
                return Ok(self.act(ENTER));
            }
        }
        Ok(self.act(ESC))
    }

    // -- SELECT TEAM -----------------------------------------------------------------------------------
    fn next_job(&mut self, why: Option<String>) {
        if let Some(why) = why {
            self.refused.push((self.jobs[self.job].clone(), why));
        }
        self.job += 1;
        self.sub_marked = false;
        self.presses = 0;
    }

    pub fn select_key(&mut self, s: &SelectState) -> Result<u8, String> {
        if let Some(job) = self.pending_check.take() {
            let made = match job {
                Job::Sub(off, on) => s.squad[..11].contains(&on) && !s.squad[..11].contains(&off),
                _ => false,
            };
            if made {
                self.done.push(job);
            } else {
                let why = self.last_message.clone().filter(|m| !m.is_empty()).unwrap_or_else(|| "refused by the original".to_string());
                self.refused.push((job, why));
            }
            self.last_message = None;
        }
        while self.job < self.jobs.len() {
            let job = self.jobs[self.job].clone();
            let is_sub = matches!(job, Job::Sub(..));
            if is_sub && (s.allowed == 0 || s.subs_left == 0) {
                if s.request == 0 && s.subs_left != 0 && !self.requested {
                    self.requested = true;
                    return Ok(self.act(ENTER));
                }
                self.job += 1;
                continue;
            }
            let player = job.player();
            let want = match job {
                Job::Sub(_, on) if self.sub_marked => on,
                _ => player,
            };
            let Some(index) = s.squad.iter().position(|&w| w == want) else {
                self.next_job(Some(format!("player {want} is not in the squad")));
                continue;
            };
            let slot = index as u16 + 1;
            if s.cursor != slot {
                return self.moved(s.cursor, slot);
            }
            match job {
                Job::Sub(..) => {
                    self.sub_marked = !self.sub_marked;
                    if !self.sub_marked {
                        self.pending_check = Some(job);
                        self.job += 1;
                    }
                    return Ok(self.act(ENTER));
                }
                Job::Position(_, code) => {
                    if u16::from((s.position)(player)) == code {
                        self.done.push(job);
                        self.next_job(None);
                        continue;
                    }
                    self.presses += 1;
                    if self.presses > N_POSITIONS + 1 {
                        self.next_job(Some(format!("position {code} not reached")));
                        continue;
                    }
                    return Ok(self.act(KEY_R));
                }
                Job::Name(_, ref text) => {
                    if self.in_name {
                        // back from the editor: done only if the original's own routine was entered for this job and returned
                        // with every key read
                        if !(self.name_entered && self.name_returned) {
                            return Err("the original's name editor was not visited for the requested rename".to_string());
                        }
                        (self.in_name, self.name_entered, self.name_returned) = (false, false, false);
                        self.done.push(job.clone());
                        self.next_job(None);
                        continue;
                    }
                    self.in_name = true;
                    self.name_keys = text.bytes().chain([ENTER]).collect();
                    return Ok(self.act(KEY_F2));
                }
                Job::Own(..) => {
                    if self.in_own {
                        self.in_own = false;
                        if !self.own_failed {
                            self.done.push(job);
                        }
                        self.next_job(None);
                        continue;
                    }
                    self.in_own = true;
                    self.own_failed = false;
                    self.presses = 0;
                    return Ok(self.act(KEY_T));
                }
            }
        }
        Ok(self.act(ESC))
    }

    // -- a player's own tactics (1771:4B61) ---------------------------------------------------------------
    pub fn own_key(&mut self, row: u16, own_set: u8, marking_word: u16, can_mark: bool) -> Result<u8, String> {
        let job = self.jobs[self.job].clone();
        let Job::Own(_, mut wanted, mark) = job.clone() else {
            return Err("the own-tactics screen without an own-tactics job".to_string());
        };
        wanted.sort_by_key(|&(e, _)| e);
        let n = wanted.len() as u32;
        for (e, v) in wanted {
            let has = own_set >> (e + 3) & 1 != 0;
            let val = own_set >> (e - 1) & 1 != 0;
            if match v {
                None => has,
                Some(v) => !has || val != v,
            } {
                if row != u16::from(e) {
                    return self.moved(row, u16::from(e));
                }
                self.presses += 1;
                if self.presses > 3 * n + 3 {
                    return Ok(self.own_refused(job, format!("own tactic {e} not reached")));
                }
                return Ok(self.act(ENTER));
            }
        }
        if let Some(mark) = mark {
            // both automatic and zone can have a zero marking word: the status bit 0x40 tells an explicit choice
            if marking_word != mark || (self.require_protected_mark && self.mark_status & 0x40 == 0) {
                if !can_mark {
                    return Ok(self.own_refused(job, "the original offers no man-marking for this player".to_string()));
                }
                if row != 5 {
                    return self.moved(row, 5);
                }
                self.presses += 1;
                if self.presses > 3 * n + 14 {
                    return Ok(self.own_refused(job, format!("cannot mark player {mark}")));
                }
                return Ok(self.act(ENTER));
            }
        }
        Ok(self.act(ESC))
    }

    // -- the name editor (1771:4859 over 214B:1086) ------------------------------------------------------
    /// The routine is entered for this job's player, from F2.
    pub fn observe_name_entry(&mut self, player: u16, row: u8, column: u8, key: u8) -> Result<(), String> {
        let job = self.jobs.get(self.job);
        if !self.in_name || self.name_entered || !matches!(job, Some(Job::Name(p, _)) if *p == player) || (row, column, key) != (8, 2, KEY_F2) {
            return Err("the original's name editor was entered for something other than the requested rename".to_string());
        }
        self.name_entered = true;
        Ok(())
    }

    /// E44F's return from 1771:4859: the editor took every typed key, Enter last.
    pub fn observe_name_return(&mut self, player: u16) -> Result<(), String> {
        let job = self.jobs.get(self.job);
        if !self.name_entered || self.name_returned || !self.name_keys.is_empty() || !matches!(job, Some(Job::Name(p, _)) if *p == player) {
            return Err("the original's name editor returned before it read every typed key".to_string());
        }
        self.name_returned = true;
        Ok(())
    }

    /// The editor's next key.
    pub fn name_key(&mut self) -> Result<u8, String> {
        match self.name_keys.pop_front() {
            Some(key) if self.in_name => Ok(key),
            _ => Err("the name editor asked for a key the plan did not queue".to_string()),
        }
    }

    fn own_refused(&mut self, job: Job, why: String) -> u8 {
        self.refused.push((job, why));
        self.own_failed = true;
        self.act(ESC)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn renaming() -> MenuPlan {
        MenuPlan::new(0, &[], &[], &[], &[], &vec![], &[(5, "Ab".to_string())])
    }

    fn squad_key(plan: &mut MenuPlan) -> Result<u8, String> {
        let position = |_| 3;
        plan.select_key(&SelectState { cursor: 2, squad: vec![4, 5], allowed: 1, request: 0, subs_left: 2, position: &position })
    }

    #[test]
    fn a_rename_is_f2_then_the_typed_keys_and_is_done_only_when_the_originals_routine_was_seen() {
        let mut plan = renaming();
        assert_eq!(squad_key(&mut plan), Ok(KEY_F2));
        assert!(plan.observe_name_entry(4, 8, 2, KEY_F2).is_err()); // another player
        assert_eq!(plan.observe_name_entry(5, 8, 2, KEY_F2), Ok(()));
        assert!(plan.observe_name_return(5).is_err()); // before every key was read
        assert_eq!([plan.name_key(), plan.name_key(), plan.name_key()], [Ok(b'A'), Ok(b'b'), Ok(ENTER)]);
        assert!(plan.name_key().is_err());
        assert_eq!(plan.observe_name_return(5), Ok(()));
        assert_eq!(squad_key(&mut plan), Ok(ESC));
        assert_eq!(plan.done, [Job::Name(5, "Ab".to_string())]);
        // the editor never entered: the visit is not taken as made
        let mut plan = renaming();
        squad_key(&mut plan).unwrap();
        assert!(squad_key(&mut plan).unwrap_err().contains("was not visited"));
    }

    #[test]
    fn protected_zone_is_chosen_where_an_automatic_mark_would_look_the_same() {
        let marking = || MenuPlan::new(0, &[], &[], &[], &[(5, 0)], &vec![], &[]);
        assert_eq!(marking().own_key(5, 0, 0, true), Ok(ESC)); // the marking word already reads 0
        let mut plan = marking();
        plan.require_protected_mark = true;
        assert_eq!(plan.own_key(1, 0, 0, true), Ok(DOWN)); // towards the marking row
        assert_eq!(plan.own_key(5, 0, 0, true), Ok(ENTER));
        plan.mark_status = 0x40; // now chosen
        assert_eq!(plan.own_key(5, 0, 0, true), Ok(ESC));
    }
}
