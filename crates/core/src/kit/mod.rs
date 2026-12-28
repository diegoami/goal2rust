//! T76: the match kit (`original_match/match.py`) on the pure executor: the fixture written into the image, the hooks and watched writes,
//! the key reads answered, the game's writes turned into events, the decisions, and the result. What a match of goal2's state needs; the
//! application features (pre-match edits and the rest, docs/tasks/T76.md) are refused.
pub mod image;
mod installed;
pub mod screens;

use crate::engine::{fold, mix, slot, DIGEST_START};
use crate::frame::{Call, Cx, Machine, PortFrame, Step};
use crate::host::{Host, Reg};
use crate::mem::MEM_SIZE;
use image::*;
pub use installed::INSTALLED;
use screens::{MenuPlan, Own, SelectState};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};

const EBP: usize = 6;
const ESP: usize = 7;
const EFLAGS: usize = 8;
const CS: usize = 9;
const DS: usize = 10;
const ES: usize = 11;
const SS: usize = 12;
const EIP: usize = 13;

const RUN_MATCH: (&str, &str) = ("0791:F1F6", "000E:6F1D");
const PLAYER_UPDATE: (&str, &str) = ("0791:B7FA", "000E:6FFD");
const SS_PARAGRAPH: u16 = 0x3052;
const ENTRY_SP: u16 = 0x3EC0;
const ENTRY_BP: u16 = 0x3EDE;
const DELAY_COUNT: u16 = 0xA9FF;
const PUSHED_BACK: u16 = 0x79AE;
const KEY: u16 = 0xA976;
const SITE_BOARD: &str = "0791:041A";
const SITE_POLL: &str = "0791:93D3";
const SITE_NOTICE: &str = "0791:8050";
const SITE_PROMPT: &str = "0791:CEED";
const SITE_SELECT: &str = "0791:E61F";
const SITE_MENU: &str = "214B:157C";
const SITE_MESSAGE: &str = "214B:098A";
const SITE_NAME_KEY: &str = "214B:112B"; // 214B:1086's key read: the name editor F2 opens
const KP_NAME: &str = "214B:0DB9"; // the editor's wait for a key
const INITIALS_PTR: u16 = 0x9B70; // far pointer to the players' initials, one byte a word
/// The decisions whose team menu opens SELECT TEAM, where F2 renames (a pre-match rename needs pre-match edits, not translated).
const NAME_CONTEXTS: [&str; 5] = ["pre_match", "half_time", "substitution", "pause", "extra_time"];
const KP_POLL: &str = "0791:93C2";
const KP_WAIT: &str = "0791:CC54";
const KP_PROMPT: &str = "0791:CEDE";
const KP_NOTICE: &str = "0791:8047";
const TABLE_KEY: &str = "1771:9567";
const CONFIDENCE: usize = 0x0C;
const STATUS: usize = 0x10;
const PLAYER_POSITION: usize = 0x06;
const PLAYER_ENERGY: usize = 0x0E;
const OWN_TACTICS: usize = 0x0F;
const PLAYER_STATUS: usize = 0x10;
const SUSPENDED: u8 = 0x80;
const SENT_OFF: u8 = 0x20;
const CARRIED_BOOKING: u8 = 0x08;
const SUBSTITUTED_OFF: u8 = 0x04;
const SEED: u16 = 0x7B62;
const MINUTE: u16 = 0x831F;
const SUBTICK: u16 = 0x831D;
const SCORE: u16 = 0x9B3C;
const STATS: u16 = 0x7B7E;
const STAT_NAMES: [&str; 10] = ["corners", "free_kicks", "penalties", "shots", "on_target", "saves", "fouls", "bookings", "red_cards", "injuries"];
const RING: u16 = 0x7C38;
const RING_REC: u32 = 6;
const RING_NEWEST: u16 = 0x80EE;
const SCORERS: u16 = 0x7BD1;
const SCORERS_SIDE: u32 = 0x21;
const MOTM: u16 = 0x7C3A;
const GOAL_COUNTS: u16 = 0x80F0;
const BARS: [u16; 2] = [0x80F2, 0x80F6];
const SCREEN_PTR: u16 = 0xA96A;
const PITCH: u16 = 0x80E8;
const PITCH_SIZE: u32 = 0x16;
const GOAL_WRITE: &str = "0791:685C";
const CANCEL_WRITE: &str = "0791:68B3";
const QUICK_CLEAR: &str = "0791:D77B";
const QUICK_COMMIT: &str = "0791:DA58";
const QUICK_SCRATCH: [&str; 2] = ["0791:B261", "0791:D8A5"];
const EXTRA_TIME_CLOCK: &str = "0791:9B15";
pub const KINDS: [u8; 14] = [1, 2, 3, 5, 6, 7, 8, 101, 102, 103, 200, 201, 202, 203];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    Decision,
    Events,
}

#[derive(Clone, Copy, Debug)]
enum Hook {
    KeyPressed,
    ReadKey,
    TeamMenu,
    Notice,
    Prompt,
    Wait,
    TakerAccepted,
    NameEntry,
    NameReturn,
    PreSwap,
    PrePositionEntry,
    PrePosition,
    PreOwnEntry,
    PreOwn,
    PreMarkEntry,
    PreMarkReturn,
    Tick,
    Play,
    Played,
    Message,
    Shootout,
    Kick,
    Kicked,
    WaitFamily,
    Candidate(Card),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Card {
    Booking,
    SendingOff,
    Injury,
}
const CARDS: [Card; 3] = [Card::Booking, Card::SendingOff, Card::Injury];
impl Card {
    fn event(self) -> &'static str {
        match self {
            Card::Booking => "booking",
            Card::SendingOff => "sending_off",
            Card::Injury => "injury",
        }
    }
    fn writer(self) -> &'static str {
        match self {
            Card::Booking => "0791:7A01",
            Card::SendingOff => "0791:7B6D",
            Card::Injury => "0791:7DD9",
        }
    }
}

#[derive(Clone, Copy)]
enum Watch {
    Line,
    Score,
    Cards(usize),
    Minute,
    SubsLeft,
}

/// What the kit takes to start a match (`Match.__init__`).
#[derive(Clone, Default)]
pub struct Options {
    pub first: u16,
    pub second: u16,
    pub index: Option<u16>,
    pub kind: u8,
    pub managed: Option<u16>,
    pub captain: Option<u16>,
    pub seed: Option<u16>,
    pub delay_byte: Option<u8>,
    pub substitutions: Option<[u8; 2]>,
    /// all player records, or all country records, one after the other
    pub players: Option<Vec<u8>>,
    pub countries: Option<Vec<u8>>,
    pub ticks: bool,
    pub record_draws: bool,
    pub set_piece: bool,
    /// the extra places of a 22-player national squad (`extra_players`), out of the manager's pool; empty without them
    pub extra_players: Vec<u16>,
    pub tail: bool,
    /// the managed squad's player records at every decision
    pub live_players: bool,
    /// the original's substitution offers are asked: accept, dismiss or let it time out
    pub substitution_control: bool,
    /// route entry only: the menu before kick-off is a decision
    pub pre_match_edits: bool,
    /// route entry only: the review after full time is a decision, left by `post_match_exit`
    pub post_match_review: bool,
}

fn number(v: &Value, what: &str, max: u64) -> Result<u64, String> {
    v.as_u64().filter(|&n| n <= max).ok_or_else(|| format!("{what}: {v} is not a whole number up to {max}"))
}

impl Options {
    /// From the JSON the recorder and the command line use. A key the kit does not translate is refused, never ignored.
    pub fn from_json(v: &Value) -> Result<Options, String> {
        let map = v.as_object().ok_or("options: an object")?;
        let mut o = Options { kind: 1, tail: true, ..Options::default() };
        let records = |x: &Value, what: &str, n: usize, size: usize| -> Result<Option<Vec<u8>>, String> {
            if x.is_null() {
                return Ok(None);
            }
            let s = x.as_str().ok_or_else(|| format!("{what}: hex"))?;
            if s.len() != 2 * n * size {
                return Err(format!("{what}: {n} records of {size} bytes"));
            }
            (0..n * size).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).map_err(|_| format!("{what}: hex"))).collect::<Result<_, _>>().map(Some)
        };
        for (key, x) in map {
            match key.as_str() {
                "first" => o.first = number(x, "first", 128)? as u16,
                "second" => o.second = number(x, "second", 128)? as u16,
                "index" => o.index = if x.is_null() { None } else { Some(number(x, "index", 0xFFFF)? as u16) },
                "kind" => o.kind = number(x, "kind", 255)? as u8,
                "managed" => o.managed = if x.is_null() { None } else { Some(number(x, "managed", 128)?.max(1) as u16) },
                "captain" => o.captain = if x.is_null() { None } else { Some(number(x, "captain", 0xFFFF)? as u16) },
                "seed" => o.seed = if x.is_null() { None } else { Some(number(x, "seed", 0xFFFF)? as u16) },
                "delay_byte" => o.delay_byte = if x.is_null() { None } else { Some(number(x, "delay_byte", 255)? as u8) },
                "substitutions" => {
                    o.substitutions = match x {
                        Value::Null => None,
                        Value::Array(a) if a.len() == 2 => Some([number(&a[0], "substitutions", 255)? as u8, number(&a[1], "substitutions", 255)? as u8]),
                        _ => {
                            let b = number(x, "substitutions", 255)? as u8;
                            Some([b, b])
                        }
                    }
                }
                "players" => o.players = records(x, "players", N_PLAYERS, PLAYER_SIZE)?,
                "countries" => o.countries = records(x, "countries", N_COUNTRIES, COUNTRY_SIZE)?,
                "ticks" => o.ticks = x.as_bool().ok_or("ticks: a boolean")?,
                "record_draws" => o.record_draws = x.as_bool().ok_or("record_draws: a boolean")?,
                "set_piece" => o.set_piece = x.as_bool().ok_or("set_piece: a boolean")?,
                "tail" => o.tail = x.as_bool().ok_or("tail: a boolean")?,
                "live_players" => o.live_players = x.as_bool().ok_or("live_players: a boolean")?,
                "substitution_control" => o.substitution_control = x.as_bool().ok_or("substitution_control: a boolean")?,
                "extra_players" => {
                    let words = match x {
                        Value::Null => vec![],
                        Value::Array(a) => a.iter().map(|w| w.as_u64().filter(|w| (1..=3060).contains(w)).map(|w| w as u16))
                            .collect::<Option<Vec<u16>>>().ok_or("extra_players needs up to4 distinct integer player words")?,
                        _ => return Err("extra_players needs up to4 distinct integer player words".to_string()),
                    };
                    if words.len() > 4 || words.iter().enumerate().any(|(i, w)| words[..i].contains(w)) {
                        return Err("extra_players needs up to4 distinct integer player words".to_string());
                    }
                    o.extra_players = words;
                }
                other => return Err(format!("the Rust kit does not translate the option `{other}`")),
            }
        }
        Ok(o)
    }
}

impl Options {
    /// `Match.configure_route_entry`'s keyword arguments.
    pub fn route_config(v: &Value) -> Result<Options, String> {
        let map = v.as_object().ok_or("options: an object")?;
        let mut rest = map.clone();
        let flag = |map: &mut Map<String, Value>, key: &str| match map.remove(key) {
            None => Ok(false),
            Some(x) => x.as_bool().ok_or_else(|| format!("{key}: a boolean")),
        };
        let pre_match_edits = flag(&mut rest, "pre_match_edits")?;
        let post_match_review = flag(&mut rest, "post_match_review")?;
        if let Some(key) = rest.keys().find(|k| !["substitutions", "ticks", "record_draws", "set_piece", "live_players", "substitution_control", "captain", "extra_players"].contains(&k.as_str())) {
            return Err(format!("`{key}` is no option of a route entry"));
        }
        let mut o = Options::from_json(&Value::Object(rest))?;
        (o.pre_match_edits, o.post_match_review) = (pre_match_edits, post_match_review);
        Ok(o)
    }
}

/// The match a season stopped at (`Match.from_route_entry`): the processor's 16 registers and the fixture at the season's cursor.
pub struct RouteEntry {
    pub context: Map<String, Value>,
    pub first: u16,
    pub second: u16,
    pub index: u16,
    pub kind: u8,
}

#[derive(Clone, Debug)]
pub struct Event {
    pub kind: &'static str,
    pub minute: u16,
    pub score: [u16; 2],
    pub data: Value,
}

impl Event {
    pub fn to_json(&self) -> Value {
        json!({"kind": self.kind, "minute": self.minute, "score": self.score, "data": self.data})
    }
}

/// The arguments of `Match.answer` the kit translates.
const ANSWERS: [&str; 15] = ["substitutions", "tactics", "positions", "marking", "own_tactics", "quick", "speed", "shootout_order", "taker",
                             "edit_only", "names", "opportunity", "post_match_exit", "captain", "request_substitution"];

/// An answer's arguments; one the kit does not translate is refused, whatever the match is waiting for.
fn answer_keys(args: &Value) -> Result<&Map<String, Value>, String> {
    let map = args.as_object().ok_or("an answer is an object")?;
    match map.keys().find(|k| !ANSWERS.contains(&k.as_str())) {
        Some(key) => Err(format!("the Rust kit does not translate the answer `{key}`")),
        None => Ok(map),
    }
}

/// A decision's answer, checked (`Match.answer`).
#[derive(Clone, Default, Debug)]
struct Answer {
    substitutions: Vec<(u16, u16)>,
    tactics: Vec<(u8, bool)>,
    positions: Vec<(u16, u16)>,
    /// None: the default target, given before kick-off
    marking: Vec<(u16, Option<u16>)>,
    own: Own,
    quick: bool,
    speed: Option<u8>,
    taker: Option<u16>,
    shootout_order: Vec<u16>,
    edit_only: bool,
    names: Vec<(u16, String)>,
    /// the key a substitution offer is answered with: Some(None) lets it time out
    opportunity: Option<Option<u8>>,
    /// a substitution to stand requested, or not, after a paused edit
    request: Option<bool>,
}

impl Answer {
    fn changes(&self) -> bool {
        !(self.substitutions.is_empty() && self.tactics.is_empty() && self.positions.is_empty() && self.marking.is_empty() && self.own.is_empty()
            && self.names.is_empty())
    }
}

#[derive(Clone)]
struct Prompt {
    notice: bool,
    key: Option<u8>,
    role: u8,
    waited: bool,
    initial: bool,
    target: Option<u16>,
    moves: u32,
}

#[derive(Clone)]
struct Kick {
    team: u8,
    player: u16,
    name: String,
    scored: bool,
    round: usize,
}

enum Pending {
    Line([u16; 3], u16),
    Minute([u16; 3]),
    ExtraTime([u16; 3]),
    Kick([u16; 3]),
    Goal([u16; 3], usize, bool),
    Disallowed([u16; 3], usize),
    Substitution([u16; 3], usize),
    Card([u16; 3], Card, usize, u16),
}

#[derive(Default)]
struct State {
    player_update: bool,
    fresh: bool,
    over: bool,
    full_time: bool,
    minute: u16,
    score: [u16; 2],
    squads: Option<[Vec<u16>; 2]>,
    scorers: [Vec<(u16, u8)>; 2],
    candidates: [Vec<u16>; 3],
    menu_context: Option<String>,
    /// an edit kept the menu open: the next visit asks the decision again
    editing_menu: bool,
    /// an edit kept SELECT TEAM open: the next answer continues at this same key read
    editing_select: bool,
    menu_half: u8,
    notice: Option<Answer>,
    answer: Option<Answer>,
    waiting: Option<Value>,
    poll_keys: Vec<u8>,
    prompt: Option<Prompt>,
    pending_subs: Vec<(u16, u16)>,
    recording: bool,
    decisions: Vec<Value>,
    draws: Vec<[u16; 4]>,
    commentary: Vec<Value>,
    half_time_score: Option<[u16; 2]>,
    board: Option<Value>,
    ticks: u64,
    kickoff_seed: Option<u16>,
    /// the twenty and the extra places, when the match has them (`st["national_roster"]`)
    national_roster: Option<Vec<u16>>,
    /// the captain chosen at the decision before kick-off, over the configured one; Some(None) is the original's own
    kickoff_captain: Option<Option<u16>>,
    live: bool,
    pending: Vec<Pending>,
    goals: Vec<Value>,
    goals_disallowed: Vec<Value>,
    bookings: Vec<Value>,
    sendings_off: Vec<Value>,
    injuries: Vec<(usize, u16, Value)>,
    substitutions: Vec<Value>,
    extra_time: bool,
    shootout: bool,
    score_90: Option<[u16; 2]>,
    score_120: Option<[u16; 2]>,
    kick: Option<Kick>,
    kicks: Vec<(Kick, Value)>,
    order: Option<(VecDeque<u16>, u32)>,
    players_before: Vec<(u16, [u16; 4])>,
    message: Option<String>,
    refused: Option<String>,
    budget: Option<[u8; 2]>,
    fixture_after: Option<Vec<u8>>,
    quick: Option<[u16; 2]>,
}

/// The machine and the kit's state in one: the host every port runs on.
pub struct Kit {
    pub memory: Vec<u8>,
    tail_memory: Vec<u8>,
    header: Vec<u8>,
    pub regs: [u32; 14],
    pub load: u16,
    entries: Vec<(u32, bool)>,
    trace: u64,
    pc_override: Option<u32>,
    stop: Option<Stop>,
    hooks: HashMap<u32, Hook>,
    watches: Vec<(u32, u32, Watch)>,
    ports: HashMap<u32, &'static str>,
    opts: Options,
    managed: u16,
    side: Option<u8>,
    st: State,
    queue: VecDeque<Event>,
    menu: Option<MenuPlan>,
    ported_key: Option<(String, u8)>,
    inputs: Vec<Value>,
    fixture_ptr: (u16, u32),
    image_sha256: String,
    templates: Option<Vec<String>>,
}

