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
/// The position goal that is the club's position (the original's C on SELECT TEAM), in place of a code 0..13.
pub const CLUB: u16 = 0xFFFF;
const KEY_C: u8 = b'C';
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
    /// before kick-off: the made pool, the pool pane's scroll and cursor words, a player's club position
    pub pool: Vec<u16>,
    pub pool_scroll: u16,
    pub pool_cursor: u16,
    pub club_position: &'a dyn Fn(u16) -> u8,
    /// with a 22-player squad: put a wanted extra on the bench, and the squad and pool as they then are
    pub ensure: Option<Ensure<'a>>,
}

/// `Match._ensure_selected(wanted, protected)`: None when nothing was changed.
pub type Ensure<'a> = &'a mut dyn FnMut(u16, &[u16]) -> Result<Option<(Vec<u16>, Vec<u16>)>, String>;

impl SelectState<'_> {
    fn select(&mut self, wanted: u16, protected: &[u16]) -> Result<(), String> {
        if let Some(ensure) = self.ensure.as_mut() {
            if let Some((squad, pool)) = ensure(wanted, protected)? {
                (self.squad, self.pool) = (squad, pool);
            }
        }
        Ok(())
    }
}

/// What the plan before kick-off keeps besides a visit's (`route_team.PreMatchPlan`): the swaps are made by DEA6 before play, and every
/// change is witnessed in the original's own routine.
#[derive(Default)]
pub struct Pre {
    /// each marked player's goal: None the default, 0 the protected zone, else the opponent
    marking: Vec<(u16, Option<u16>)>,
    mark_pressed: u32,
    mark_calls: u32,
    mark_pending: bool,
    /// player, the position expected after the key, the key (0 for R, which the original clears)
    position_visit: Option<(u16, u8, u8)>,
    position_entered: bool,
    position_observed: bool,
    /// player, pane (1 the squad's)
    own_visit: Option<(u16, u8)>,
    own_entered: bool,
    own_returned: bool,
    own_initial: u8,
    pool_pane: bool,
    expected_swap: Option<(Vec<u16>, Vec<u16>)>,
    swap_observed: bool,
}

fn mark_reached(status: u8, word: u16, goal: Option<u16>) -> bool {
    match goal {
        None => status & 64 == 0,
        Some(target) => status & 64 != 0 && word == target,
    }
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
    pub pre: Option<Box<Pre>>,
    /// whether a substitution is to stand requested when this visit ends, and whether Enter was pressed for it
    request_goal: Option<bool>,
    request_attempted: bool,
}

pub type Own = Vec<(u16, Vec<(u8, Option<bool>)>)>;

impl MenuPlan {
    #[allow(clippy::too_many_arguments)]
    pub fn new(side: u8, tactics: &[(u8, bool)], subs: &[(u16, u16)], positions: &[(u16, u16)], marking: &[(u16, Option<u16>)], own: &Own,
               names: &[(u16, String)]) -> MenuPlan {
        let mut jobs: Vec<Job> = subs.iter().map(|&(a, b)| Job::Sub(a, b)).collect();
        jobs.extend(positions.iter().map(|&(p, c)| Job::Position(p, c)));
        let mut players: Vec<u16> = marking.iter().map(|&(p, _)| p).chain(own.iter().map(|(p, _)| *p)).collect();
        players.sort_unstable();
        players.dedup();
        for p in players {
            let settings = own.iter().find(|(q, _)| *q == p).map(|(_, s)| s.clone()).unwrap_or_default();
            jobs.push(Job::Own(p, settings, marking.iter().find(|(q, _)| *q == p).and_then(|&(_, o)| o)));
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
                   name_keys: VecDeque::new(), name_entered: false, name_returned: false, pre: None, request_goal: None,
                   request_attempted: false }
    }

    /// `request_substitution`: SELECT TEAM is visited for it, whatever else the answer asks.
    pub fn request(&mut self, goal: bool) {
        self.request_goal = Some(goal);
        if !self.steps.contains(&Screen::Select) {
            self.steps.insert(self.steps.len() - 1, Screen::Select);
        }
    }