impl Kit {
    /// `Match.__init__` up to the first run: the image with the fixture written into it, the hooks, and run_match's far call set up.
    pub fn new(image: Image, opts: Options) -> Result<Kit, String> {
        let mut o = opts;
        if !KINDS.contains(&o.kind) {
            return Err(format!("fixture kind {} is none of the kinds the original's builders write", o.kind));
        }
        if o.first == o.second {
            return Err("the fixture needs two distinct countries".to_string());
        }
        for c in [o.first, o.second] {
            if !(1..=128).contains(&c) {
                return Err(format!("country {c} is not 1..128"));
            }
        }
        if image.memory.len() < MEM_SIZE as usize {
            return Err("the image is shorter than the guest's memory".to_string());
        }
        let mut full = image.header.clone();
        full.extend_from_slice(&image.memory);
        let image_sha256 = sha256_hex(&full);
        let mut memory = image.memory;
        let tail_memory = memory.split_off(MEM_SIZE as usize);
        let mut regs = [0u32; 14];
        regs[EFLAGS] = 2;
        let load = image.load;
        let lin = |a: &str| {
            let (seg, off) = a.split_once(':').expect("SSSS:OOOO");
            u32::from(load.wrapping_add(u16::from_str_radix(seg, 16).unwrap())) * 16 + u32::from_str_radix(off, 16).unwrap()
        };
        let mut kit = Kit {
            memory, tail_memory, header: image.header, regs, load, entries: vec![], trace: 0, pc_override: None, stop: None,
            hooks: HashMap::new(), watches: vec![], ports: INSTALLED.iter().map(|a| (lin(a), *a)).collect(), opts: Options::default(), managed: 0,
            side: None, st: State::default(), queue: VecDeque::new(), menu: None, ported_key: None, inputs: vec![], fixture_ptr: (0, 0),
            image_sha256, templates: None,
        };
        if let Some(players) = o.players.clone() {
            let at = kit.far(PLAYERS_PTR)?;
            kit.declare("goal2's player records [DS:A91B]", at, &players)?;
        }
        if let Some(countries) = o.countries.clone() {
            let at = kit.far(COUNTRIES_PTR)?;
            kit.declare("goal2's country records [DS:A917]", at, &countries)?;
        }
        let managed = match o.managed {
            Some(m) => m,
            None => {
                let mut human = vec![];
                for c in [o.first, o.second] {
                    if kit.manager_byte(c)? > 0x80 {
                        human.push(c);
                    }
                }
                if human.len() != 1 {
                    return Err("name the managed country: the image's human country is not in this fixture".to_string());
                }
                human[0]
            }
        };
        if !(1..=128).contains(&managed) {
            return Err("the managed country must be 1..128".to_string());
        }
        kit.make_managed(managed, &o)?;
        let index = match o.index {
            Some(i) => i,
            None => kit.rd_far(GAME_PTR, 0x26, 2)? as u16,
        };
        o.index = Some(index);
        kit.managed = managed;
        kit.side = if managed == o.first { Some(0) } else if managed == o.second { Some(1) } else { None };
        if let Some(captain) = o.captain {
            if kit.side.is_none() || !kit.squad(managed)?[..11].contains(&captain) {
                return Err(format!("captain {captain} is not in the managed eleven"));
            }
        }
        kit.opts = o.clone();
        let roster = kit.extended_roster()?;
        kit.write_fixture(index)?;
        let at = u32::from(kit.ds()) * 16 + u32::from(DELAY_COUNT);
        kit.declare("delay calibration dword DS:A9FF", at, &20u32.to_le_bytes())?;
        kit.session()?;
        kit.st.national_roster = roster;
        kit.call(RUN_MATCH)?;
        Ok(kit)
    }

    /// `Match.from_route_entry` and `configure_route_entry`: the season's own memory and registers at 0791:F1F6, nothing set up.
    pub fn route_entry(image: Image, entry: &RouteEntry, options: Options) -> Result<Kit, String> {
        let mut o = options;
        if image.memory.len() < MEM_SIZE as usize {
            return Err("the image is shorter than the guest's memory".to_string());
        }
        let mut full = image.header.clone();
        full.extend_from_slice(&image.memory);
        let image_sha256 = sha256_hex(&full);
        let mut memory = image.memory;
        let tail_memory = memory.split_off(MEM_SIZE as usize);
        let load = image.load;
        let mut regs = [0u32; 14];
        for name in ["fs", "gs"] {
            if !entry.context.contains_key(&name.to_uppercase()) {
                return Err("route entry requires the complete 16-register context".to_string());
            }
        }
        for (k, name) in crate::engine::NAMES.iter().enumerate() {
            regs[k] = entry.context.get(&name.to_uppercase()).and_then(Value::as_u64).filter(|&v| v <= u64::from(u32::MAX))
                .ok_or("route entry requires the complete 16-register context")? as u32;
        }
        if entry.context.len() != 16 {
            return Err("route entry requires the complete 16-register context".to_string());
        }
        let lin = |a: &str| {
            let (seg, off) = a.split_once(':').expect("SSSS:OOOO");
            u32::from(load.wrapping_add(u16::from_str_radix(seg, 16).unwrap())) * 16 + u32::from_str_radix(off, 16).unwrap()
        };
        let mut kit = Kit {
            memory, tail_memory, header: image.header, regs, load, entries: vec![], trace: 0, pc_override: None, stop: None,
            hooks: HashMap::new(), watches: vec![], ports: INSTALLED.iter().map(|a| (lin(a), *a)).collect(), opts: Options::default(), managed: 0,
            side: None, st: State::default(), queue: VecDeque::new(), menu: None, ported_key: None, inputs: vec![], fixture_ptr: (0, 0),
            image_sha256, templates: None,
        };
        let (cs, ip) = (regs[CS] & 0xFFFF, regs[EIP] & 0xFFFF);
        if (cs.wrapping_sub(u32::from(load)), ip) != (0x0791, 0xF1F6) {
            return Err("route entry must be actual 0791:F1F6".to_string());
        }
        let ds = u32::from(kit.ds());
        if (regs[SS] & 0xFFFF, regs[ESP] & 0xFFFF, regs[EBP] & 0xFFFF, regs[DS] & 0xFFFF)
            != (u32::from(kit.seg(SS_PARAGRAPH)), u32::from(ENTRY_SP), u32::from(ENTRY_BP), ds) {
            return Err("route entry has the wrong SS/SP/BP/DS frame".to_string());
        }
        let sp = u32::from(kit.seg(SS_PARAGRAPH)) * 16 + u32::from(ENTRY_SP);
        if (kit.word_at(sp)?, kit.word_at(sp + 2)?) != (0x6F1D, load.wrapping_add(0xE)) {
            return Err("route entry far return is not 000E:6F1D".to_string());
        }
        let game = kit.far(GAME_PTR)?;
        let index = kit.word_at(game + 0x26)?;
        if entry.index != index || !KINDS.contains(&entry.kind) || !(1..kit.word_at(game + 0x28)?).contains(&index) {
            return Err("route entry fixture/index is not the pending cursor".to_string());
        }
        let offset = kit.rd(FIXTURES_PTR, 2)?.wrapping_add(FIXTURE_SIZE as u32 * u32::from(index - 1)) as u16;
        let segment = kit.rd(FIXTURES_PTR + 2, 2)? as u16;
        if (kit.word_at(sp + 4)?, kit.word_at(sp + 6)?) != (offset, segment) {
            return Err("route entry fixture far argument differs".to_string());
        }
        let fx = u32::from(segment) * 16 + u32::from(offset);
        if (kit.word_at(fx + 4)?, kit.word_at(fx + 6)?, kit.byte(fx + 2)?) != (entry.first, entry.second, entry.kind) {
            return Err("route entry fixture record differs".to_string());
        }
        if !(1..=128).contains(&entry.first) || !(1..=128).contains(&entry.second) || entry.first == entry.second {
            return Err("route entry needs distinct valid countries".to_string());
        }
        let mut humans = vec![];
        for c in [entry.first, entry.second] {
            if kit.manager_byte(c)? > 128 {
                humans.push(c);
            }
        }
        if humans.len() > 1 {
            return Err("two human participants are not supported".to_string());
        }
        let managed = match humans.first() {
            Some(&c) => c,
            None => {
                let at = kit.far(MANAGERS_PTR)? + 3 * (128 + u32::from(kit.byte(game + 1)?));
                u16::from(kit.byte(at)?)
            }
        };
        if !(1..=128).contains(&managed) {
            return Err("route entry managed country does not match its existing manager".to_string());
        }
        (o.first, o.second, o.index, o.kind, o.tail) = (entry.first, entry.second, Some(index), entry.kind, false);
        let captain = o.captain;
        (o.managed, o.seed, o.delay_byte, o.players, o.countries) = (Some(managed), None, None, None, None);
        kit.managed = managed;
        kit.side = if managed == entry.first { Some(0) } else if managed == entry.second { Some(1) } else { None };
        if let Some(captain) = captain {
            if kit.side.is_none() || !kit.squad(managed)?[..11].contains(&captain) {
                return Err("route entry captain must belong to the current managed eleven".to_string());
            }
        }
        kit.fixture_ptr = (segment, u32::from(offset));
        kit.opts = o;
        let roster = kit.extended_roster()?;
        kit.session()?;
        kit.st.national_roster = roster;
        kit.st.fresh = true;
        Ok(kit)
    }

    /// `_initialize_session`: the players as they are, the hooks and the watched words.
    fn session(&mut self) -> Result<(), String> {
        let load = self.load;
        let lin = |a: &str| {
            let (seg, off) = a.split_once(':').expect("SSSS:OOOO");
            u32::from(load.wrapping_add(u16::from_str_radix(seg, 16).unwrap())) * 16 + u32::from_str_radix(off, 16).unwrap()
        };
        self.st.players_before = self.players_now()?;
        for (address, hook) in [
            ("214B:0723", Hook::KeyPressed), ("214B:08DD", Hook::ReadKey), ("0791:ED8A", Hook::TeamMenu), ("0791:7FCF", Hook::Notice),
            ("0791:CC7B", Hook::Prompt), ("0791:CC2E", Hook::Wait), ("0791:D010", Hook::TakerAccepted), ("0791:970C", Hook::Tick),
            ("1771:4859", Hook::NameEntry), ("0791:E700", Hook::NameReturn),
            ("0791:DF29", Hook::PreSwap), ("1771:4952", Hook::PrePositionEntry), ("0791:E72A", Hook::PrePosition),
            ("1771:4B61", Hook::PreOwnEntry), ("0791:E75D", Hook::PreOwn), ("1771:49B8", Hook::PreMarkEntry), ("1771:4C2B", Hook::PreMarkReturn),
            ("0791:F098", Hook::Play), ("0791:F2E3", Hook::Played), ("214B:1765", Hook::Message), ("0791:A10A", Hook::Shootout),
            ("0791:A006", Hook::Kick), ("0791:A1EF", Hook::Kicked), ("000E:05F6", Hook::WaitFamily), ("000E:0572", Hook::WaitFamily),
            ("000E:04F5", Hook::WaitFamily), ("000E:045D", Hook::WaitFamily), ("0791:798D", Hook::Candidate(Card::Booking)),
            ("0791:7B77", Hook::Candidate(Card::SendingOff)), ("0791:7D56", Hook::Candidate(Card::Injury)),
        ] {
            self.hooks.insert(lin(address), hook);
        }
        let ds = u32::from(self.ds()) * 16;
        self.watches = vec![
            (ds + u32::from(RING_NEWEST), 2, Watch::Line),
            (ds + u32::from(SCORE), 2, Watch::Score),
            (ds + u32::from(STATS) + 7, 3, Watch::Cards(0)),
            (ds + u32::from(STATS) + 17, 3, Watch::Cards(1)),
            (ds + u32::from(MINUTE), 2, Watch::Minute),
            (ds + u32::from(screens::SUBS_LEFT), 2, Watch::SubsLeft),
        ];
        Ok(())
    }

    // -- reading and writing as the kit does (never a port's) ------------------------------------------
    fn read(&self, linear: u32, n: usize) -> Result<&[u8], String> {
        let a = linear as usize;
        self.memory.get(a..a.wrapping_add(n)).ok_or_else(|| format!("plain-memory read/write outside mapped range: {linear}+{n}"))
    }
    fn put(&mut self, linear: u32, data: &[u8]) -> Result<(), String> {
        let a = linear as usize;
        let range = self.memory.get_mut(a..a + data.len()).ok_or_else(|| format!("plain-memory read/write outside mapped range: {linear}+{}", data.len()))?;
        range.copy_from_slice(data);
        Ok(())
    }
    fn byte(&self, linear: u32) -> Result<u8, String> {
        Ok(self.read(linear, 1)?[0])
    }
    fn word_at(&self, linear: u32) -> Result<u16, String> {
        let b = self.read(linear, 2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    /// The linear address of the game's data segment (for a host that reads what it draws from `memory`, T77).
    /// `Match.over`: the original has returned and the result is made.
    pub fn over(&self) -> bool {
        self.st.over
    }

    pub fn data_linear(&self) -> usize {
        usize::from(self.ds()) * 16
    }
    fn rd(&self, off: u16, n: usize) -> Result<u32, String> {
        let b = self.read(u32::from(self.ds()) * 16 + u32::from(off), n)?;
        Ok(b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)))
    }
    fn far(&self, off: u16) -> Result<u32, String> {
        Ok(self.rd(off + 2, 2)? * 16 + self.rd(off, 2)?)
    }
    fn rd_far(&self, ptr: u16, off: u32, n: usize) -> Result<u32, String> {
        let b = self.read(self.far(ptr)? + off, n)?;
        Ok(b.iter().rev().fold(0, |v, &x| v << 8 | u32::from(x)))
    }
    fn declare(&mut self, what: &str, linear: u32, raw: &[u8]) -> Result<(), String> {
        let old = self.read(linear, raw.len())?.to_vec();
        if old != raw {
            self.put(linear, raw)?;
            let hex = |b: &[u8]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
            self.inputs.push(json!({"what": what, "linear": linear, "old": hex(&old), "new": hex(raw)}));
        }
        Ok(())
    }
    fn lin(&self, address: &str) -> u32 {
        let (seg, off) = address.split_once(':').expect("SSSS:OOOO");
        u32::from(self.seg(u16::from_str_radix(seg, 16).unwrap())) * 16 + u32::from_str_radix(off, 16).unwrap()
    }
    fn where_(&self, seg: u16, off: u16) -> String {
        format!("{:04X}:{:04X}", seg.wrapping_sub(self.load), off)
    }
    pub fn pc(&self) -> u32 {
        self.pc_override.unwrap_or((self.regs[CS] & 0xFFFF) * 16 + (self.regs[EIP] & 0xFFFF))
    }
    fn sreg(&self, k: usize) -> u32 {
        self.regs[k] & 0xFFFF
    }
    fn set16(&mut self, k: usize, v: u16) {
        self.regs[k] = (self.regs[k] & !0xFFFF) | u32::from(v);
    }
    fn stack_word(&self, offset: i32) -> Result<u16, String> {
        self.word_at(self.sreg(SS) * 16 + (self.sreg(ESP).wrapping_add(offset as u32) & 0xFFFF))
    }
    fn frame_word(&self, bp: u32, offset: i32) -> Result<u16, String> {
        self.word_at(self.sreg(SS) * 16 + (bp.wrapping_add(offset as u32) & 0xFFFF))
    }

    // -- records ---------------------------------------------------------------------------------------
    fn country(&self, c: u16) -> Result<u32, String> {
        Ok(self.far(COUNTRIES_PTR)? + COUNTRY_SIZE as u32 * u32::from(c))
    }
    fn manager_byte(&self, c: u16) -> Result<u8, String> {
        self.byte(self.country(c)? + MANAGER as u32)
    }
    fn squad(&self, c: u16) -> Result<Vec<u16>, String> {
        let raw = self.read(self.country(c)?, 40)?;
        Ok((0..20).map(|i| u16::from_le_bytes([raw[2 * i], raw[2 * i + 1]])).collect())
    }
    fn player(&self, player: u16, field: usize) -> Result<u8, String> {
        self.byte(self.far(PLAYERS_PTR)? + PLAYER_SIZE as u32 * u32::from(player) + field as u32)
    }
    fn tactics(&self) -> Result<u8, String> {
        self.byte(self.country(self.managed)? + TACTICS as u32)
    }
    fn available(&self, w: u16) -> Result<bool, String> {
        let e = self.player(w, PLAYER_ENERGY)?;
        Ok(0 < e && e < 0x80 && self.player(w, STATUS)? & (SUSPENDED | SENT_OFF | SUBSTITUTED_OFF) == 0)
    }
    /// {player: [team, confidence, energy, status]} of the two squads.
    fn players_now(&self) -> Result<Vec<(u16, [u16; 4])>, String> {
        let mut out: Vec<(u16, [u16; 4])> = vec![];
        for (team, c) in [self.opts.first, self.opts.second].into_iter().enumerate() {
            for w in self.squad(c)? {
                if w != 0 {
                    let row = [team as u16, u16::from(self.player(w, CONFIDENCE)?), u16::from(self.player(w, PLAYER_ENERGY)?), u16::from(self.player(w, STATUS)?)];
                    match out.iter_mut().find(|(q, _)| *q == w) {
                        Some(found) => found.1 = row,
                        None => out.push((w, row)),
                    }
                }
            }
        }
        Ok(out)
    }
    fn name(&self, player: u16) -> Result<String, String> {
        if player == 0 {
            return Ok(String::new());
        }
        let raw = self.read(self.far(NAMES_PTR)? + NAME_LEN as u32 * u32::from(player), NAME_LEN)?;
        let n = usize::from(raw[0]).min(NAME_LEN - 1);
        Ok(cp437(&raw[1..1 + n]))
    }
    fn templates(&mut self) -> Result<(), String> {
        if self.templates.is_none() {
            let mut out = vec![];
            for t in 0..N_TEMPLATES {
                let raw = self.read(u32::from(self.ds()) * 16 + TEMPLATES + TEMPLATE_STRIDE as u32 * t, TEMPLATE_STRIDE)?;
                let n = usize::from(raw[0]).min(TEMPLATE_STRIDE - 1);
                out.push(cp437(&raw[1..1 + n]));
            }
            self.templates = Some(out);
        }
        Ok(())
    }

    fn make_managed(&mut self, managed: u16, o: &Options) -> Result<(), String> {
        let other = if managed == o.first { o.second } else { o.first };
        let mgr = self.far(MANAGERS_PTR)? + 3 * 0x81;
        let old = u16::from(self.byte(mgr)?);
        if old != managed {
            if (1..=128).contains(&old) && self.manager_byte(old)? == 0x81 {
                let at = self.country(old)? + MANAGER as u32;
                self.declare(&format!("release country {old} from manager 1 (+0x2E := {old}, as 000E:01FA)"), at, &[old as u8])?;
            }
            self.declare(&format!("manager 1's country := {managed}"), mgr, &[managed as u8])?;
        }
        let at = self.country(managed)? + MANAGER as u32;
        self.declare(&format!("country {managed} managed by manager 1 (+0x2E := 0x81)"), at, &[0x81])?;
        let _ = other;
        for c in [o.first, o.second] {
            if c != managed && self.manager_byte(c)? > 0x80 {
                return Err(format!("country {c} is another human manager's: two managed sides are not supported"));
            }
        }
        Ok(())
    }

    fn write_fixture(&mut self, index: u16) -> Result<(), String> {
        let count = self.rd_far(GAME_PTR, 0x28, 2)? as u16;
        if !(1..=count).contains(&index) {
            return Err(format!("fixture index {index} outside the calendar 1..{count}"));
        }
        let (first, second, kind) = (self.opts.first, self.opts.second, self.opts.kind);
        let mut rec = vec![0xFE, 0, kind, 0];
        rec.extend_from_slice(&first.to_le_bytes());
        rec.extend_from_slice(&second.to_le_bytes());
        let base = self.far(FIXTURES_PTR)? + FIXTURE_SIZE as u32 * u32::from(index - 1);
        if !self.opts.tail {
            let old = self.read(base, 4)?.to_vec();
            rec[1] = old[1];
            rec[3] = old[3];
        }
        self.declare(&format!("fixture {index} := {first} v {second}, kind {kind}"), base, &rec)?;
        let at = self.far(GAME_PTR)? + 0x26;
        self.declare("fixture index [A923]+0x26 (route_fixture's; the set-up seeds from it, 0791:2648)", at, &index.to_le_bytes())?;
        self.fixture_ptr = (self.rd(FIXTURES_PTR + 2, 2)? as u16, self.rd(FIXTURES_PTR, 2)? + FIXTURE_SIZE as u32 * u32::from(index - 1));
        Ok(())
    }

    /// `Match._call`: BP, then `Machine.far_call`.
    fn call(&mut self, (target, return_to): (&str, &str)) -> Result<(), String> {
        let (seg, off) = self.fixture_ptr;
        self.set16(EBP, ENTRY_BP);
        let ss = self.seg(SS_PARAGRAPH);
        let (rseg, roff) = return_to.split_once(':').expect("SSSS:OOOO");
        let words = [u16::from_str_radix(roff, 16).unwrap(), self.seg(u16::from_str_radix(rseg, 16).unwrap()), off as u16, seg]; // reversed(args)
        for (i, w) in words.iter().enumerate() {
            self.put(u32::from(ss) * 16 + u32::from(ENTRY_SP.wrapping_add(2 * i as u16)), &w.to_le_bytes())?;
        }
        let (tseg, toff) = target.split_once(':').expect("SSSS:OOOO");
        let ds = self.ds();
        self.set16(SS, ss);
        self.set16(ESP, ENTRY_SP);
        self.set16(DS, ds);
        self.set16(ES, ds);
        let cs = self.seg(u16::from_str_radix(tseg, 16).unwrap());
        self.set16(CS, cs);
        self.regs[EIP] = u32::from_str_radix(toff, 16).unwrap();
        self.st.fresh = true;
        Ok(())
    }

    // -- events ------------------------------------------------------------------------------------------
    /// The guest's minute and score now; inside the quick engine the score is the committed one it saved.
    fn stamp(&self) -> Result<[u16; 3], String> {
        let minute = self.rd(MINUTE, 2)? as u16;
        Ok(match self.st.quick {
            Some([a, b]) => [minute, a, b],
            None => [minute, self.rd(SCORE, 1)? as u16, self.rd(SCORE + 1, 1)? as u16],
        })
    }
    fn emit_at(&mut self, kind: &'static str, minute: u16, score: [u16; 2], data: Value) {
        self.st.minute = minute;
        self.st.score = score;
        self.queue.push_back(Event { kind, minute, score, data });
    }
    fn emit(&mut self, kind: &'static str, data: Value) -> Result<(), String> {
        let [minute, a, b] = self.stamp()?;
        self.emit_at(kind, minute, [a, b], data);
        Ok(())
    }
    fn period(&self, mut entry: Map<String, Value>) -> Value {
        if self.st.extra_time && !self.st.shootout {
            entry.insert("extra_time".into(), json!(true));
        }
        Value::Object(entry)
    }

    /// `Match._flush`: the writes recorded since the last flush, as events, in the order the game made them.
    fn flush(&mut self) -> Result<(), String> {
        if self.st.squads.is_none() {
            self.st.squads = Some([self.squad(self.opts.first)?, self.squad(self.opts.second)?]);
        }
        self.templates()?;
        let mut rows: [VecDeque<(u16, u8)>; 2] = Default::default();
        let mut swaps: [VecDeque<(u16, u16)>; 2] = Default::default();
        for team in 0..2 {
            let mut seen = vec![];
            for k in 1..12u32 {
                let a = u32::from(self.ds()) * 16 + u32::from(SCORERS) + SCORERS_SIDE * team as u32 + 3 * k;
                let w = self.word_at(a)?;
                if w != 0 {
                    seen.push((w, self.byte(a + 2)?));
                }
            }
            let known = self.st.scorers[team].len();
            rows[team] = seen.iter().skip(known).copied().collect();
            self.st.scorers[team] = seen;
            let now = self.squad([self.opts.first, self.opts.second][team])?;
            let before = &self.st.squads.as_ref().expect("set above")[team];
            let off = before[..11].iter().filter(|w| !now[..11].contains(w));
            let on = now[..11].iter().filter(|w| !before[..11].contains(w));
            swaps[team] = off.zip(on).map(|(&a, &b)| (a, b)).collect();
            self.st.squads.as_mut().expect("set above")[team] = now;
        }
        for item in std::mem::take(&mut self.st.pending) {
            match item {
                Pending::Line([minute, a, b], n) => {
                    let at = u32::from(self.ds()) * 16 + u32::from(RING) + RING_REC * u32::from(n);
                    let r = self.read(at, RING_REC as usize)?.to_vec();
                    let (p1, p2) = (u16::from_le_bytes([r[1], r[2]]), u16::from_le_bytes([r[3], r[4]]));
                    let t = self.templates.as_ref().expect("read above").get(usize::from(r[0])).cloned().unwrap_or_else(|| format!("<template {}>", r[0]));
                    let text = join_words(&t.replace('\x01', &format!(" {} ", self.name(p1)?)).replace('\x02', &format!(" {} ", self.name(p2)?)));
                    self.st.commentary.push(json!({"minute": minute, "template": r[0], "players": [p1, p2], "team": r[5], "text": text}));
                    self.emit_at("commentary", minute, [a, b], json!({"text": text, "template": r[0], "team": r[5], "players": [p1, p2]}));
                }
                Pending::Minute([minute, a, b]) => self.emit_at("minute", minute, [a, b], json!({})),
                Pending::ExtraTime([minute, a, b]) => {
                    self.st.extra_time = true;
                    self.st.score_90 = Some([a, b]);
                    self.emit_at("extra_time", minute, [a, b], json!({}));
                }
                Pending::Kick([minute, a, b]) => self.emit_kick(minute, [a, b])?,
                Pending::Goal([minute, a, b], team, taken_back) => {
                    let row = if !taken_back { rows[team].pop_front() } else { None };
                    let (w, mb) = row.map_or((0, None), |(w, m)| (w, Some(m)));
                    let goal = json!({"team": team, "country": ([self.opts.first, self.opts.second][team]), "player": w, "name": self.name(w)?});
                    if !taken_back {
                        let mut entry = goal.as_object().expect("an object").clone();
                        entry.insert("minute".into(), json!(minute));
                        entry.insert("minute_byte".into(), json!(mb));
                        let entry = self.period(entry);
                        self.st.goals.push(entry);
                    }
                    self.emit_at("goal", minute, [a, b], goal);
                }
                Pending::Disallowed([minute, a, b], team) => {
                    let goal = json!({"team": team, "country": ([self.opts.first, self.opts.second][team]), "player": 0, "name": ""});
                    let mut entry = goal.as_object().expect("an object").clone();
                    entry.insert("minute".into(), json!(minute));
                    entry.insert("minute_byte".into(), Value::Null);
                    let entry = self.period(entry);
                    self.st.goals_disallowed.push(entry);
                    self.emit_at("goal_disallowed", minute, [a, b], goal);
                }
                Pending::Substitution([minute, a, b], team) => {
                    let (off, on) = swaps[team].pop_front().unwrap_or((0, 0));
                    let sub = json!({"team": team, "off": off, "on": on, "off_name": self.name(off)?, "on_name": self.name(on)?});
                    let mut entry = sub.as_object().expect("an object").clone();
                    entry.insert("minute".into(), json!(minute));
                    let entry = self.period(entry);
                    self.st.substitutions.push(entry);
                    self.emit_at("substitution", minute, [a, b], sub);
                }
                Pending::Card([minute, a, b], kind, team, w) => {
                    let card = json!({"team": team, "player": w, "name": self.name(w)?});
                    let mut entry = card.as_object().expect("an object").clone();
                    entry.insert("minute".into(), json!(minute));
                    let entry = self.period(entry);
                    match kind {
                        Card::Booking => self.st.bookings.push(entry),
                        Card::SendingOff => self.st.sendings_off.push(entry),
                        Card::Injury => self.st.injuries.push((team, w, entry)),
                    }
                    self.emit_at(kind.event(), minute, [a, b], card);
                }
            }
        }
        for team in 0..2 {
            if !rows[team].is_empty() || !swaps[team].is_empty() {
                if !swaps[team].is_empty() && rows[team].is_empty() && self.st.menu_context.as_deref() == Some("pre_match")
                    && self.side == Some(team as u8)
                {
                    continue;
                }
                return Err(format!("team {team}: scorer rows or eleven changes without the score or substitutions-left write that makes them events"));
            }
        }
        self.st.candidates = Default::default();
        Ok(())
    }

    // -- watched writes ------------------------------------------------------------------------------------
    fn declared(&self, what: &str, writers: &[&str]) -> Result<(), String> {
        let pc = self.pc();
        if !writers.iter().any(|a| self.lin(a) == pc) {
            return Err(self.fail(&format!("a write of {what} at {pc:05X}, not from {}: the kit does not declare it", writers.join(", "))));
        }
        Ok(())
    }

    fn watched(&mut self, watch: Watch, old: &[u8], new: &[u8]) -> Result<(), String> {
        match watch {
            Watch::Line => {
                let n = u16::from_le_bytes([new[0], new[1]]);
                if n != 0 && n != u16::from_le_bytes([old[0], old[1]]) {
                    self.declared("the commentary ring counter DS:80EE", &["214B:1CBC", "214B:1CF8"])?;
                    let stamp = self.stamp()?;
                    self.st.pending.push(Pending::Line(stamp, n));
                }
            }
            Watch::Score => self.on_score(old, new)?,
            Watch::Cards(team) => {
                if !self.st.live {
                    return Ok(());
                }
                for (k, kind) in CARDS.into_iter().enumerate() {
                    if new[k] != old[k] {
                        self.declared(&format!("team {team}'s {} count", kind.event()), &[kind.writer()])?;
                    }
                    for _ in 0..new[k].saturating_sub(old[k]) {
                        let who = self.st.candidates[k].last().copied().unwrap_or(0);
                        let stamp = self.stamp()?;
                        self.st.pending.push(Pending::Card(stamp, kind, team, who));
                    }
                }
            }
            Watch::Minute => {
                if self.st.live && new != old {
                    let minute = u16::from_le_bytes([new[0], new[1]]);
                    let [_, a, b] = self.stamp()?;
                    if self.pc() == self.lin(EXTRA_TIME_CLOCK) {
                        self.st.pending.push(Pending::ExtraTime([minute, a, b]));
                        return Ok(());
                    }
                    self.declared("the minute DS:831F", &["0791:9762"])?;
                    self.st.pending.push(Pending::Minute([minute, a, b]));
                }
            }
            Watch::SubsLeft => {
                if !self.st.live {
                    return Ok(());
                }
                for t in 0..2 {
                    if new[t] != old[t] {
                        self.declared(&format!("team {t}'s substitutions left"), &["0791:C7DC"])?;
                    }
                    if new[t] < old[t] {
                        let stamp = self.stamp()?;
                        self.st.pending.push(Pending::Substitution(stamp, t));
                    }
                }
            }
        }
        Ok(())
    }

    fn on_score(&mut self, old: &[u8], new: &[u8]) -> Result<(), String> {
        if !self.st.live {
            return Ok(());
        }
        let (pc, minute) = (self.pc(), self.rd(MINUTE, 2)? as u16);
        if pc == self.lin(QUICK_CLEAR) {
            if self.st.quick.is_some() {
                return Err(self.fail("the quick engine cleared the score twice without its commit (0791:D77B, DA58)"));
            }
            self.st.quick = Some([u16::from(old[0]), u16::from(old[1])]);
            return Ok(());
        }
        if let Some(saved) = self.st.quick {
            if QUICK_SCRATCH.iter().any(|a| self.lin(a) == pc) {
                return Ok(());
            }
            if pc != self.lin(QUICK_COMMIT) {
                return Err(self.fail(&format!("a score write at {pc:05X} inside the quick engine, not one of its own")));
            }
            self.st.quick = None;
            for t in 0..2 {
                if u16::from(new[t]) < saved[t] {
                    return Err(self.fail(&format!("the quick engine's commit lowered team {t}'s score")));
                }
                for _ in 0..u16::from(new[t]) - saved[t] {
                    self.st.pending.push(Pending::Goal([minute, u16::from(new[0]), u16::from(new[1])], t, false));
                }
            }
            return Ok(());
        }
        let now = [minute, u16::from(new[0]), u16::from(new[1])];
        for t in 0..2 {
            let d = new[t].wrapping_sub(old[t]);
            if d == 0 {
                continue;
            }
            if self.st.shootout {
                let ok = d == 1 && pc == self.lin(GOAL_WRITE) && self.st.kick.as_ref().is_some_and(|k| usize::from(k.team) == t && !k.scored);
                if !ok {
                    return Err(self.fail(&format!("a score write at {pc:05X} in the shoot-out that is not the kicking side's one goal")));
                }
                self.st.kick.as_mut().expect("checked").scored = true;
                self.st.pending.push(Pending::Kick(now));
            } else if d == 1 && pc == self.lin(GOAL_WRITE) {
                self.st.pending.push(Pending::Goal(now, t, false));
            } else if d == 0xFF && pc == self.lin(CANCEL_WRITE) {
                let taken = self.st.pending.iter_mut().rev().find(|p| matches!(p, Pending::Goal(_, team, false) if *team == t));
                match taken {
                    Some(Pending::Goal(_, _, back)) => *back = true,
                    _ => return Err(self.fail(&format!("the original took back a goal of team {t} the kit did not see written (0791:68B3)"))),
                }
                self.st.pending.push(Pending::Disallowed(now, t));
            } else {
                return Err(self.fail(&format!("a score write at {pc:05X} in play the kit does not declare")));
            }
        }
        Ok(())
    }

    fn fail(&self, message: &str) -> String {
        format!("{message}\n{}", self.screen_text())
    }

    fn screen_raw(&self) -> Result<Vec<u8>, String> {
        Ok(self.read(self.far(SCREEN_PTR)?, 4000)?.to_vec())
    }

    pub fn screen_text(&self) -> String {
        let Ok(raw) = self.screen_raw() else { return String::new() };
        raw.chunks(160).take(25).map(|row| cp437(&row.iter().step_by(2).copied().collect::<Vec<_>>()).trim_end().to_string()).collect::<Vec<_>>().join("\n")
    }