    /// `PreMatchPlan.reject_pool_selection`: the original refused to mark the requested pool player of a national squad.
    pub fn reject_pool_selection(&mut self, message: &str) -> bool {
        let marked = self.sub_marked && self.pending_check.is_none() && matches!(self.jobs.get(self.job), Some(Job::Sub(..)));
        let Some(pre) = self.pre.as_mut().filter(|pre| pre.pool_pane && marked) else { return false };
        (pre.expected_swap, pre.swap_observed) = (None, false);
        self.next_job(Some(message.to_string()));
        true
    }

    /// The incoming player of a swap before kick-off that has not yet been witnessed: (outgoing, incoming).
    pub fn pending_swap(&self) -> Option<(u16, u16)> {
        match self.pending_check {
            Some(Job::Sub(off, on)) => Some((off, on)),
            _ => None,
        }
    }

    /// `PreMatchPlan`: the visit before kick-off. The position changes come before the own tactics and renames.
    pub fn before_kick_off(side: u8, tactics: &[(u8, bool)], subs: &[(u16, u16)], positions: &[(u16, u16)], marking: &[(u16, Option<u16>)],
                           own: &Own, names: &[(u16, String)]) -> MenuPlan {
        let mut plan = MenuPlan::new(side, tactics, subs, &[], marking, own, names);
        let at = plan.jobs.iter().position(|j| matches!(j, Job::Own(..) | Job::Name(..))).unwrap_or(plan.jobs.len());
        plan.jobs.splice(at..at, positions.iter().map(|&(p, c)| Job::Position(p, c)));
        if !positions.is_empty() && !plan.steps.contains(&Screen::Select) {
            plan.steps.insert(plan.steps.len() - 1, Screen::Select);
        }
        plan.pre = Some(Box::new(Pre { marking: marking.to_vec(), ..Pre::default() }));
        plan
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

    pub fn select_key(&mut self, s: &mut SelectState) -> Result<u8, String> {
        if let Some(goal) = self.request_goal {
            // Enter toggles the latch when swaps are not allowed; no player is paired
            if s.allowed != 0 {
                return Err("standalone request reached a substitution-enabled SELECT TEAM".to_string());
            }
            if !self.request_attempted && (s.request != 0) != goal {
                self.request_attempted = true;
                return Ok(self.act(ENTER));
            }
            // one Enter also bounds a refusal with no substitution left: the next decision shows the byte
            self.request_goal = None;
        }
        if self.pre.is_some() {
            return self.pre_select_key(s);
        }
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
            if !s.squad.contains(&want) {
                let protected: Vec<u16> = if is_sub { vec![player] } else { vec![] };
                s.select(want, &protected)?;
            }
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
        if let Some(pre) = &self.pre {
            let reached = wanted.iter().all(|&(e, v)| {
                let (has, value) = (own_set >> (e + 3) & 1 != 0, own_set >> (e - 1) & 1 != 0);
                v.map_or(!has, |v| has && value == v)
            });
            if reached {
                let player = job.player();
                let goal = pre.marking.iter().find(|(p, _)| *p == player).map(|&(_, goal)| goal);
                if goal.is_some_and(|goal| !mark_reached(self.mark_status, marking_word, goal)) {
                    if !can_mark {
                        return Err("original pre-match player has no marking row".to_string());
                    }
                    if row != 5 {
                        return self.moved(row, 5);
                    }
                    let pre = self.pre.as_mut().expect("checked");
                    pre.mark_pressed += 1;
                    if pre.mark_pressed > 13 {
                        return Err("original pre-match marking goal was not reached".to_string());
                    }
                    return Ok(self.act(ENTER));
                }
                return Ok(self.act(ESC));
            }
        }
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

    // -- before kick-off (route_team.PreMatchPlan) --------------------------------------------------------
    fn pre(&mut self) -> &mut Pre {
        self.pre.as_mut().expect("a plan before kick-off")
    }

    /// The player's pane and row under the cursor: Ok(None) when there, else the key that goes on.
    fn reach(&mut self, s: &SelectState, player: u16, what: &str) -> Result<Option<u8>, String> {
        let in_pool = !s.squad.contains(&player);
        if in_pool && !s.pool.contains(&player) {
            return Err(format!("pre-match {what} player left squad/pool"));
        }
        if self.pre().pool_pane != in_pool {
            self.pre().pool_pane = in_pool;
            return Ok(Some(self.act(LEFT)));
        }
        if in_pool {
            // the made pool's list index is scroll + cursor - 2
            let here = s.pool_scroll + s.pool_cursor;
            let target = s.pool.iter().position(|&w| w == player).expect("checked") as u16 + 2;
            if here != target {
                self.moves += 1;
                if self.moves > 2 * MAX_MOVES {
                    return Err(format!("pool cursor did not reach the {what} player"));
                }
                return Ok(Some(if here < target { DOWN } else { UP }));
            }
        } else {
            let target = s.squad.iter().position(|&w| w == player).expect("checked") as u16 + 1;
            if s.cursor != target {
                return self.moved(s.cursor, target).map(Some);
            }
        }
        Ok(None)
    }

    fn pre_select_key(&mut self, s: &mut SelectState) -> Result<u8, String> {
        if self.pre().position_visit.is_some() {
            let pre = self.pre();
            if !pre.position_observed {
                return Err("original pre-match position input has no return witness".to_string());
            }
            (pre.position_visit, pre.position_observed, pre.position_entered) = (None, false, false);
            if let Job::Position(_, CLUB) = self.jobs[self.job] {
                self.done.push(self.jobs[self.job].clone());
                self.next_job(None);
            }
        }
        if let Some(job) = self.pending_check.take() {
            let sorted = |words: &[u16]| {
                let mut v = words.to_vec();
                v.sort_unstable();
                v
            };
            let pre = self.pre();
            let made = pre.swap_observed && pre.expected_swap.as_ref().is_some_and(|(squad, pool)| {
                sorted(&s.squad[..11]) == sorted(&squad[..11]) && sorted(&s.squad[11..]) == sorted(&squad[11..]) && &s.pool == pool
            });
            if !made {
                return Err(format!("the original did not make the pre-match swap {job:?}"));
            }
            pre.expected_swap = None;
            self.done.push(job);
        }
        if self.job == self.jobs.len() {
            // the next visit starts in the squad pane: the original's own toggle back
            if self.pre().pool_pane {
                self.pre().pool_pane = false;
                return Ok(self.act(LEFT));
            }
            return Ok(self.act(ESC));
        }
        let job = self.jobs[self.job].clone();
        let wanted = match job {
            Job::Sub(off, on) => vec![off, on],
            _ => vec![job.player()],
        };
        for &word in &wanted {
            if !s.squad.contains(&word) {
                let protected: Vec<u16> = wanted.iter().copied().filter(|&w| w != word && s.squad.contains(&w)).collect();
                s.select(word, &protected)?;
            }
        }
        match job {
            Job::Position(player, goal) => {
                if let Some(key) = self.reach(s, player, "position")? {
                    return Ok(key);
                }
                if goal == CLUB {
                    self.pre().position_visit = Some((player, (s.club_position)(player), KEY_C));
                    return Ok(self.act(KEY_C));
                }
                let now = (s.position)(player);
                if u16::from(now) == goal {
                    self.done.push(job);
                    self.next_job(None);
                    return self.select_key(s);
                }
                // R wraps 0..13 and clears the key word before it returns
                self.pre().position_visit = Some((player, (now + 1) % N_POSITIONS as u8, 0));
                Ok(self.act(KEY_R))
            }
            Job::Own(player, _, _) => {
                if self.in_own {
                    if !self.pre().own_returned || self.own_failed {
                        return Err("original pre-match own input has no completed visit".to_string());
                    }
                    self.done.push(job);
                    self.in_own = false;
                    let pre = self.pre();
                    (pre.own_visit, pre.own_entered, pre.own_returned) = (None, false, false);
                    self.next_job(None);
                    return self.select_key(s);
                }
                if let Some(key) = self.reach(s, player, "own-tactic")? {
                    return Ok(key);
                }
                (self.in_own, self.own_failed, self.presses) = (true, false, 0);
                let squad_pane = u8::from(s.squad.contains(&player));
                let pre = self.pre();
                (pre.own_visit, pre.mark_pressed, pre.mark_calls, pre.mark_pending) = (Some((player, squad_pane)), 0, 0, false);
                Ok(self.act(KEY_T))
            }
            Job::Name(player, ref text) => {
                if self.in_name {
                    if !(self.name_entered && self.name_returned) {
                        return Err("the original's name editor was not visited for the requested rename".to_string());
                    }
                    (self.in_name, self.name_entered, self.name_returned) = (false, false, false);
                    self.done.push(job.clone());
                    self.next_job(None);
                    return self.select_key(s);
                }
                if let Some(key) = self.reach(s, player, "rename")? {
                    return Ok(key);
                }
                self.in_name = true;
                self.name_keys = text.bytes().chain([ENTER]).collect();
                Ok(self.act(KEY_F2))
            }
            Job::Sub(off, on) => {
                if !s.squad.contains(&on) && s.pool.contains(&on) {
                    return self.pool_key(s, off, on);
                }
                // the incoming player is marked first: DEA6 refuses to mark an empty outgoing slot
                let want = if self.sub_marked { off } else { on };
                let slot = s.squad.iter().position(|&w| w == want).ok_or_else(|| format!("pre-match player {want} is no longer in the squad"))? as u16 + 1;
                if s.cursor != slot {
                    return self.moved(s.cursor, slot);
                }
                self.sub_marked = !self.sub_marked;
                if !self.sub_marked {
                    self.expect_swap(s, off, on);
                    self.pending_check = Some(Job::Sub(off, on));
                    self.job += 1;
                }
                Ok(self.act(ENTER))
            }
        }
    }

    /// The incoming player is a made-pool word: mark it in the pool pane, then the outgoing one in the squad pane.
    fn pool_key(&mut self, s: &SelectState, off: u16, on: u16) -> Result<u8, String> {
        let marked = self.sub_marked;
        if self.pre().pool_pane == marked {
            self.pre().pool_pane = !marked;
            return Ok(self.act(LEFT));
        }
        if !marked {
            let at = s.pool_scroll + s.pool_cursor;
            let target = s.pool.iter().position(|&w| w == on).ok_or_else(|| format!("pre-match pool player {on} is no longer in the pool"))? as u16 + 2;
            if at != target {
                self.moves += 1;
                if self.moves > 2 * MAX_MOVES {
                    return Err(format!("the pool cursor does not reach pool index {}", target - 2));
                }
                return Ok(self.act(if at < target { DOWN } else { UP }));
            }
            self.sub_marked = true;
            return Ok(self.act(ENTER));
        }
        let slot = s.squad.iter().position(|&w| w == off).ok_or_else(|| format!("pre-match player {off} is no longer in the squad"))? as u16 + 1;
        if s.cursor != slot {
            return self.moved(s.cursor, slot);
        }
        self.sub_marked = false;
        self.expect_swap(s, off, on);
        self.pending_check = Some(Job::Sub(off, on));
        self.job += 1;
        Ok(self.act(ENTER))
    }

    /// The word lists as DEA6's swap leaves them, before either original sort.
    fn expect_swap(&mut self, s: &SelectState, off: u16, on: u16) {
        let (mut squad, mut pool) = (s.squad.clone(), s.pool.clone());
        if let Some(i) = squad.iter().position(|&w| w == off) {
            if let Some(j) = squad.iter().position(|&w| w == on) {
                squad.swap(i, j);
            } else if let Some(j) = pool.iter().position(|&w| w == on) {
                std::mem::swap(&mut squad[i], &mut pool[j]);
            }
        }
        pool.retain(|&w| w != 0);
        let pre = self.pre();
        (pre.expected_swap, pre.swap_observed) = (Some((squad, pool)), false);
    }

    /// DF29: the original's word swap has returned, its sort has not run.
    pub fn observe_swap(&mut self, squad: &[u16], pool: &[u16]) -> Result<(), String> {
        let pending = self.pending_check.is_some();
        let pre = self.pre();
        let Some((want_squad, want_pool)) = pre.expected_swap.as_ref().filter(|_| pending) else {
            return Err("unexpected pre-match word swap".to_string());
        };
        if squad != want_squad.as_slice() || pool != want_pool.as_slice() {
            return Err("original pre-match word swap differs from requested pair".to_string());
        }
        pre.swap_observed = true;
        Ok(())
    }

    pub fn observe_position_entry(&mut self, player: u16, key: u8) -> Result<(), String> {
        let pre = self.pre();
        let right = pre.position_visit.is_some_and(|(p, _, k)| p == player && key == if k != 0 { KEY_C } else { KEY_R });
        if !right || pre.position_entered {
            return Err("original pre-match position entry differs from requested input".to_string());
        }
        pre.position_entered = true;
        Ok(())
    }

    pub fn observe_position(&mut self, player: u16, position: u8, key: u8) -> Result<(), String> {
        let pre = self.pre();
        if !pre.position_entered || pre.position_visit != Some((player, position, key)) {
            return Err("original pre-match position return differs from requested input".to_string());
        }
        pre.position_observed = true;
        Ok(())
    }

    pub fn observe_own_entry(&mut self, player: u16, pane: u8, key: u8, own_set: u8) -> Result<(), String> {
        let pre = self.pre();
        if pre.own_visit != Some((player, pane)) || pre.own_entered || key != KEY_T {
            return Err("original pre-match own entry differs from requested input".to_string());
        }
        (pre.own_entered, pre.own_initial) = (true, own_set);
        Ok(())
    }

    pub fn observe_own(&mut self, player: u16, pane: u8, own_set: u8, key: u8, default: u8) -> Result<(), String> {
        let job = self.jobs.get(self.job).cloned();
        let pre = self.pre();
        if !pre.own_entered || pre.own_visit != Some((player, pane)) || key != ESC {
            return Err("original pre-match own return differs from requested input".to_string());
        }
        let Some(Job::Own(_, settings, _)) = job else {
            return Err("original pre-match own return differs from requested input".to_string());
        };
        for (element, goal) in settings {
            let bit = |byte: u8, k: u8| byte >> k & 1 != 0;
            let (has, value) = (bit(own_set, element + 3), bit(own_set, element - 1));
            match goal {
                None if has || (bit(pre.own_initial, element + 3) && value != bit(default, element - 1)) => {
                    return Err("original pre-match own inheritance was not reached".to_string());
                }
                Some(goal) if !has || value != goal => return Err("original pre-match own value was not reached".to_string()),
                _ => {}
            }
        }
        pre.own_returned = true;
        Ok(())
    }

    pub fn observe_mark_entry(&mut self, player: u16, pane: u8, key: u8, row: u16) -> Result<(), String> {
        let pre = self.pre();
        if pre.own_visit != Some((player, pane)) || !pre.marking.iter().any(|(p, _)| *p == player) || !pre.own_entered || pre.mark_pending
            || pre.mark_calls >= pre.mark_pressed || pane != 1 || key != ENTER || row != 5 {
            return Err("original pre-match marking entry differs from requested row5".to_string());
        }
        pre.mark_pending = true;
        Ok(())
    }

    pub fn observe_mark_return(&mut self, player: u16, pane: u8, key: u8, row: u16) -> Result<(), String> {
        let pre = self.pre();
        if !pre.mark_pending || pre.own_visit != Some((player, pane)) || key != ENTER || row != 5 {
            return Err("original pre-match marking return differs from requested row5".to_string());
        }
        pre.mark_pending = false;
        pre.mark_calls += 1;
        Ok(())
    }

    pub fn observe_mark_visit(&mut self, player: u16, status: u8, word: u16) -> Result<(), String> {
        let pre = self.pre();
        let goal = pre.marking.iter().find(|(p, _)| *p == player).map(|&(_, goal)| goal);
        if goal.is_some_and(|goal| !pre.own_returned || pre.mark_pending || pre.mark_calls != pre.mark_pressed || !mark_reached(status, word, goal)) {
            return Err("original pre-match marking goal or call witness was not reached".to_string());
        }
        Ok(())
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
        plan.select_key(&mut SelectState { cursor: 2, squad: vec![4, 5], allowed: 1, request: 0, subs_left: 2, position: &position, pool: vec![],
                                       pool_scroll: 0, pool_cursor: 0, club_position: &position,
                                       ensure: None })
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
        let marking = || MenuPlan::new(0, &[], &[], &[], &[(5, Some(0))], &vec![], &[]);
        assert_eq!(marking().own_key(5, 0, 0, true), Ok(ESC)); // the marking word already reads 0
        let mut plan = marking();
        plan.require_protected_mark = true;
        assert_eq!(plan.own_key(1, 0, 0, true), Ok(DOWN)); // towards the marking row
        assert_eq!(plan.own_key(5, 0, 0, true), Ok(ENTER));
        plan.mark_status = 0x40; // now chosen
        assert_eq!(plan.own_key(5, 0, 0, true), Ok(ESC));
    }

    #[test]
    fn the_plan_before_kick_off_puts_positions_first_and_demands_the_originals_witness() {
        let own: Own = vec![(5, vec![(1, Some(true))])];
        let mut plan = MenuPlan::before_kick_off(0, &[], &[(1, 2)], &[(5, 3)], &[(6, None)], &own, &[(7, "A".to_string())]);
        let kinds: Vec<&str> = plan.jobs.iter().map(Job::kind).collect();
        assert_eq!(kinds, ["sub", "position", "own", "own", "name"]);
        assert!(plan.observe_swap(&[1], &[]).unwrap_err().contains("unexpected"));
        assert!(plan.observe_position(5, 3, 0).unwrap_err().contains("return differs"));
        assert!(plan.observe_position_entry(5, b'R').unwrap_err().contains("entry differs"));
        assert!(plan.observe_own_entry(5, 1, b'T', 0).unwrap_err().contains("entry differs"));
        assert!(plan.observe_mark_return(6, 1, 13, 5).unwrap_err().contains("return differs"));
        assert!(plan.observe_mark_visit(6, 64, 9).unwrap_err().contains("witness"));
        assert!(plan.observe_mark_visit(8, 64, 9).is_ok());                    // a player with no mark asked for
    }

    #[test]
    fn a_refused_pool_player_of_a_national_squad_gives_up_that_swap_only() {
        let swaps = [(1, 9), (2, 8)];
        let visit = || MenuPlan::before_kick_off(0, &[], &swaps, &[], &[], &vec![], &[]);
        let mut plan = visit();
        assert!(!plan.reject_pool_selection("no"));                       // nothing is marked in the pool
        plan.sub_marked = true;
        assert!(!plan.reject_pool_selection("no"));                       // marked, but in the squad pane
        plan.pre.as_mut().unwrap().pool_pane = true;
        assert!(plan.reject_pool_selection("cannot alter squad during a tour"));
        assert_eq!((plan.job, plan.sub_marked, plan.refused.len()), (1, false, 1));
        let mut stopped = MenuPlan::new(0, &[], &swaps, &[], &[], &vec![], &[]);
        stopped.sub_marked = true;
        assert!(!stopped.reject_pool_selection("no"));                    // only the plan before kick-off has a pool pane
    }

    #[test]
    fn a_request_visits_select_team_presses_enter_once_and_not_at_all_when_it_stands() {
        let position = |_| 3;
        for (standing, goal, key) in [(0, true, screens_enter()), (1, true, ESC), (1, false, screens_enter()), (0, false, ESC)] {
            let mut plan = MenuPlan::new(0, &[], &[], &[], &[], &vec![], &[]);
            plan.request(goal);
            assert_eq!(plan.steps, [Screen::Select, Screen::Play]);
            let state = || SelectState { cursor: 1, squad: vec![4], allowed: 0, request: standing, subs_left: 2, position: &position,
                                         pool: vec![], pool_scroll: 0, pool_cursor: 0, club_position: &position, ensure: None };
            assert_eq!(plan.select_key(&mut state()), Ok(key), "{standing} {goal}");
        }
    }

    fn screens_enter() -> u8 {
        ENTER
    }
}