    // -- hooks ----------------------------------------------------------------------------------------------
    fn run_hook(&mut self, hook: Hook, replay: bool) -> Result<(), String> {
        match hook {
            Hook::KeyPressed => Ok(()), // the ports implement the same key service
            Hook::ReadKey => self.on_readkey(),
            Hook::TeamMenu => self.on_team_menu(replay),
            Hook::Notice => self.on_notice(),
            Hook::Prompt => self.on_prompt(replay),
            Hook::Wait => self.on_wait(replay),
            Hook::TakerAccepted => self.on_taker_accepted(replay),
            Hook::NameEntry => self.on_name_entry(replay),
            Hook::NameReturn => self.on_name_return(replay),
            Hook::PreSwap | Hook::PrePositionEntry | Hook::PrePosition | Hook::PreOwnEntry | Hook::PreOwn | Hook::PreMarkEntry
            | Hook::PreMarkReturn => self.on_pre_match(hook, replay),
            Hook::Tick => self.on_tick(replay),
            Hook::Play => self.on_play(replay),
            Hook::Played => {
                if !replay {
                    self.st.full_time = true;
                    self.st.live = false;
                }
                Ok(())
            }
            Hook::Message => self.on_message(replay),
            Hook::Shootout => self.on_shootout(replay),
            Hook::Kick => self.on_kick(replay),
            Hook::Kicked => self.on_kicked(replay),
            Hook::WaitFamily => Err(self.fail("a 000E wait was reached: it is menu code")),
            Hook::Candidate(kind) => {
                if !replay {
                    let pitch = u32::from(self.stack_word(6)?) * 16 + u32::from(self.stack_word(4)?);
                    let who = self.word_at(pitch + 0xD)?;
                    self.st.candidates[kind as usize].push(who);
                }
                Ok(())
            }
        }
    }

    fn on_readkey(&mut self) -> Result<(), String> {
        let site = self.where_(self.stack_word(2)?, self.stack_word(0)?);
        if site == SITE_BOARD {
            self.on_board()?;
        }
        if self.rd(PUSHED_BACK, 1)? != 0 {
            return Ok(());
        }
        let Some(key) = self.key_for(&site)? else { return Ok(()) };
        self.ported_key = Some((site, key));
        Ok(())
    }

    /// `_PortKeys.key`: what the port's 214B:08DD (or 7881) reads, with 08DD's own writes.
    fn key_read(&mut self, site: &str) -> Result<Option<u8>, String> {
        if site == SITE_BOARD && self.ported_key.is_none() {
            self.on_board()?;
        }
        let ds = u32::from(self.ds()) * 16;
        let key = if self.rd(PUSHED_BACK, 1)? != 0 {
            self.put(ds + u32::from(PUSHED_BACK), &[0])?;
            self.rd(KEY, 1)? as u8
        } else {
            let key = match self.ported_key.take() {
                Some((cached, key)) => {
                    if cached != site {
                        return Err(format!("cached menu key for {cached}, read at {site}"));
                    }
                    key
                }
                None => match self.key_for(site)? {
                    Some(k) => k,
                    None => return Ok(None),
                },
            };
            self.put(ds + u32::from(KEY), &[key])?;
            key
        };
        self.put(ds + u32::from(KEY) + 1, &[key])?;
        Ok(Some(key))
    }

    fn key_waiting(&self, site: &str) -> Result<bool, String> {
        let prompt_key = |notice: Option<bool>| {
            self.st.prompt.as_ref().is_some_and(|p| notice == Some(p.notice) && p.key.is_some())
        };
        Ok(match site {
            KP_POLL => !self.st.poll_keys.is_empty(),
            KP_WAIT => {
                // inside 0791:CC2E: its caller says whose wait
                let from = match self.frame_word(self.sreg(EBP), 2)? {
                    0xCED9 => Some(false),
                    0x8042 => Some(true),
                    _ => None,
                };
                prompt_key(from)
            }
            KP_NAME => self.menu.as_ref().is_some_and(|m| !m.name_keys.is_empty()),
            KP_PROMPT => prompt_key(Some(false)),
            KP_NOTICE => prompt_key(Some(true)),
            _ => false,
        })
    }

    fn on_board(&mut self) -> Result<(), String> {
        self.flush()?;
        if self.st.full_time && self.st.board.is_none() {
            let board = self.board()?;
            self.st.board = Some(board.clone());
            self.st.recording = false;
            self.emit("full_time", board)?;
        } else if !self.st.full_time && self.st.half_time_score.is_none() {
            self.st.half_time_score = Some(self.st.score);
            self.emit("half_time", json!({}))?;
        }
        Ok(())
    }

    fn board(&self) -> Result<Value, String> {
        let stats = self.read(u32::from(self.ds()) * 16 + u32::from(STATS), 20)?.to_vec();
        let mut statistics = Map::new();
        for (k, name) in STAT_NAMES.iter().enumerate() {
            statistics.insert(name.to_string(), json!([stats[k], stats[10 + k]]));
        }
        let mut bars = vec![];
        for b in BARS {
            bars.push(json!([self.rd(b, 2)?, self.rd(b + 2, 2)?]));
        }
        Ok(json!({"statistics": statistics, "bars": bars, "man_of_the_match": self.rd(MOTM, 2)?,
                  "final_score": [self.rd(SCORE, 1)?, self.rd(SCORE + 1, 1)?], "screen_sha256": sha256_hex(&self.screen_raw()?),
                  "ticks": self.st.ticks, "seed": self.rd(SEED, 2)?}))
    }

    fn key_for(&mut self, site: &str) -> Result<Option<u8>, String> {
        match site {
            SITE_BOARD => return Ok(Some(screens::ENTER)),
            SITE_POLL => {
                if self.st.poll_keys.is_empty() {
                    return Err(self.fail("a key read at the poll with no key queued"));
                }
                return Ok(Some(self.st.poll_keys.remove(0)));
            }
            SITE_PROMPT => return self.captain_key().map(Some),
            SITE_NOTICE => {
                let key = if self.opts.substitution_control { self.st.prompt.as_ref().and_then(|p| p.key) } else { Some(screens::ENTER) };
                self.st.prompt = None;
                return Ok(key);
            }
            SITE_NAME_KEY => {
                return match self.menu.as_mut() {
                    Some(plan) => plan.name_key().map(Some),
                    None => Err(self.fail("the name editor read a key the kit did not ask for")),
                };
            }
            SITE_MESSAGE => return Ok(Some(screens::ENTER)),
            _ => {}
        }
        if site == TABLE_KEY && self.st.full_time {
            return Ok(Some(screens::ENTER));
        }
        if site == SITE_SELECT && self.st.editing_select {
            let Some(answer) = self.st.answer.clone() else {
                return self.ask_edited().map(|()| None);
            };
            self.st.editing_select = false;
            if !answer.tactics.is_empty() {
                // team tactics need the parent menu: the answer is kept for that menu
                self.st.editing_menu = true;
                return Ok(Some(screens::ESC));
            }
            self.st.answer = None;
            self.extras(&answer)?;
            let mut plan = self.plan_of(&answer);
            plan.steps = vec![screens::Screen::Select, screens::Screen::Play];
            plan.in_screen = Some(screens::Screen::Select);
            self.menu = Some(plan);
        }
        if site == SITE_SELECT && self.menu.is_some() {
            let mut plan = self.menu.take().expect("checked");
            let side = self.side.expect("a menu plan is a managed side's");
            let squad = self.squad(self.managed)?;
            let base = self.far(PLAYERS_PTR)?;
            let (cursor, allowed, request, subs_left) = (self.rd(screens::SELECT_CURSOR, 2)? as u16, self.rd(screens::SUBS_ALLOWED, 1)? as u16,
                                                         self.rd(screens::SUBS_REQUEST, 1)? as u16, self.rd(screens::SUBS_LEFT + u16::from(side), 1)? as u16);
            // the players as they are: what a promotion writes is the squad and pool words, not these records
            let players = self.memory[(base as usize).min(self.memory.len())..].iter().take(PLAYER_SIZE * N_PLAYERS).copied().collect::<Vec<u8>>();
            let position = |p: u16| players.get(PLAYER_SIZE * usize::from(p) + PLAYER_POSITION).copied().unwrap_or(0);
            // before kick-off the plan drives the pool pane too: its scroll (+0x52) and cursor (+0x5E) words of the current manager
            let (pool, pool_scroll, pool_cursor) = if plan.pre.is_some() {
                let manager = self.far(GAME_PTR)?;
                let at = manager + 2 * u32::from(self.byte(manager + 1)?);
                (self.pool()?, self.word_at(at + 0x52)?, self.word_at(at + 0x5E)?)
            } else {
                (vec![], 0, 0)
            };
            let club_position = |p: u16| players.get(PLAYER_SIZE * usize::from(p) + 7).copied().unwrap_or(0);
            let extended = self.st.national_roster.is_some();
            let mut ensure = |wanted: u16, protected: &[u16]| self.ensure_selected(wanted, protected);
            let key = plan.select_key(&mut SelectState { cursor, squad, allowed, request, subs_left, position: &position, pool, pool_scroll,
                                                         pool_cursor, club_position: &club_position,
                                                         ensure: if extended { Some(&mut ensure) } else { None } });
            let edit_done = plan.edit_only && key == Ok(screens::ESC);
            self.menu = Some(plan);
            if edit_done {
                // SELECT TEAM stays open between edits: leaving and entering it again would run the original's housekeeping again
                self.close_plan()?;
                self.menu = None;
                self.st.editing_select = true;
                return self.ask_edited().map(|()| None);
            }
            return key.map(Some);
        }
        if site == SITE_MENU {
            let bp = self.sreg(EBP); // 214B:1560's frame (its far return above it)
            let caller = self.where_(self.frame_word(bp, 4)?, self.frame_word(bp, 2)?);
            if caller == "0791:EE9F" {
                let item = self.frame_word(u32::from(self.frame_word(bp, 0)?), screens::MENU_ITEM_BP)?;
                return self.team_menu_key(item);
            }
            if caller == "1771:1A24" && self.menu.is_some() {
                let table = self.read(u32::from(self.ds()) * 16 + u32::from(screens::TACTICS_ELEMENT_OF_ROW), 9)?.to_vec();
                let (row, byte) = (self.rd(screens::TACTICS_ROW, 2)? as u16, self.tactics()?);
                return self.menu.as_mut().expect("checked").tactics_key(row, &table, byte).map(Some);
            }
            if caller == "0791:9D67" {
                let order_bp = u32::from(self.frame_word(bp, 0)?);
                return self.order_key(order_bp);
            }
            if ["1771:9022", "1771:91BE"].contains(&caller.as_str()) && self.st.full_time {
                return Ok(Some(screens::ENTER));
            }
            if caller == "1771:4C0A" && self.menu.is_some() {
                let plan = self.menu.as_ref().expect("checked");
                let player = plan.jobs[plan.job].player();
                let side = self.side.expect("a menu plan is a managed side's");
                let squad = self.squad(self.managed)?;
                let marking = match squad.iter().position(|&w| w == player) {
                    Some(i) => self.rd(screens::MARKING - 2 + 0x28 * u16::from(side) + 2 * (i as u16 + 1), 2)? as u16,
                    None => 0,
                };
                let row = self.rd(screens::OWN_ROW, 2)? as u16;
                let own_set = self.player(player, OWN_TACTICS)?;
                let can_mark = self.frame_word(bp, 6)? & 0xFF == 5;
                let status = self.player(player, STATUS)?;
                self.menu.as_mut().expect("checked").mark_status = status;
                return self.menu.as_mut().expect("checked").own_key(row, own_set, marking, can_mark).map(Some);
            }
            return Err(self.fail(&format!("an undeclared menu read (214B:1560 called from {caller})")));
        }
        Err(self.fail(&format!("an undeclared key read at {site}")))
    }

    // -- the team menu and the decisions ------------------------------------------------------------------
    fn on_team_menu(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        let ret = self.where_(self.sreg(CS) as u16, self.stack_word(0)?);
        let context = match ret.as_str() {
            "0791:F20A" => "pre_match".to_string(),
            "0791:F331" => "post_match".to_string(),
            "0791:9AE3" => "half_time".to_string(),
            "0791:8103" => "substitution".to_string(),
            "0791:945B" => "pause".to_string(),
            "0791:9B42" | "0791:9B70" => "extra_time".to_string(),
            _ => format!("other:{ret}"),
        };
        self.st.menu_context = Some(context);
        self.st.menu_half = if ret == "0791:9B70" { 2 } else { 1 };
        self.menu = None;
        Ok(())
    }

    fn plain_plan(side: u8) -> MenuPlan {
        MenuPlan::new(side, &[], &[], &[], &[], &vec![], &[])
    }

    fn plan_of(&self, a: &Answer) -> MenuPlan {
        let side = self.side.expect("a decision is a managed side's");
        let mut plan = if self.st.menu_context.as_deref() == Some("pre_match") && self.opts.pre_match_edits {
            MenuPlan::before_kick_off(side, &a.tactics, &a.substitutions, &a.positions, &a.marking, &a.own, &a.names)
        } else {
            MenuPlan::new(side, &a.tactics, &a.substitutions, &a.positions, &a.marking, &a.own, &a.names)
        };
        if let Some(goal) = a.request {
            plan.request(goal);
        }
        plan.edit_only = a.edit_only;
        plan.require_protected_mark = a.edit_only && self.st.menu_context.as_deref() == Some("pause");
        plan
    }

    // -- what the plan before kick-off watches ------------------------------------------------------------
    /// The original's own routines make each change the plan asked for; their entries and returns are read, never written.
    fn on_pre_match(&mut self, hook: Hook, replay: bool) -> Result<(), String> {
        if replay || self.st.menu_context.as_deref() != Some("pre_match") || !self.menu.as_ref().is_some_and(|m| m.pre.is_some()) {
            return Ok(());
        }
        let mut plan = self.menu.take().expect("checked");
        let pending = plan.pending_swap();
        let seen = self.watch_pre_match(hook, &mut plan);
        self.menu = Some(plan);
        seen?;
        if matches!(hook, Hook::PreSwap) {
            self.recruit(pending)?;
        }
        Ok(())
    }

    fn watch_pre_match(&mut self, hook: Hook, plan: &mut MenuPlan) -> Result<(), String> {
        let seen = match hook {
            // DF29: the word swap has returned, its sort has not run
            Hook::PreSwap => plan.observe_swap(&self.squad(self.managed)?, &self.pool()?),
            // 4952's far entry: the player at SP+4
            Hook::PrePositionEntry => plan.observe_position_entry(self.stack_word(4)?, self.rd(KEY, 1)? as u8),
            // after the call the discarded player is still at SP-2
            Hook::PrePosition => {
                let player = self.stack_word(-2)?;
                plan.observe_position(player, self.player(player, PLAYER_POSITION)?, self.rd(KEY, 1)? as u8)
            }
            // 4B61's far arguments: the pane at SP+4, the player at SP+6
            Hook::PreOwnEntry => {
                let player = self.stack_word(6)?;
                plan.observe_own_entry(player, (self.stack_word(4)? & 0xFF) as u8, self.rd(KEY, 1)? as u8, self.player(player, OWN_TACTICS)?)
            }
            Hook::PreOwn => {
                let player = self.stack_word(-2)?;
                let country = self.player(player, 0)?;
                let default = self.byte(self.country(u16::from(country))? + TACTICS as u32)?;
                let (pane, own, key) = ((self.stack_word(-4)? & 0xFF) as u8, self.player(player, OWN_TACTICS)?, self.rd(KEY, 1)? as u8);
                plan.observe_own(player, pane, own, key, default).and_then(|()| {
                    let squad = self.squad(self.managed)?;
                    let side = u16::from(self.side.expect("a plan is a managed side's"));
                    let word = match squad.iter().position(|&w| w == player) {
                        Some(i) => self.rd(screens::MARKING - 2 + 0x28 * side + 2 * (i as u16 + 1), 2)? as u16,
                        None => 0,
                    };
                    plan.observe_mark_visit(player, self.player(player, PLAYER_STATUS)?, word)
                })
            }
            // 49B8's near entry: the parent's BP at SP+2; its return: BP restored
            Hook::PreMarkEntry | Hook::PreMarkReturn => {
                let entry = matches!(hook, Hook::PreMarkEntry);
                let bp = if entry { u32::from(self.stack_word(2)?) } else { self.sreg(EBP) };
                let player = self.frame_word(bp, 8)?;
                let pane = (self.frame_word(bp, 6)? & 0xFF) as u8;
                let (key, row) = (self.rd(KEY, 1)? as u8, self.rd(screens::OWN_ROW, 2)? as u16);
                if entry { plan.observe_mark_entry(player, pane, key, row) } else { plan.observe_mark_return(player, pane, key, row) }
            }
            _ => unreachable!("not a watch point before kick-off"),
        };
        seen.map_err(|e| self.fail(&e))
    }

    // -- the name editor ----------------------------------------------------------------------------------
    /// 1771:4859's first instruction, from E44F's F2 case: the column at SP+4, the row at SP+6, the player at SP+8.
    fn on_name_entry(&mut self, replay: bool) -> Result<(), String> {
        if replay || self.menu.is_none() {
            return Ok(());
        }
        let (player, row, column) = (self.stack_word(8)?, (self.stack_word(6)? & 0xFF) as u8, (self.stack_word(4)? & 0xFF) as u8);
        let key = self.rd(KEY, 1)? as u8;
        let seen = self.menu.as_mut().expect("checked").observe_name_entry(player, row, column, key);
        seen.map_err(|e| self.fail(&e))
    }

    /// The return from 1771:4859: its discarded player word is still below the stack pointer.
    fn on_name_return(&mut self, replay: bool) -> Result<(), String> {
        if replay || self.menu.is_none() {
            return Ok(());
        }
        let player = self.stack_word(-2)?;
        let seen = self.menu.as_mut().expect("checked").observe_name_return(player);
        seen.map_err(|e| self.fail(&e))
    }

    fn team_menu_key(&mut self, item: u16) -> Result<Option<u8>, String> {
        let context = self.st.menu_context.clone().unwrap_or_default();
        if let Some(plan) = &self.menu {
            if plan.steps == [screens::Screen::Play] && plan.in_screen.is_none() && plan.menu_reads_after_play > 0 {
                // "play" was pressed and the menu is read again: 0791:EA09 refused the eleven
                let refusal = self.st.message.clone().filter(|m| !m.is_empty()).unwrap_or_else(|| "the original refused the managed eleven".to_string());
                let before_kick_off = context == "pre_match" && self.side.is_some() && self.opts.pre_match_edits;
                if !["half_time", "pause", "extra_time", "substitution"].contains(&context.as_str()) && !before_kick_off {
                    return Err(format!("the original refuses goal2's eleven: {refusal}"));
                }
                self.st.refused = Some(refusal);
                self.st.message = None;
                self.menu = None;
            }
        }
        if self.menu.is_none() {
            let decided = matches!(context.as_str(), "half_time" | "pause" | "extra_time") || self.st.editing_menu
                || (context == "substitution" && (self.st.refused.is_some() || self.opts.substitution_control));
            let plan = match self.side {
                None => Self::plain_plan(1),
                Some(side) => {
                    if context == "pre_match" && self.opts.pre_match_edits {
                        // the menu before kick-off is a decision of a configured route entry
                        if self.st.answer.is_none() {
                            let mut data = Map::new();
                            data.insert("pre_match".into(), json!(true));
                            data.insert("refused".into(), json!(self.st.refused));
                            self.decide(&context, data)?;
                            return Ok(None);
                        }
                        let answer = self.st.answer.take().expect("checked");
                        self.st.refused = None;
                        self.extras(&answer)?;
                        self.st.editing_menu = false;
                        self.plan_of(&answer)
                    } else if context == "post_match" && self.opts.post_match_review {
                        // after the board, before the players are restored: the review, left by its explicit exit
                        if self.st.answer.is_none() {
                            let mut data = Map::new();
                            data.insert("board".into(), self.st.board.clone().unwrap_or(Value::Null));
                            self.decide(&context, data)?;
                            return Ok(None);
                        }
                        self.st.answer = None;
                        Self::plain_plan(side)
                    } else if decided {
                        if self.st.answer.is_none() {
                            let allowed = self.rd(screens::SUBS_ALLOWED, 1)? != 0;
                            let mut data = Map::new();
                            data.insert("substitutions_now".into(), json!(allowed));
                            data.insert("refused".into(), json!(self.st.refused));
                            self.decide(&context, data)?;
                            return Ok(None);
                        }
                        let answer = self.st.answer.take().expect("checked");
                        self.st.refused = None;
                        self.extras(&answer)?;
                        if self.rd(screens::SUBS_ALLOWED, 1)? == 0 && !answer.substitutions.is_empty() {
                            self.st.pending_subs = answer.substitutions.clone(); // the original makes them at the next stoppage
                        }
                        self.st.editing_menu = false;
                        self.plan_of(&answer)
                    } else if context == "substitution" {
                        let answer = self.st.notice.take().unwrap_or_default();
                        self.plan_of(&answer)
                    } else {
                        Self::plain_plan(side) // before and after the match: play
                    }
                }
            };
            self.menu = Some(plan);
        }
        let mut plan = self.menu.take().expect("set above");
        // an edit ends before Play: the submenu just left is dropped, and with nothing left the decision is asked again
        if plan.edit_only {
            if plan.in_screen.is_some() {
                plan.steps.remove(0);
                plan.in_screen = None;
            }
            if plan.steps == [screens::Screen::Play] {
                plan.closed = true;
                self.menu = Some(plan);
                self.close_plan()?;
                self.menu = None;
                self.st.editing_menu = true;
                let requested: Vec<Value> = self.st.pending_subs.iter().map(|&(a, b)| json!([a, b])).collect();
                let mut data = Map::new();
                data.insert("substitutions_now".into(), json!(self.rd(screens::SUBS_ALLOWED, 1)? != 0));
                data.insert("requested".into(), json!(requested));
                data.insert("edited".into(), json!(true));
                self.decide(&context, data)?;
                return Ok(None);
            }
        }
        let key = plan.menu_key(item)?;
        let close = plan.steps[0] == screens::Screen::Play && key == screens::ENTER && !plan.closed;
        if close {
            plan.closed = true;
        }
        self.menu = Some(plan);
        if close {
            self.close_plan()?;
        }
        Ok(Some(key))
    }

    fn extras(&mut self, a: &Answer) -> Result<(), String> {
        if let Some(speed) = a.speed {
            let now = self.rd_far(GAME_PTR, 0x3F, 1)? as u8;
            let key = if speed < now { screens::RIGHT } else { screens::LEFT };
            self.st.poll_keys.extend(std::iter::repeat(key).take(usize::from(now.abs_diff(speed))));
        }
        if a.quick {
            self.st.poll_keys.push(screens::KEY_R);
        }
        Ok(())
    }

    fn close_plan(&mut self) -> Result<(), String> {
        self.flush()?; // the substitutions this visit made come first
        let plan = self.menu.as_ref().expect("a plan is closing");
        let (done, refused, tactics, requested) = (plan.done.clone(), plan.refused.clone(), plan.tactics.clone(), plan.requested);
        self.st.pending_subs.retain(|&(a, b)| !done.contains(&screens::Job::Sub(a, b)));
        for (job, why) in refused {
            let target = match &job {
                screens::Job::Sub(_, on) => json!(on),
                screens::Job::Position(_, code) => if *code == screens::CLUB { json!("club") } else { json!(code) },
                screens::Job::Own(_, _, mark) => json!(mark),
                screens::Job::Name(_, text) => json!(text),
            };
            self.emit("refused", json!({"job": job.kind(), "player": job.player(), "target": target, "reason": why}))?;
        }
        if !tactics.is_empty() {
            let byte = self.tactics()?;
            let missed: Vec<u8> = tactics.iter().filter(|&&(e, v)| (byte >> (e - 1) & 1 != 0) != v).map(|&(e, _)| e).collect();
            let mut data = Map::new();
            data.insert("byte".into(), json!(byte));
            if !missed.is_empty() {
                data.insert("not_set".into(), json!(missed));
            }
            self.emit("tactics", Value::Object(data))?;
        }
        for job in done {
            match job {
                screens::Job::Position(p, code) => {
                    let code = if code == screens::CLUB { u16::from(self.player(p, PLAYER_POSITION)?) } else { code };
                    let name = self.name(p)?;
                    self.emit("position", json!({"player": p, "name": name, "position": code}))?;
                }
                screens::Job::Own(p, _, _) => {
                    let squad = self.squad(self.managed)?;
                    let side = self.side.expect("a plan is a managed side's");
                    let mark = match squad.iter().position(|&w| w == p) {
                        Some(i) => self.rd(screens::MARKING - 2 + 0x28 * u16::from(side) + 2 * (i as u16 + 1), 2)? as u16,
                        None => 0,
                    };
                    let data = json!({"player": p, "name": self.name(p)?, "own_set": self.player(p, OWN_TACTICS)?, "marking": mark, "marking_name": self.name(mark)?});
                    self.emit("player_tactics", data)?;
                }
                screens::Job::Name(p, _) => {
                    let initial = char::from(self.byte(self.far(INITIALS_PTR)? + u32::from(p))?);
                    let name = self.name(p)?;
                    self.emit("player_name", json!({"player": p, "initial": initial.to_string(), "name": name}))?;
                }
                screens::Job::Sub(..) => {}
            }
        }
        if requested {
            let pending: Vec<Value> = self.st.pending_subs.iter().map(|&(a, b)| json!([a, b])).collect();
            self.emit("substitution_requested", json!({"pending": pending}))?;
        }
        Ok(())
    }

    fn on_notice(&mut self) -> Result<(), String> {
        if self.opts.substitution_control {
            let Some(answer) = self.st.answer.take() else {
                let keeper = self.stack_word(4)? & 0xFF != 0;
                let mut data = Map::new();
                data.insert("keeper_unavailable".into(), json!(keeper));
                data.insert("timeout_polls".into(), json!(self.rd(0x087C + 2 * u16::from(keeper), 2)?));
                data.insert("poll_ms".into(), json!(10));
                data.insert("substitutions_now".into(), json!(self.rd(screens::SUBS_ALLOWED, 1)? != 0));
                return self.decide("substitution_opportunity", data);
            };
            // Esc or no key skips an ordinary menu; a keeper's forced menu is the guest's own branch
            let key = answer.opportunity.ok_or("a substitution offer was answered with something else")?;
            self.st.prompt = Some(Prompt { notice: true, key, role: 0, waited: false, initial: false, target: None, moves: 0 });
            return Ok(());
        }
        if self.st.answer.is_none() && self.st.notice.is_none() {
            let keeper = self.stack_word(2)? & 0xFF != 0;
            let requested: Vec<Value> = self.st.pending_subs.iter().map(|&(a, b)| json!([a, b])).collect();
            let mut data = Map::new();
            data.insert("keeper_unavailable".into(), json!(keeper));
            data.insert("requested".into(), json!(requested));
            data.insert("substitutions_now".into(), json!(true));
            return self.decide("substitution", data);
        }
        if let Some(mut answer) = self.st.answer.take() {
            let any = answer.changes();
            if !any && !self.st.pending_subs.is_empty() {
                answer.substitutions = self.st.pending_subs.clone(); // default: what was asked for
            }
            self.extras(&answer)?;
            let press = !answer.substitutions.is_empty() || any;
            self.st.notice = Some(answer);
            if press {
                self.st.prompt = Some(Prompt { notice: true, key: Some(screens::ENTER), role: 0, waited: false, initial: false, target: None, moves: 0 });
            }
        }
        Ok(())
    }

    fn decide(&mut self, context: &str, mut data: Map<String, Value>) -> Result<(), String> {
        self.flush()?;
        let side = self.side.ok_or("a decision for no managed side")?;
        let squad = self.selected_squad()?;
        if self.st.national_roster.is_some() {
            data.insert("national_squad".into(), json!(squad));
        }
        let injured: Vec<u16> = self.st.injuries.iter().filter(|(team, p, _)| *team == usize::from(side) && squad[..11].contains(p)).map(|&(_, p, _)| p).collect();
        let mut positions = vec![];
        for &w in squad.iter().filter(|&&w| w != 0) {
            positions.push(json!([w, self.player(w, PLAYER_POSITION)?]));
        }
        data.insert("context".into(), json!(context));
        data.insert("eleven".into(), json!(&squad[..11]));
        data.insert("bench".into(), json!(&squad[11..]));
        data.insert("injured".into(), json!(injured));
        data.insert("positions".into(), Value::Array(positions));
        data.insert("substitutions_left".into(), json!(self.rd(screens::SUBS_LEFT + u16::from(side), 1)?));
        data.insert("tactics".into(), json!(self.tactics()?));
        if context == "pre_match" {
            data.insert("pool".into(), json!(self.pool()?));
        }
        if self.opts.substitution_control {
            data.insert("request_substitution".into(), json!(self.rd(screens::SUBS_REQUEST, 1)? != 0));
        }
        if self.opts.live_players || context == "post_match" {
            let base = self.far(PLAYERS_PTR)?;
            let mut records = vec![];
            for &w in squad.iter().filter(|&&w| w != 0) {
                let raw = self.read(base + (PLAYER_SIZE * usize::from(w)) as u32, PLAYER_SIZE)?;
                records.push(json!([w, raw.iter().map(|b| format!("{b:02x}")).collect::<String>()]));
            }
            data.insert("player_records".into(), Value::Array(records));
            data.insert("team_context".into(), json!({"match_set_up": self.rd(0x0C1E, 1)?, "in_match_menu_used": self.rd(0x0C1F, 1)?,
                                                      "sides": [self.rd(0x9B34, 2)?, self.rd(0x9B36, 2)?]}));
        }
        if context == "extra_time" {
            data.insert("half".into(), json!(self.st.menu_half.max(1)));
        }
        self.emit("decision", Value::Object(data))?;
        self.stop = Some(Stop::Decision);
        Ok(())
    }

    /// `Match._pool`: the current manager's made pool, eighty words.
    fn pool(&self) -> Result<Vec<u16>, String> {
        let manager = u32::from(self.byte(self.far(GAME_PTR)? + 1)?);
        let base = u32::from(self.word_at(u32::from(self.ds()) * 16 + 0x6D18 + 2 * manager)?);
        let words = self.far(0xA927)?;
        (0..80).map(|i| self.word_at(words + 2 * (base + i))).collect()
    }

    /// `Match._validate_extra_players`: the roster of a squad with its extra places, or None without them.
    fn extended_roster(&self) -> Result<Option<Vec<u16>>, String> {
        let extras = &self.opts.extra_players;
        if extras.is_empty() {
            return Ok(None);
        }
        let (core, pool) = (self.squad(self.managed)?, self.pool()?);
        let distinct = |words: &[u16]| words.iter().enumerate().all(|(i, w)| *w != 0 && !words[..i].contains(w));
        if self.side.is_none() || core.len() != 20 || !distinct(&core) || pool.len() != 80 || !distinct(&pool)
            || core.iter().any(|w| pool.contains(w)) || !extras.iter().all(|w| pool.contains(w)) {
            return Err("extra_players needs the current complete managed twenty/made pool".to_string());
        }
        Ok(Some(core.iter().chain(extras).copied().collect()))
    }

    /// `Match._selected_squad`: the managed twenty, then the roster's members outside it.
    fn selected_squad(&self) -> Result<Vec<u16>, String> {
        let core = self.squad(self.managed)?;
        let Some(members) = &self.st.national_roster else { return Ok(core) };
        let extras = self.opts.extra_players.len();
        let distinct = members.iter().enumerate().all(|(i, w)| !members[..i].contains(w));
        let pool = self.pool()?;
        if !(1..=4).contains(&extras) || members.len() != 20 + extras || !distinct || !core.iter().all(|w| members.contains(w))
            || !members.iter().all(|w| core.contains(w) || pool.contains(w)) {
            return Err("extended selected roster differs from the current native twenty/pool".to_string());
        }
        Ok(core.iter().copied().chain(members.iter().copied().filter(|w| !core.contains(w))).collect())
    }

    /// `Match._ensure_selected`: a selected extra who is wanted takes a bench place by two declared words (the country's squad
    /// word and the pool's); the player he replaces stays selected.
    fn ensure_selected(&mut self, wanted: u16, protected: &[u16]) -> Result<Option<(Vec<u16>, Vec<u16>)>, String> {
        let Some(members) = self.st.national_roster.clone().filter(|m| m.contains(&wanted)) else { return Ok(None) };
        let (mut core, mut pool) = (self.squad(self.managed)?, self.pool()?);
        self.selected_squad()?;
        if !core.contains(&wanted) {
            let index = pool.iter().position(|&w| w == wanted).ok_or("selected extra is outside the current made pool")? as u32;
            let choices: Vec<usize> = (11..20).rev().filter(|&i| !protected.contains(&core[i])).collect();
            let mut slot = None;
            for &i in &choices {
                if !self.available(core[i])? {
                    slot = Some(i);
                    break;
                }
            }
            let slot = slot.or(choices.first().copied()).ok_or("no native bench slot available for selected extra")?;
            let old = core[slot];
            let country_at = self.country(self.managed)? + 2 * slot as u32;
            let manager = u32::from(self.byte(self.far(GAME_PTR)? + 1)?);
            let base = u32::from(self.word_at(u32::from(self.ds()) * 16 + 0x6D18 + 2 * manager)?);
            let pool_at = self.far(0xA927)? + 2 * (base + index);
            self.declare("extended selected bench input: native word", country_at, &wanted.to_le_bytes())?;
            self.declare("extended selected bench input: displaced word", pool_at, &old.to_le_bytes())?;
            (core, pool) = (self.squad(self.managed)?, self.pool()?);
            let selected = self.selected_squad()?;
            if selected.len() != members.len() || !selected.iter().all(|w| members.contains(w)) {
                return Err("extended bench promotion lost selected membership".to_string());
            }
        }
        Ok(Some((core, pool)))
    }

    /// A swap before kick-off that takes a pool player into the squad takes him into the roster too.
    fn recruit(&mut self, pending: Option<(u16, u16)>) -> Result<(), String> {
        let (Some(members), Some((off, on))) = (self.st.national_roster.as_mut(), pending) else { return Ok(()) };
        if members.contains(&on) {
            return Ok(());
        }
        let at = members.iter().position(|&w| w == off);
        let core = self.squad(self.managed)?;
        match at.filter(|_| core.contains(&on)) {
            Some(i) => self.st.national_roster.as_mut().expect("checked")[i] = on,
            None => return Err(self.fail("extended outside recruitment has no original pair witness")),
        }
        Ok(())
    }

    /// The decision asked again after an edit inside SELECT TEAM.
    fn ask_edited(&mut self) -> Result<(), String> {
        let context = self.st.menu_context.clone().unwrap_or_default();
        let mut data = Map::new();
        data.insert("substitutions_now".into(), json!(self.rd(screens::SUBS_ALLOWED, 1)? != 0));
        data.insert("edited".into(), json!(true));
        self.decide(&context, data)
    }

    // -- the captain prompt -------------------------------------------------------------------------------
    fn on_prompt(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        let (role, side) = ((self.stack_word(2)? & 0xFF) as u8, (self.stack_word(4)? & 0xFF) as u8);
        if role == 1 && Some(side) == self.side {
            let initial = self.st.kickoff_seed.is_none();
            self.st.prompt = Some(Prompt { notice: false, key: Some(screens::ENTER), role: 1, waited: false, initial, target: None, moves: 0 });
        } else if self.opts.set_piece && Some(side) == self.side && (2..=5).contains(&role) {
            self.st.prompt = Some(Prompt { notice: false, key: None, role, waited: false, initial: false, target: None, moves: 0 });
        }
        Ok(())
    }

    fn on_wait(&mut self, replay: bool) -> Result<(), String> {
        let taker = self.st.prompt.as_ref().is_some_and(|p| !p.notice && (2..=5).contains(&p.role) && !p.waited);
        if taker && self.stack_word(0)? == 0xCED9 {
            if self.st.answer.is_none() {
                let bp = self.sreg(EBP);
                let mut available = vec![];
                for &w in &self.squad(self.managed)?[..11] {
                    if w != 0 && self.available(w)? {
                        available.push(w);
                    }
                }
                let mut data = Map::new();
                data.insert("role".into(), json!(self.st.prompt.as_ref().expect("checked").role));
                data.insert("current".into(), json!(self.frame_word(bp, -7)?));
                data.insert("available".into(), json!(available));
                return self.decide("set_piece", data);
            }
            let answer = self.st.answer.take().expect("checked");
            let p = self.st.prompt.as_mut().expect("checked");
            p.waited = true;
            p.target = answer.taker;
            p.key = answer.taker.map(|_| screens::ENTER);
            return Ok(());
        }
        if replay || !self.st.prompt.as_ref().is_some_and(|p| !p.notice && p.role == 1 && !p.waited) || self.stack_word(0)? != 0xCED9 {
            return Ok(());
        }
        let p = self.st.prompt.as_mut().expect("checked");
        p.waited = true;
        if !p.initial {
            return Ok(());
        }
        if let Some(seed) = self.opts.seed {
            let at = u32::from(self.ds()) * 16 + u32::from(SEED);
            self.declare("main seed DS:7B62 at the captain prompt", at, &seed.to_le_bytes())?;
        }
        if let Some(delay) = self.opts.delay_byte {
            let at = self.far(GAME_PTR)? + 0x3F;
            self.declare("delay byte [A923]+0x3F at the captain prompt", at, &[delay])?;
        }
        self.st.kickoff_seed = Some(self.rd(SEED, 2)? as u16);
        self.st.recording = true;
        Ok(())
    }

    fn captain_key(&mut self) -> Result<u8, String> {
        let Some(p) = self.st.prompt.clone() else { return Err(self.fail("a key read at the captain prompt the kit did not ask for")) };
        let initial = self.st.kickoff_captain.unwrap_or(self.opts.captain);
        let want = if p.role == 1 { if p.initial { initial } else { None } } else { p.target };
        if let Some(want) = want {
            let slot = self.squad(self.managed)?.iter().position(|&w| w == want).ok_or("the wanted player is not in the squad")? as u16 + 1;
            let here = self.frame_word(self.sreg(EBP), screens::PROMPT_SLOT_BP)?;
            if here != slot {
                let moves = p.moves + 1;
                self.st.prompt.as_mut().expect("checked").moves = moves;
                if moves > screens::MAX_MOVES {
                    return Err(format!("the captain prompt's highlight does not reach slot {slot} (it reads {here})"));
                }
                return Ok(screens::step_toward(here, slot));
            }
        }
        if p.role == 1 {
            self.st.prompt = None;
        }
        Ok(screens::ENTER)
    }

    fn on_taker_accepted(&mut self, replay: bool) -> Result<(), String> {
        let Some(p) = self.st.prompt.as_ref() else { return Ok(()) };
        if !replay && !p.notice && (2..=5).contains(&p.role) {
            let role = p.role;
            self.flush()?;
            let player = self.sreg(0);
            self.emit("set_piece", json!({"role": role, "player": player, "team": self.side}))?;
            self.st.prompt = None;
        }
        Ok(())
    }

    fn on_tick(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        self.st.ticks += 1;
        self.st.notice = None; // a notice's menu comes in the same stoppage, never a tick later
        self.menu = None;
        self.flush()?;
        if self.opts.ticks {
            let subtick = self.rd(SUBTICK, 2)?;
            self.emit("tick", json!({"subtick": subtick}))?;
        }
        if !self.queue.is_empty() {
            self.stop = Some(Stop::Events);
        }
        Ok(())
    }

    fn on_play(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        self.st.live = true;
        let ds = u32::from(self.ds()) * 16;
        if self.side.is_none() {
            if let Some(seed) = self.opts.seed {
                self.declare("main seed DS:7B62 at computer fixture kickoff", ds + u32::from(SEED), &seed.to_le_bytes())?;
            }
            if let Some(delay) = self.opts.delay_byte {
                let at = self.far(GAME_PTR)? + 0x3F;
                self.declare("delay byte [A923]+0x3F at computer fixture kickoff", at, &[delay])?;
            }
            self.st.kickoff_seed = Some(self.rd(SEED, 2)? as u16);
            self.st.recording = true;
        }
        if let Some(budget) = self.opts.substitutions {
            self.declare("substitution budget DS:9B3A (team 0, team 1) after the set-up's (A605)", ds + u32::from(screens::SUBS_LEFT), &budget)?;
        }
        let b = self.read(ds + u32::from(screens::SUBS_LEFT), 2)?;
        self.st.budget = Some([b[0], b[1]]);
        Ok(())
    }

    fn on_message(&mut self, replay: bool) -> Result<(), String> {
        if replay || self.stack_word(8)? & 0xFF == 0 {
            return Ok(());
        }
        let a = u32::from(self.stack_word(6)?) * 16 + u32::from(self.stack_word(4)?);
        let n = self.byte(a)?;
        let text = join_words(&cp437(self.read(a + 1, usize::from(n))?));
        // a national squad's pool player may be refused during a tour or finals: the plan gives that swap up
        let lower = text.to_lowercase();
        let closed_squad = self.st.national_roster.is_some() && self.st.menu_context.as_deref() == Some("pre_match")
            && lower.contains("cannot alter squad") && (lower.contains("finals") || lower.contains("tour"));
        if let Some(plan) = self.menu.as_mut() {
            plan.last_message = Some(text.clone());
            if closed_squad {
                plan.reject_pool_selection(&text);
            }
        }
        self.st.message = Some(text);
        Ok(())
    }

    // -- the shoot-out ---------------------------------------------------------------------------------------
    fn on_shootout(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        self.flush()?;
        let score = [self.rd(SCORE, 1)? as u16, self.rd(SCORE + 1, 1)? as u16];
        self.st.shootout = true;
        self.st.score_120 = Some(score);
        self.emit("shootout", json!({"score_120": score}))
    }

    fn so_byte(&self, a10a_bp: u32, offset: i32) -> Result<u8, String> {
        self.byte(self.sreg(SS) * 16 + (a10a_bp.wrapping_add(offset as u32) & 0xFFFF))
    }

    fn on_kick(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        self.flush()?;
        let bp = u32::from(self.stack_word(2)?);
        let side = self.so_byte(bp, -0x1F)?;
        let index = self.so_byte(bp, -0x1E + i32::from(side))?;
        let pitch_slot = self.so_byte(bp, -0x1A + 12 * i32::from(side) + i32::from(index))?;
        let player = self.word_at(u32::from(self.ds()) * 16 + u32::from(PITCH) + PITCH_SIZE * u32::from(pitch_slot) + 0xD)?;
        let round = self.st.kicks.iter().filter(|(k, _)| k.team == side).count() + 1;
        self.st.kick = Some(Kick { team: side, player, name: self.name(player)?, scored: false, round });
        Ok(())
    }

    fn on_kicked(&mut self, replay: bool) -> Result<(), String> {
        if replay {
            return Ok(());
        }
        let scored = match &self.st.kick {
            Some(k) => k.scored,
            None => return Err(self.fail("a shoot-out kick ended that the kit did not see start (0791:A006)")),
        };
        self.flush()?; // a goal's kick is emitted here, at its write's place in the order
        if !scored {
            let [minute, a, b] = self.stamp()?;
            self.emit_kick(minute, [a, b])?;
        }
        Ok(())
    }

    fn emit_kick(&mut self, minute: u16, score: [u16; 2]) -> Result<(), String> {
        let Some(kick) = self.st.kick.take() else { return Err(self.fail("a shoot-out goal without its kick (0791:A006)")) };
        let base = self.st.score_120.ok_or("a shoot-out kick before the shoot-out")?;
        let shoot = [i32::from(score[0]) - i32::from(base[0]), i32::from(score[1]) - i32::from(base[1])];
        let data = json!({"team": kick.team, "player": kick.player, "name": kick.name, "scored": kick.scored, "round": kick.round});
        self.st.kicks.push((kick, data.clone()));
        let mut event = Map::new();
        event.insert("shootout_score".into(), json!(shoot));
        event.extend(data.as_object().expect("an object").clone());
        self.emit_at("shootout_kick", minute, score, Value::Object(event));
        Ok(())
    }

    fn order_key(&mut self, order_bp: u32) -> Result<Option<u8>, String> {
        if self.st.order.is_none() {
            if self.st.answer.is_none() {
                let mut available = vec![];
                for &w in &self.squad(self.managed)?[..11] {
                    if w != 0 && self.available(w)? {
                        available.push(w);
                    }
                }
                let mut data = Map::new();
                data.insert("takers".into(), json!(self.frame_word(order_bp, -4)?));
                data.insert("available".into(), json!(available));
                self.decide("shootout_order", data)?;
                return Ok(None);
            }
            let answer = self.st.answer.take().expect("checked");
            self.st.order = Some((answer.shootout_order.into_iter().collect(), 0));
        }
        let here = self.frame_word(order_bp, -6)?;
        let squad = self.squad(self.managed)?;
        let (want, moves) = self.st.order.as_mut().expect("set above");
        if let Some(&first) = want.front() {
            let target = squad.iter().position(|&w| w == first).ok_or("the wanted player is not in the squad")? as u16 + 1;
            if here != target {
                *moves += 1;
                if *moves > screens::MAX_MOVES {
                    return Err(format!("the shoot-out order's highlight does not reach slot {target} (it reads {here})"));
                }
                return Ok(Some(screens::step_toward(here, target)));
            }
            want.pop_front();
            *moves = 0;
        }
        Ok(Some(screens::ENTER))
    }

    // -- the result ------------------------------------------------------------------------------------------
    fn finish(&mut self) -> Result<Value, String> {
        let board = match &self.st.board {
            Some(b) => b.clone(),
            None => self.board()?,
        };
        self.menu = None;
        let (first, second) = (self.opts.first, self.opts.second);
        let motm = board["man_of_the_match"].as_u64().unwrap_or(0) as u16;
        let st = &self.st;
        let draws: Vec<String> = st.draws.iter().map(|d| format!("{} {} {:04x} {:04x}", d[0], d[1], d[2], d[3])).collect();
        let mut squads = Map::new();
        squads.insert(first.to_string(), json!(self.squad(first)?));
        squads.insert(second.to_string(), json!(self.squad(second)?));
        let injuries: Vec<Value> = st.injuries.iter().map(|x| x.2.clone()).collect();
        let fx = st.fixture_after.clone().unwrap_or_else(|| vec![0; FIXTURE_SIZE]);
        let mut result = json!({
            "first": first, "second": second, "managed": self.managed, "index": self.opts.index,
            "score": board["final_score"], "half_time_score": st.half_time_score, "goals": st.goals, "goals_disallowed": st.goals_disallowed,
            "goal_counts": [self.rd(GOAL_COUNTS, 1)?, self.rd(GOAL_COUNTS + 1, 1)?],
            "bookings": st.bookings, "sendings_off": st.sendings_off, "injuries": injuries, "substitutions": st.substitutions,
            "man_of_the_match": motm, "man_of_the_match_name": self.name(motm)?, "board": board, "commentary": st.commentary,
            "decisions": st.decisions, "inputs": self.inputs, "ticks": st.ticks, "kickoff_seed": st.kickoff_seed, "seed_after": self.rd(SEED, 2)?,
            "image_sha256": self.image_sha256, "kit": "4", "draws": st.draws.len(),
            "draws_digest": if self.opts.record_draws { json!(sha256_hex(draws.join("\n").as_bytes())) } else { Value::Null },
            "squads_after": squads, "kind": self.opts.kind, "winner": fx[3], "score_90": st.score_90, "extra_time": st.score_90.is_some(),
            "substitution_budget": st.budget, "shootout": Value::Null,
        });
        if let Some(score_120) = st.score_120 {
            let final_score = &board["final_score"];
            let pens: Vec<i64> = (0..2).map(|t| final_score[t].as_i64().unwrap_or(0) - i64::from(score_120[t])).collect();
            let kicks: Vec<Value> = st.kicks.iter().map(|k| k.1.clone()).collect();
            result["score"] = json!(score_120);
            result["shootout"] = json!({"score": pens, "kicks": kicks});
        }
        let after = self.players_now()?;
        let mut words: Vec<u16> = st.players_before.iter().chain(after.iter()).map(|x| x.0).collect();
        words.sort_unstable();
        words.dedup();
        let find = |rows: &[(u16, [u16; 4])], w: u16| rows.iter().find(|x| x.0 == w).map(|x| x.1);
        let players: Vec<Value> = words.into_iter().map(|w| {
            let (b, a) = (find(&st.players_before, w), find(&after, w));
            let team = a.or(b).expect("in one of them")[0];
            let field = |r: Option<[u16; 4]>, k: usize| r.map(|r| r[k]);
            json!({"player": w, "team": team, "confidence": [field(b, 1), field(a, 1)], "energy": [field(b, 2), field(a, 2)],
                   "status": [field(b, 3), field(a, 3)],
                   "suspended": a.is_some_and(|a| a[3] & u16::from(SUSPENDED) != 0),
                   "carried_booking": a.is_some_and(|a| a[3] & u16::from(CARRIED_BOOKING) != 0),
                   "injured": a.is_some_and(|a| a[2] == 0)})
        }).collect();
        result["players"] = Value::Array(players);
        if self.st.national_roster.is_some() {
            result["national_squad_after"] = json!(self.selected_squad()?);
        }
        self.st.over = true;
        // the oracle's `_emit("end", score=...)` binds `score` to its own parameter, then stamps over it: the event's data is empty
        self.emit("end", json!({}))?;
        Ok(result)
    }
}

impl Host for Kit {
    type Err = String;
    fn reg(&mut self, r: Reg) -> Result<u32, String> {
        let (i, mask) = slot(r);
        Ok(self.regs[i] & mask)
    }
    fn set_reg(&mut self, r: Reg, value: u32) -> Result<(), String> {
        let (i, mask) = slot(r);
        self.regs[i] = (self.regs[i] & !mask) | (value & mask);
        if i == EFLAGS {
            self.regs[i] |= 2;
        }
        Ok(())
    }
    fn u8(&mut self, linear: u32) -> Result<u8, String> {
        self.byte(linear)
    }
    fn u16(&mut self, linear: u32) -> Result<u16, String> {
        self.word_at(linear)
    }
    fn read_snapshot(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        Ok(self.read(linear, n)?.to_vec())
    }
    /// A port's write: traced, seen by the watches before it lands (with `pc()` the listing's instruction) and by the draw recorder.
    fn write(&mut self, linear: u32, data: &[u8], at: u32) -> Result<(), String> {
        self.read(linear, data.len())?;
        for (k, &b) in data.iter().enumerate() {
            self.trace = fold(self.trace, u64::from(linear + k as u32) * 256 + u64::from(b));
        }
        let end = linear + data.len() as u32;
        let mut hits = vec![];
        for &(from, size, watch) in &self.watches {
            if linear >= from.saturating_sub(3) && linear < from + size && end > from {
                hits.push((from, size, watch));
            }
        }
        let seed = u32::from(self.ds()) * 16 + u32::from(SEED);
        let draw = self.opts.record_draws && self.st.recording && (seed..=seed + 1).contains(&linear);
        if !hits.is_empty() || draw {
            let saved = self.pc_override.replace(at);
            let mut result = Ok(());
            for (from, size, watch) in hits {
                let old = self.read(from, size as usize)?.to_vec();
                let mut new = old.clone();
                for (i, &b) in data.iter().enumerate() {
                    let j = i64::from(linear) + i as i64 - i64::from(from);
                    if (0..i64::from(size)).contains(&j) {
                        new[j as usize] = b;
                    }
                }
                result = self.watched(watch, &old, &new);
                if result.is_err() {
                    break;
                }
            }
            if result.is_ok() && draw {
                let old = self.word_at(seed)?;
                let mut raw = old.to_le_bytes();
                for (i, &b) in data.iter().enumerate() {
                    let j = i64::from(linear) + i as i64 - i64::from(seed);
                    if (0..2).contains(&j) {
                        raw[j as usize] = b;
                    }
                }
                let row = [self.rd(MINUTE, 2)? as u16, self.rd(SUBTICK, 2)? as u16, old, u16::from_le_bytes(raw)];
                self.st.draws.push(row);
            }
            self.pc_override = saved;
            result?;
        }
        self.put(linear, data)
    }
    fn ss_lin(&mut self, off: u32) -> Result<u32, String> {
        Ok((self.regs[SS] & 0xFFFF) * 16 + (off & 0xFFFF))
    }
    fn ds(&self) -> u16 {
        self.load.wrapping_add(DS_PARAGRAPH as u16)
    }
    fn seg(&self, paragraph: u16) -> u16 {
        self.load.wrapping_add(paragraph)
    }
    fn entry(&self) -> (u32, bool) {
        *self.entries.last().expect("a port is running")
    }
    fn store_order(&mut self, inserted: &[Reg]) -> Result<Vec<Reg>, String> {
        Ok(inserted.to_vec())
    }
    fn port_error(&self, what: String) -> String {
        what
    }
    /// The listing reaches `at` inside a port: the kit's hook there runs, with `pc()` the address.
    fn site(&mut self, at: &str) -> Result<(), String> {
        let lin = self.lin(at);
        if let Some(&hook) = self.hooks.get(&lin) {
            let saved = self.pc_override.replace(lin);
            let result = self.run_hook(hook, false);
            self.pc_override = saved;
            result?;
        }
        self.check_stop(at)
    }
    fn keypressed(&mut self, at: &str) -> Result<bool, String> {
        self.key_waiting(at)
    }
    fn read_key(&mut self, at: &str) -> Result<u8, String> {
        let key = self.key_read(at)?;
        self.check_stop(at)?;
        key.ok_or_else(|| format!("no key for the read at {at}"))
    }
}

impl Kit {
    fn check_stop(&self, at: &str) -> Result<(), String> {
        match self.stop {
            Some(Stop::Decision) => Err(format!("a port reached {at}, where the kit stops the original: a port cannot be suspended there")),
            _ => Ok(()),
        }
    }
}

impl Machine for Kit {
    fn set_eip(&mut self, value: u32) -> Result<(), String> {
        self.regs[EIP] = value;
        Ok(())
    }
    fn kit_read(&mut self, linear: u32, n: usize) -> Result<Vec<u8>, String> {
        self.read_snapshot(linear, n)
    }
    fn push_entry(&mut self, sp: u32, far: bool) {
        self.entries.push((sp, far));
    }
    fn pop_entry(&mut self) {
        self.entries.pop();
    }
    fn note_call(&mut self, _call: &Call) {}
}

/// A match being played: the port frames waiting on their calls, over the machine and kit in `cx`.
pub struct Match<'a> {
    cx: &'a Cx<Kit>,
    frames: Vec<PortFrame<'a, Kit>>,
    end: u32,
    resume_lin: Option<u32>,
    no_replay_at: Option<u32>,
    digest: u64,
    pub steps: u64,
    result: Option<Value>,
}

impl<'a> Match<'a> {
    pub fn new(cx: &'a Cx<Kit>) -> Match<'a> {
        let end = cx.h().lin(RUN_MATCH.1);
        Match { cx, frames: vec![], end, resume_lin: None, no_replay_at: None, digest: DIGEST_START, steps: 0, result: None }
    }

    /// The digest over every step so far, as `engine::run` takes it.
    pub fn digest(&self) -> u64 {
        (self.digest ^ self.cx.h().trace).wrapping_mul(0x0000_0100_0000_01B3)
    }

    /// `PortMachine._dispatch`: the hooks at the address, then the port there or the frame that waits for it.
    fn dispatch(&mut self, linear: u32) -> Result<(), String> {
        let replay = self.resume_lin == Some(linear);
        self.resume_lin = None;
        let cx = self.cx;
        {
            let mut k = cx.h();
            if let Some(&hook) = k.hooks.get(&linear) {
                k.run_hook(hook, replay)?;
                if k.stop.is_some() {
                    return Ok(());
                }
            }
        }
        let port = cx.h().ports.get(&linear).copied();
        let resumes = port.is_none()
            && match self.frames.last() {
                Some(f) => f.return_linear() == Some(linear) && f.returned()?,
                None => false,
            };
        if port.is_none() && !resumes {
            if cx.h().pc() != linear {
                return Ok(());
            }
            return Err(format!("no registered port/return at {linear:05X}"));
        }
        {
            let mut k = cx.h();
            let (ss, sp) = (k.regs[SS] & 0xFFFF, k.regs[ESP] & 0xFFFF);
            k.trace = k.regs.iter().fold(k.trace, |t, &v| fold(t, u64::from(v)));
            self.digest = mix(self.digest, linear, ss, sp, k.trace);
            self.steps += 1;
        }
        match port {
            Some(address) => {
                let mut frame = PortFrame::new(cx, address, crate::ports::entry_of(address), crate::ports::routine(address, cx, None))?;
                if let Step::Call(_) = frame.start()? {
                    self.frames.push(frame);
                }
            }
            None => {
                let mut frame = self.frames.pop().expect("checked");
                if let Step::Call(_) = frame.resume()? {
                    self.frames.push(frame);
                }
            }
        }
        let mut k = cx.h();
        if k.stop.is_some() {
            self.no_replay_at = Some(k.pc());
        }
        let _ = &mut *k;
        Ok(())
    }

    /// `PortMachine.run`: from CS:IP until the end address or a stop.
    fn run(&mut self, fresh: bool) -> Result<Option<Stop>, String> {
        let start = {
            let mut k = self.cx.h();
            k.stop = None;
            k.pc()
        };
        self.resume_lin = if fresh || self.no_replay_at == Some(start) { None } else { Some(start) };
        self.no_replay_at = None;
        loop {
            let pc = self.cx.h().pc();
            if pc == self.end {
                break;
            }
            self.dispatch(pc)?;
            if self.cx.h().stop.is_some() {
                break;
            }
        }
        Ok(self.cx.h().stop)
    }

    fn advance(&mut self) -> Result<(), String> {
        let fresh = std::mem::take(&mut self.cx.h().st.fresh);
        let stopped = self.run(fresh)?;
        self.cx.h().menu = None;
        if stopped.is_some() {
            return Ok(());
        }
        let mut k = self.cx.h();
        k.flush()?;
        if !k.st.player_update {
            let (seg, off) = k.fixture_ptr;
            let after = k.read(u32::from(seg) * 16 + off, FIXTURE_SIZE)?.to_vec();
            k.st.fixture_after = Some(after);
            if k.opts.tail {
                k.st.player_update = true;
                k.call(PLAYER_UPDATE)?;
                self.end = k.lin(PLAYER_UPDATE.1);
                return Ok(());
            }
        }
        self.result = Some(k.finish()?);
        Ok(())
    }

    /// The next event, running the match as far as it takes; None when it is over. A decision taken past without an answer plays on.
    pub fn next_event(&mut self) -> Result<Option<Event>, String> {
        loop {
            let next = self.cx.h().queue.pop_front();
            if let Some(ev) = next {
                if ev.kind == "decision" {
                    self.cx.h().st.waiting = Some(ev.data.clone());
                }
                return Ok(Some(ev));
            }
            if self.cx.h().st.over {
                return Ok(None);
            }
            if self.cx.h().st.waiting.is_some() {
                self.answer(&json!({}))?;
            }
            self.advance()?;
        }
    }

    /// Answer the waiting decision (`Match.answer`'s keyword arguments as a JSON object; an empty one plays on).
    pub fn answer(&mut self, args: &Value) -> Result<(), String> {
        self.cx.h().answer(args)
    }

    /// Ask for the team menu at the next key poll: a `pause` decision follows.
    pub fn pause(&mut self) -> Result<(), String> {
        self.cx.h().pause()
    }

    /// R at the next key poll (`Match.quick`): the rest as a quick result, without a decision.
    pub fn quick(&mut self) -> Result<(), String> {
        self.cx.h().quick()
    }

    pub fn result(&self) -> Result<&Value, String> {
        self.result.as_ref().ok_or_else(|| "the match is not over".to_string())
    }

    /// `records_after`: goal2's state now, the form the sealed engine takes.
    pub fn records_after(&self, tables: &Tables) -> Value {
        let k = self.cx.h();
        let mut memory = k.memory.clone();
        memory.extend_from_slice(&k.tail_memory);
        Image::state_of(&k.header, &memory, k.load, tables)
    }
}

impl Kit {
    fn pause(&mut self) -> Result<(), String> {
        if self.side.is_none() {
            return Err("neither side is managed: there is no team menu to pause".to_string());
        }
        if self.st.waiting.is_some() {
            return Err("a decision is waiting: answer it".to_string());
        }
        if self.st.over || self.st.full_time {
            return Err("the match is over".to_string());
        }
        if self.st.shootout {
            return Err("the kit takes no pause in the shoot-out".to_string());
        }
        if !self.st.poll_keys.contains(&screens::ENTER) {
            self.st.poll_keys.push(screens::ENTER);
        }
        Ok(())
    }

    fn quick(&mut self) -> Result<(), String> {
        if self.st.waiting.is_some() {
            return Err("a decision is waiting: answer it (with quick for the quick result)".to_string());
        }
        if self.st.over || self.st.full_time {
            return Err("the match is over".to_string());
        }
        if self.st.shootout {
            return Err("the kit takes no quick result in the shoot-out".to_string());
        }
        if !self.st.poll_keys.contains(&screens::KEY_R) {
            self.st.poll_keys.push(screens::KEY_R);
        }
        Ok(())
    }

    fn answer(&mut self, args: &Value) -> Result<(), String> {
        let map = answer_keys(args)?;
        let Some(waiting) = self.st.waiting.clone() else { return Err("no decision is waiting".to_string()) };
        let context = waiting["context"].as_str().unwrap_or("").to_string();
        let empty = |k: &str| match map.get(k) {
            None | Some(Value::Null) => true,
            Some(Value::Bool(b)) => !*b,
            Some(Value::Array(a)) => a.is_empty(),
            Some(Value::Object(o)) => o.is_empty(),
            Some(_) => false,
        };
        let others = |allowed: &str| ANSWERS.iter().any(|k| *k != allowed && !empty(k));
        let player = |v: &Value| -> Result<u16, String> { Ok(number(v, "a player word", 0xFFFF)? as u16) };
        let listed = |key: &str, v: u16| waiting[key].as_array().is_some_and(|a| a.iter().any(|x| x.as_u64() == Some(u64::from(v))));
        let truth = |v: &Value| !matches!(v, Value::Null | Value::Bool(false)) && v.as_u64() != Some(0);
        let edit_only = map.get("edit_only").is_some_and(truth);
        if map.get("names").is_some_and(|v| !v.is_null() && !v.is_object()) {
            return Err("names needs a {player word: text} map".to_string());
        }
        if !empty("names") && (!edit_only || !NAME_CONTEXTS.contains(&context.as_str()) || (context == "pre_match" && !self.opts.pre_match_edits)) {
            return Err(format!("names (F2) need edit_only at a stopped team menu of {}, not at {context}", NAME_CONTEXTS.join(", ")));
        }
        // anything but the one answer: a tactics map, a speed, a taker or an order counts even when empty
        let besides = |allowed: &str| {
            others(allowed) || ["tactics", "speed", "taker", "shootout_order"].iter().any(|k| !matches!(map.get(*k), None | Some(Value::Null)))
        };
        if context == "post_match" || !matches!(map.get("post_match_exit"), None | Some(Value::Null)) {
            if context != "post_match" || map.get("post_match_exit") != Some(&Value::Bool(true)) || besides("post_match_exit") {
                return Err("post-match review requires an explicit exit by itself".to_string());
            }
            self.st.answer = Some(Answer::default());
            self.st.waiting = None;
            return Ok(());
        }
        let mut captain = None;
        if let Some(chosen) = map.get("captain") {
            let tactics = match map.get("tactics") {
                None | Some(Value::Null) => true,
                Some(Value::Object(o)) => o.is_empty(),
                Some(_) => false,
            };
            if context != "pre_match" || !self.opts.pre_match_edits || edit_only || !tactics || map.get("quick").is_some_and(truth)
                || ["substitutions", "positions", "marking", "own_tactics", "names"].iter().any(|k| !empty(k))
                || ["speed", "taker", "shootout_order", "opportunity"].iter().any(|k| !matches!(map.get(*k), None | Some(Value::Null)))
            {
                return Err("captain is a configured pre-match Play input only, without other changes".to_string());
            }
            captain = Some(match chosen {
                Value::Null => None,
                v => {
                    let w = player(v)?;
                    if !self.squad(self.managed)?[..11].contains(&w) || !self.available(w)? {
                        return Err("captain must be an available player of the current managed eleven".to_string());
                    }
                    Some(w)
                }
            });
        }
        if context == "substitution_opportunity" || !matches!(map.get("opportunity"), None | Some(Value::Null)) {
            let response = map.get("opportunity").and_then(Value::as_str).unwrap_or("");
            let key = match response {
                "accept" => Some(screens::ENTER),
                "dismiss" => Some(screens::ESC),
                _ => None,
            };
            if !self.opts.substitution_control || context != "substitution_opportunity" || !["accept", "dismiss", "timeout"].contains(&response)
                || besides("opportunity") {
                return Err("opportunity needs accept/dismiss/timeout at its waiting offer only".to_string());
            }
            self.st.answer = Some(Answer { opportunity: Some(key), ..Answer::default() });
            self.st.decisions.push(json!({"context": context, "minute": self.st.minute, "answer": {"opportunity": response}}));
            self.st.waiting = None;
            return Ok(());
        }
        if context == "set_piece" {
            if others("taker") {
                return Err("the set-piece prompt takes taker only".to_string());
            }
            let taker = match map.get("taker") {
                None | Some(Value::Null) => None,
                Some(v) => {
                    let w = player(v)?;
                    if !listed("available", w) {
                        return Err("taker: an available player of the managed eleven".to_string());
                    }
                    Some(w)
                }
            };
            self.st.answer = Some(Answer { taker, ..Answer::default() });
            self.st.decisions.push(json!({"context": "set_piece", "minute": self.st.minute, "answer": {"taker": taker}}));
            self.st.waiting = None;
            return Ok(());
        }
        if !empty("taker") {
            return Err("taker answers the set-piece prompt only".to_string());
        }
        let list = |v: Option<&Value>| -> Result<Vec<Value>, String> {
            match v {
                None | Some(Value::Null) => Ok(vec![]),
                Some(Value::Array(a)) => Ok(a.clone()),
                Some(v) => Err(format!("a list, not {v}")),
            }
        };
        if context == "shootout_order" {
            if others("shootout_order") {
                return Err("the shoot-out order takes shootout_order only".to_string());
            }
            let order: Vec<u16> = list(map.get("shootout_order"))?.iter().map(player).collect::<Result<_, _>>()?;
            let mut seen = order.clone();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != order.len() || order.iter().any(|&w| !listed("available", w)) {
                return Err("shootout_order: distinct players of the available eleven".to_string());
            }
            self.st.decisions.push(json!({"context": "shootout_order", "minute": self.st.minute, "answer": {"shootout_order": order}}));
            self.st.answer = Some(Answer { shootout_order: order, ..Answer::default() });
            self.st.waiting = None;
            return Ok(());
        }
        if !empty("shootout_order") {
            return Err("shootout_order answers the shoot-out order only".to_string());
        }
        let key_number = |k: &str, max: u64| -> Result<u64, String> {
            k.parse::<u64>().ok().filter(|&n| n <= max).ok_or_else(|| format!("not a whole number up to {max}: {k}"))
        };
        let entries = |v: Option<&Value>| -> Result<Vec<(String, Value)>, String> {
            match v {
                None | Some(Value::Null) => Ok(vec![]),
                Some(Value::Object(o)) => Ok(o.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
                Some(v) => Err(format!("a map, not {v}")),
            }
        };
        let request = match map.get("request_substitution") {
            None | Some(Value::Null) => None,
            Some(v) => {
                let ordinary = self.opts.substitution_control && context == "pause" && edit_only && self.rd(screens::SUBS_ALLOWED, 1)? == 0
                    && !["substitutions", "positions", "marking", "own_tactics", "names"].iter().any(|k| !empty(k))
                    && !map.get("quick").is_some_and(truth)
                    && ["speed", "taker", "shootout_order"].iter().all(|k| matches!(map.get(*k), None | Some(Value::Null)));
                match v.as_bool().filter(|_| ordinary) {
                    Some(goal) => Some(goal),
                    None => return Err("request_substitution needs a desired boolean at an opt-in ordinary paused edit".to_string()),
                }
            }
        };
        // an edit is a real stopped-menu visit without Play: which menus take which edit
        let mut paused_personal = false;
        if edit_only {
            let given = |k: &str| !empty(k);
            let any = |keys: &[&str]| keys.iter().any(|k| !empty(k));
            let tactics_given = !matches!(map.get("tactics"), None | Some(Value::Null));
            let allowed = self.rd(screens::SUBS_ALLOWED, 1)? != 0;
            let pause = context == "pause";
            let paused_tactics = (pause || context == "extra_time") && (tactics_given || given("names"))
                && !any(&["substitutions", "positions", "marking", "own_tactics"]);
            paused_personal = pause && !allowed && given("marking") != given("own_tactics") && !tactics_given
                && !any(&["substitutions", "positions", "names"]);
            let paused_positions = pause && !allowed && given("positions") && !tactics_given
                && !any(&["substitutions", "marking", "own_tactics", "names"]);
            if paused_positions {
                let managed = self.squad(self.managed)?;
                for (k, v) in entries(map.get("positions"))? {
                    let p = key_number(&k, 0xFFFF)? as u16;
                    if p == 0 || !managed.contains(&p) || !v.as_u64().is_some_and(|c| c <= 13) {
                        return Err("positions at a pause: {player of the managed twenty: position code 0..13}".to_string());
                    }
                }
            }
            let legal_bench = (context == "half_time" || context == "substitution")
                && (allowed || (given("names") && !any(&["substitutions", "positions", "marking", "own_tactics"])));
            let pre_match = context == "pre_match" && self.opts.pre_match_edits
                && (tactics_given || any(&["substitutions", "positions", "own_tactics", "marking", "names"]));
            let play_on = map.get("quick").is_some_and(truth) || !matches!(map.get("speed"), None | Some(Value::Null));
            if !(legal_bench || paused_tactics || paused_personal || paused_positions || pre_match || request.is_some()) || play_on {
                return Err("edit_only needs a legal stopped bench, a supported paused-menu edit or a configured pre-match edit, without play-on inputs".to_string());
            }
        }
        let tactics: Vec<(u8, bool)> = match map.get("tactics") {
            Some(Value::Number(n)) => {
                let byte = n.as_u64().ok_or("tactics: a byte")?;
                (1..9).map(|e| (e, byte >> (e - 1) & 1 != 0)).collect()
            }
            other => entries(other)?.into_iter().map(|(k, v)| {
                let e = key_number(&k, 8).ok().filter(|&e| e >= 1).ok_or("tactic elements are 1..8")?;
                Ok::<_, String>((e as u8, truth(&v)))
            }).collect::<Result<_, _>>()?,
        };
        let speed = match map.get("speed") {
            None | Some(Value::Null) => None,
            Some(v) => Some(v.as_u64().filter(|&s| s <= 5).ok_or("speed is 0..5")? as u8),
        };
        let squad = self.selected_squad()?;
        // at a configured edit before kick-off the incoming player may also be of the made pool, and either block of the twenty
        let before_kick_off = edit_only && context == "pre_match" && self.opts.pre_match_edits;
        let mut pool = if before_kick_off { self.pool()? } else { vec![] };
        if self.st.national_roster.is_some() {
            pool.retain(|w| !squad.contains(w));
        }
        let (mut live_squad, mut live_pool) = (squad.clone(), pool.clone());
        let mut substitutions = vec![];
        for pair in list(map.get("substitutions"))? {
            let (off, on) = (player(&pair[0])?, player(&pair[1])?);
            if before_kick_off {
                // membership is followed on copies, so that a bad later pair consumes none of the batch
                let i = live_squad.iter().position(|&w| w == off);
                let (j, k) = (live_squad.iter().position(|&w| w == on), live_pool.iter().position(|&w| w == on));
                match (i, j, k) {
                    (Some(i), Some(j), _) if on != 0 && off != on => live_squad.swap(i, j),
                    (Some(i), None, Some(k)) if on != 0 && off != on => std::mem::swap(&mut live_squad[i], &mut live_pool[k]),
                    _ => return Err(format!("pre-match swap ({off}, {on}): distinct current squad/pool words, outgoing in the squad and incoming nonzero")),
                }
            } else if !squad[..11].contains(&off) || !squad[11..].contains(&on) {
                return Err(format!("substitution ({off}, {on}): the first must be in the eleven, the second on the bench or, at a pre-match edit, in the pool"));
            }
            substitutions.push((off, on));
        }
        let side = self.side.ok_or("no managed side")?;
        if context == "pre_match" && ["positions", "own_tactics", "marking"].iter().any(|k| !empty(k)) && !before_kick_off {
            return Err("pre-match personal inputs need configured edit_only".to_string());
        }
        // a squad or pool word of a map of the answer
        let is_map = |key: &str| matches!(map.get(key), None | Some(Value::Null) | Some(Value::Object(_)));
        let mut positions = vec![];
        if before_kick_off && !is_map("positions") {
            return Err("pre-match positions need a player map".to_string());
        }
        for (k, v) in entries(map.get("positions"))? {
            let p = key_number(&k, 0xFFFF)? as u16;
            let code = match v.as_u64().filter(|&c| c <= 13) {
                Some(c) => Some(c as u16),
                None if before_kick_off && v.as_str() == Some("club") => Some(screens::CLUB),
                None => None,
            };
            let member = squad.contains(&p) || (before_kick_off && p != 0 && pool.contains(&p));
            match code {
                Some(c) if member && (!before_kick_off || p != 0) => positions.push((p, c)),
                _ => return Err("positions: {player of the managed squad (before kick-off, or pool): position code 0..13, or club}".to_string()),
            }
        }
        let other = self.squad(if side == 0 { self.opts.second } else { self.opts.first })?;
        let personal = before_kick_off || paused_personal;
        let personal_squad = if paused_personal { self.squad(self.managed)? } else { live_squad.clone() };
        let mut marking = vec![];
        if personal && !is_map("marking") {
            return Err("marking needs a player map".to_string());
        }
        for (k, v) in entries(map.get("marking"))? {
            let p = key_number(&k, 0xFFFF)? as u16;
            let o = if before_kick_off && v.is_null() { None } else { Some(player(&v)?) };
            if personal {
                let position = if !personal_squad.contains(&p) {
                    0
                } else {
                    match positions.iter().find(|(q, _)| *q == p) {
                        Some(&(_, screens::CLUB)) => self.player(p, 7)?,
                        Some(&(_, code)) => code as u8,
                        None => self.player(p, PLAYER_POSITION)?,
                    }
                };
                if p == 0 || !personal_squad.contains(&p) || position < 2 || !self.available(p)? || self.rd(0x0C1E, 1)? == 0 {
                    return Err("marking needs an available outfield squad player during setup".to_string());
                }
                if let Some(o) = o.filter(|&o| o != 0) {
                    if !other[1..11].contains(&o) || !self.available(o)? {
                        return Err("marking target is outside available opponent slots 2..11".to_string());
                    }
                }
            } else if !squad[..11].contains(&p) || o.is_some_and(|o| o != 0 && !other[..11].contains(&o)) {
                return Err("marking: {player of the managed eleven: an opponent of their eleven, or 0}".to_string());
            }
            marking.push((p, o));
        }
        let mut own: Own = vec![];
        if personal && !is_map("own_tactics") {
            return Err("own tactics need a player map".to_string());
        }
        for (k, v) in entries(map.get("own_tactics"))? {
            let p = key_number(&k, 0xFFFF)? as u16;
            if personal && !v.as_object().is_some_and(|o| !o.is_empty() && o.values().all(|x| x.is_null() || x.is_boolean())) {
                return Err("own tactics need nonempty element maps of False/True/None".to_string());
            }
            let mut settings = vec![];
            for (element, value) in entries(Some(&v))? {
                let e = key_number(&element, 4).ok().filter(|&e| e >= 1)
                    .ok_or("own_tactics: {player of the managed squad: {element 1..4: True, False or None}}")?;
                settings.push((e as u8, if value.is_null() { None } else { Some(truth(&value)) }));
            }
            let member = if paused_personal { personal_squad.contains(&p) } else if before_kick_off { squad.contains(&p) || pool.contains(&p) } else { squad.contains(&p) };
            if !member || (personal && p == 0) {
                return Err("own_tactics: {player of the managed squad (before kick-off, or pool): {element 1..4: True, False or None}}".to_string());
            }
            own.push((p, settings));
        }
        // every rename is checked before the decision is consumed: what the original's editor can take
        let mut names: Vec<(u16, String)> = vec![];
        for (k, v) in entries(map.get("names"))? {
            let p = key_number(&k, 0xFFFF)? as u16;
            let text = v.as_str().ok_or("names: {player word: text}")?;
            if p == 0 || names.iter().any(|(q, _)| *q == p) || !(squad.contains(&p) || (before_kick_off && pool.contains(&p))) {
                return Err("names: a distinct player of the current managed squad".to_string());
            }
            if !(1..=screens::NAME_MAX).contains(&text.len()) || text.bytes().any(|c| !(0x20..=0x7E).contains(&c)) || text.starts_with(' ') {
                return Err(format!("names: 1..{} printable ASCII characters, the first not a space", screens::NAME_MAX));
            }
            names.push((p, text.to_string()));
        }
        let quick = map.get("quick").is_some_and(truth);
        let mut recorded_own: Vec<(u16, Vec<(u8, Option<bool>)>)> = own.iter().map(|(p, s)| {
            let mut s = s.clone();
            s.sort_by_key(|x| x.0);
            (*p, s)
        }).collect();
        recorded_own.sort_by_key(|x| x.0);
        fn sorted<T: Ord + Copy>(v: &[(u16, T)]) -> Vec<(u16, T)> {
            let mut v = v.to_vec();
            v.sort_unstable();
            v
        }
        let mut recorded_tactics = tactics.clone();
        recorded_tactics.sort_by_key(|x| x.0);
        let pairs = |v: &[(u16, u16)]| v.iter().map(|&(a, b)| json!([a, b])).collect::<Vec<_>>();
        let mut renamed = names.clone();
        renamed.sort_by_key(|x| x.0);
        let mut recorded = json!({
            "substitutions": pairs(&substitutions),
            "tactics": recorded_tactics.iter().map(|&(e, v)| json!([e, v])).collect::<Vec<_>>(),
            "positions": sorted(&positions).iter().map(|&(p, c)| if c == screens::CLUB { json!([p, "club"]) } else { json!([p, c]) }).collect::<Vec<_>>(),
            "marking": sorted(&marking).iter().map(|&(p, o)| json!([p, o])).collect::<Vec<_>>(),
            "own_tactics": recorded_own.iter().map(|(p, s)| json!([p, s.iter().map(|&(e, v)| json!([e, v])).collect::<Vec<_>>()])).collect::<Vec<_>>(),
            "quick": quick, "speed": speed});
        if edit_only {
            recorded["edit_only"] = json!(true);
        }
        if let Some(captain) = captain {
            recorded["captain"] = json!(captain);
            self.st.kickoff_captain = Some(captain);
        }
        if let Some(goal) = request {
            recorded["request_substitution"] = json!(goal);
        }
        if !renamed.is_empty() {
            recorded["names"] = Value::Array(renamed.iter().map(|(p, t)| json!([p, t])).collect());
        }
        self.st.decisions.push(json!({"context": context, "minute": self.st.minute, "answer": recorded}));
        self.st.answer = Some(Answer { substitutions, tactics, positions, marking, own, quick, speed, taker: None, shootout_order: vec![], edit_only,
                                       names, opportunity: None, request });
        self.st.waiting = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Done-when 5: each option and answer outside T76's scope is refused by name, never ignored.
    #[test]
    fn every_option_outside_the_scope_is_refused() {
        for key in ["pre_match_edits", "post_match_review", "extra_players", "prove", "engine",
                    "route_entry", "context", "timeout_s"] {
            let e = Options::from_json(&json!({"first": 7, "second": 19, key: true})).err().unwrap_or_else(|| panic!("{key} was taken"));
            assert!(e.contains(key), "{e}");
        }
        assert!(Options::from_json(&json!({"first": 7, "second": 19, "seed": 5, "substitutions": [0, 9]})).is_ok());
    }

    #[test]
    fn every_answer_outside_the_scope_is_refused() {
        for key in ["unknown"] {
            let e = answer_keys(&json!({key: true})).err().unwrap_or_else(|| panic!("{key} was taken"));
            assert!(e.contains(key), "{e}");
        }
        assert!(answer_keys(&json!({"substitutions": [], "taker": null})).is_ok());
    }

    #[test]
    fn a_route_entry_takes_goal2s_options_and_refuses_what_is_not_translated() {
        let o = Options::route_config(&json!({"ticks": true, "record_draws": true, "set_piece": true, "live_players": true,
            "substitution_control": true, "pre_match_edits": true, "post_match_review": true, "substitutions": 5, "captain": 7})).unwrap();
        assert!(o.ticks && o.live_players && o.substitution_control && o.pre_match_edits && o.post_match_review);
        assert_eq!((o.substitutions, o.captain), (Some([5, 5]), Some(7)));
        for (key, value) in [("seed", json!(1)), ("tail", json!(true))] {
            let e = Options::route_config(&json!({key: value})).err().unwrap_or_else(|| panic!("{key} was taken"));
            assert!(e.contains(key), "{e}");
        }
    }

    /// A made-up memory holding only what a route entry checks: no byte of the game.
    fn entered() -> (Image, RouteEntry) {
        let load = 0x823u16;
        let mut memory = vec![0u8; MEM_SIZE as usize];
        let ds = (usize::from(load) + DS_PARAGRAPH as usize) * 16;
        let ss = load + SS_PARAGRAPH;
        let mut word = |at: usize, v: u16| memory[at..at + 2].copy_from_slice(&v.to_le_bytes());
        let far = |seg: u16| (0u16, seg);
        for (pointer, seg) in [(GAME_PTR, 0x5000u16), (FIXTURES_PTR, 0x6000), (COUNTRIES_PTR, 0x7000), (MANAGERS_PTR, 0x8000), (PLAYERS_PTR, 0x9000)] {
            word(ds + usize::from(pointer), far(seg).0);
            word(ds + usize::from(pointer) + 2, far(seg).1);
        }
        word(0x50000 + 0x26, 3); // the cursor
        word(0x50000 + 0x28, 9); // the fixtures
        word(0x60000 + 16 + 4, 7);
        word(0x60000 + 16 + 6, 19);
        let sp = usize::from(ss) * 16 + usize::from(ENTRY_SP);
        for (k, v) in [0x6F1D, load + 0xE, 16, 0x6000].into_iter().enumerate() {
            word(sp + 2 * k, v);
        }
        memory[0x60000 + 16 + 2] = 1;
        memory[0x80000 + 3 * 128] = 7; // the manager's country
        let mut context = Map::new();
        for name in ["EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "FS", "GS"] {
            context.insert(name.into(), json!(0));
        }
        for (name, value) in [("EFLAGS", 2), ("CS", u32::from(load + 0x791)), ("EIP", 0xF1F6), ("SS", u32::from(ss)), ("ESP", u32::from(ENTRY_SP)),
                              ("EBP", u32::from(ENTRY_BP)), ("DS", u32::from(load) + DS_PARAGRAPH), ("ES", u32::from(load) + DS_PARAGRAPH)] {
            context.insert(name.into(), json!(value));
        }
        (Image { header: vec![], memory, load }, RouteEntry { context, first: 7, second: 19, index: 3, kind: 1 })
    }

    #[test]
    fn a_route_entry_from_the_wrong_place_is_refused() {
        let refusal = |change: &dyn Fn(&mut Image, &mut RouteEntry)| {
            let (mut image, mut entry) = entered();
            change(&mut image, &mut entry);
            Kit::route_entry(image, &entry, Options::default()).err()
        };
        assert_eq!(refusal(&|_, _| {}), None);
        let cases: [(&str, &dyn Fn(&mut Image, &mut RouteEntry)); 9] = [
            ("16-register context", &|_, e| { e.context.remove("GS"); }),
            ("0791:F1F6", &|_, e| { e.context.insert("EIP".into(), json!(0xF1F7)); }),
            ("SS/SP/BP/DS", &|_, e| { e.context.insert("ESP".into(), json!(ENTRY_SP - 2)); }),
            ("far return", &|i, _| { let at = (usize::from(i.load + SS_PARAGRAPH)) * 16 + usize::from(ENTRY_SP); i.memory[at] ^= 1; }),
            ("pending cursor", &|_, e| e.index = 4),
            ("fixture record", &|_, e| e.second = 20),
            ("two human participants", &|i, _| { for c in [7, 19] { i.memory[0x70000 + COUNTRY_SIZE * c + MANAGER] = 129; } }),
            ("existing manager", &|i, _| i.memory[0x80000 + 3 * 128] = 0),
            ("far argument", &|i, _| { let at = (usize::from(i.load + SS_PARAGRAPH)) * 16 + usize::from(ENTRY_SP) + 4; i.memory[at] ^= 8; }),
        ];
        for (words, change) in cases {
            let e = refusal(change).unwrap_or_else(|| panic!("taken: {words}"));
            assert!(e.contains(words), "{words}: {e}");
        }
    }

    #[test]
    fn a_route_entrys_captain_must_be_of_the_managed_eleven() {
        let (image, entry) = entered();                 // the squad of the made-up memory is all zeros
        let e = Kit::route_entry(image, &entry, Options { captain: Some(7), ..Options::default() }).err().expect("taken");
        assert!(e.contains("captain"), "{e}");
    }

    #[test]
    fn extra_players_are_up_to_four_distinct_words() {
        let read = |words: Value| Options::from_json(&json!({"extra_players": words})).map(|o| o.extra_players);
        assert_eq!(read(json!([5, 6, 7, 8])), Ok(vec![5, 6, 7, 8]));
        assert_eq!(read(Value::Null), Ok(vec![]));
        for bad in [json!([1, 2, 3, 4, 5]), json!([5, 5]), json!([0]), json!([3061]), json!(["5"]), json!(5)] {
            assert!(read(bad.clone()).is_err(), "{bad}");
        }
        let (image, entry) = entered();                 // the squad of the made-up memory is all zeros
        let e = Kit::route_entry(image, &entry, Options { extra_players: vec![5], ..Options::default() }).err().expect("taken");
        assert!(e.contains("extra_players"), "{e}");
    }

    #[test]
    fn options_read_their_values_and_refuse_wrong_ones() {
        let o = Options::from_json(&json!({"first": 7, "second": 19, "kind": 200, "substitutions": 3, "managed": null, "tail": false})).unwrap();
        assert_eq!((o.first, o.second, o.kind, o.substitutions, o.managed, o.tail), (7, 19, 200, Some([3, 3]), None, false));
        for bad in [json!({"first": 200}), json!({"seed": 70000}), json!({"players": "00"}), json!({"substitutions": [1, 300]})] {
            assert!(Options::from_json(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_plan_presses_toward_its_step_and_bounds_its_moves() {
        let mut plan = MenuPlan::new(0, &[(2, true)], &[], &[], &[], &vec![], &[]);
        assert_eq!(plan.menu_key(1), Ok(screens::DOWN));                 // team 0's items are 6..10
        assert_eq!(plan.menu_key(6), Ok(screens::ENTER));                // team tactics
        assert_eq!(plan.tactics_key(1, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 0), Ok(screens::DOWN));
        assert_eq!(plan.tactics_key(2, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 0), Ok(screens::ENTER));
        assert_eq!(plan.tactics_key(2, &[0, 1, 2, 3, 4, 5, 6, 7, 8], 2), Ok(screens::ESC));
        for _ in 0..screens::MAX_MOVES {
            plan.menu_key(1).unwrap();
        }
        assert!(plan.menu_key(1).unwrap_err().contains("does not reach"));
    }
}
