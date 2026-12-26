//! `case`: run one routine of the core on a case file (the one harness/oracle.py reads) and print the log in the
//! oracle's format. Reads the file named by argv[1]. The checks are in harness/compare.py.
use goal2_core::frame::{Cx, EntryInfo, Machine, PortFrame, Routine, Step, Value};
use goal2_core::host::Host;
use goal2_core::mem::MEM_SIZE;
use goal2_core::plain::{PlainHost, NAMES};
use goal2_core::dos;
use goal2_core::holder;
use goal2_core::pilot_quick;
use goal2_core::pilot_rare;
use goal2_core::probe;
use goal2_core::wave_attr;
use goal2_core::wave_match;
use goal2_core::wave_settle;
use goal2_core::wave_condition;
use goal2_core::wave_press_listing;
use goal2_core::wave_newgame;
use goal2_core::wave_season;
use goal2_core::wave_retire;
use goal2_core::wave_route;
use goal2_core::engine;
use goal2_core::wave_news;
use goal2_core::wave_small;
use goal2_core::wave_mix;
use goal2_core::wave_more;
use goal2_core::wave_next;
use goal2_core::wave_tiny;
use goal2_core::wave_mid;
use goal2_core::wave_geo;
use goal2_core::wave_ord;
use goal2_core::wave_tak;
use goal2_core::wave_card;
use goal2_core::wave_shoot;
use goal2_core::wave_unpack;
use goal2_core::wave_prompt;
use goal2_core::wave_stop;
use goal2_core::wave_kick;
use goal2_core::wave_pass;
use goal2_core::wave_leaf;
use goal2_core::wave_bench;
use goal2_core::wave_foul;
use goal2_core::wave_goal;
use goal2_core::wave_goal_listing;
use goal2_core::wave_view;
use goal2_core::wave_ball;
use goal2_core::wave_ball_listing;
use goal2_core::wave_dead;
use goal2_core::wave_dead_listing;
use goal2_core::wave_screens_listing;
use goal2_core::wave_stages;
use goal2_core::wave_menu;
use goal2_core::wave_sel;
use goal2_core::wave_view_listing;
use goal2_core::wave_listing;
use goal2_core::wave_rt;
use goal2_core::wave_ui;
use goal2_core::real;
use goal2_core::rtl;
use goal2_core::restarts;
use std::fs;

fn xorshift(seed: u64) -> impl FnMut() -> u64 {
    let mut x = (seed.wrapping_mul(0x9E3779B97F4A7C15).wrapping_add(0x1234567)) & 0xFFFF_FFFF_FFFF_FFFF;
    if x == 0 {
        x = 1;
    }
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

fn num(s: &str) -> u64 {
    match s.strip_prefix("0x") {
        Some(h) => u64::from_str_radix(h, 16).expect("hex"),
        None => s.parse().expect("number"),
    }
}

struct Case {
    routine: String,
    load: u16,
    ss: u32,
    far: bool,
    sp: u32,
    script: Vec<u32>,
    draws: Vec<u32>,
    answers: Vec<((u16, u16), Vec<u32>, usize)>,
    regs: Vec<(String, u32)>,
    /// T34: the port variant the frame hands the routine (`variant NAME`), None for the plain port
    variant: Option<String>,
    /// T34: the K-th guest call is never answered (a stop inside the suspended chain)
    stop: Option<usize>,
    /// T34: the K-th guest call returns with SP two bytes off (a deeper or a recursive reach, `returned` is false)
    badret: Option<usize>,
    /// T36: ZF after each guest call, from this list in turn (`zf 1 1 0`): the scripted callee's flags
    zf: Vec<u32>,
    /// T46: the scripted callee adds 1 to the byte at this linear address after each call (a string producer that grows the text)
    bump: Option<u32>,
    /// T59: (return address, linear address, values): each time a call with that return address returns, the next value is written to that byte
    pokes: Vec<((u16, u16), u32, Vec<u8>)>,
    /// T60: the kit's answers to a key poll and to a key read, in turn
    polls: Vec<u32>,
    kitkeys: Vec<u32>,
    files: Option<Vec<u16>>,
    reads: Vec<Vec<u8>>,
    /// T70: the host clock's answer
    clock: Option<(u16, u16)>,
}

/// T46: guest calls answered per case, at most (the same constant in harness/oracle.py)
const CALL_CAP: usize = 4000;

fn entry_of(address: &str) -> EntryInfo {
    match address {
        real::ADD | real::MULTIPLY | real::DIVIDE | real::LONG_TO_REAL | real::REAL_TO_LONG => {
            EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false }
        }
        dos::DOS_MSDOS => EntryInfo { far: true, pop: 6, return_stack_delta: -2, long: false },
        wave_rt::SYS_MOVE | wave_rt::SYS_SET_COMPACT => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: false },
        wave_rt::RANDOM_IS_ONE => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_rt::SKILL_DRAW_PASSES => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_ui::WAIT_KEY_IN_SET => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_ui::MENU_READ_MOVE => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_ui::SUBSTITUTION_INSTRUCTIONS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_ui::NEWS_KEY_WAIT => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_attr::PLAYER_HARDNESS | wave_attr::PLAYER_HEIGHT | wave_attr::PLAYER_LEADERSHIP => {
            EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false }
        }
        wave_attr::TEAM_AGGREGATE_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_news::CENTER_TEXT => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_news::MANAGER_QUOTE | wave_news::MANAGER_QUOTE_AT_PARENT_ROW | wave_news::BOARD_QUOTE => {
            EntryInfo { far: false, pop: 0xA, return_stack_delta: 0, long: false }
        }
        wave_news::FAN_QUOTE => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_news::RESULT_HEADINGS => EntryInfo { far: false, pop: 0xE, return_stack_delta: 0, long: false },
        wave_news::PLAYER_NAME | wave_news::SENT_OFF_NAME | wave_news::OPPONENT_OUTCLASSED | wave_news::OWN_SIDE_COMPETITIVE
        | wave_news::MANAGER_NAME | wave_news::OPPONENT_NAME | wave_news::OWN_NAME | wave_news::MANAGER_SACK_SCORE
        | wave_news::RED_CARD_HEADLINE | wave_news::OWN_STATS_AHEAD | wave_news::EXCESSIVE_FOULS => {
            EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false }
        }
        wave_small::UNION_SETS => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_small::EXPAND_SMALL_SET => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::SET_INCLUDE_BIT => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::SET_EXCLUDE_BIT => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::SET_ASSIGN_BIT => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_small::SET_TOGGLE_BIT => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::SWAP_BYTES => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: false },
        wave_small::SYS_CHAR_TO_STR => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_small::MOVE_BYTE_CLAMP => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::MOVE_WORD_CLAMP => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_small::CLAMP_INT => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_small::ATTRIBUTE_CELLS => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_small::DELAY_FRAME_MEMORY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_small::SPEAKER_ON_MEMORY => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_small::SET_LIST_PAIR => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_small::INCREMENT_STREAK => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_small::CLEAR_STREAK => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_small::COUNT_ON_TARGET => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_small::POOL_SELECTION_INDEX => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mix::SHAREWARE_LIMIT_REACHED => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::DRAW_INITIAL => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::RAISE_SPEED => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::SHOW_MESSAGE_8304 => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::UNPACK_SCREEN_7AEC => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::HIGHLIGHT_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_mix::DIGIT_VERTICAL_MEMORY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::NEWS_BACKGROUND => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mix::SELECTED_INDEX => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mix::ROLL_PEAK_AGE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mix::CONTINENT_ORDER_OFFSET => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mix::PITCH => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mix::DESTINATION => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::NEXT_POSITION => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::MESSAGE_IF_FLAG => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_mix::SAVE_PITCH_COPY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::SELECTED_POINTER => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_mix::RESULT_NEEDS_WINNER => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::MARK_TEXT_MEMORY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::FIXTURE_ABSOLUTE_MARGIN => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::SUMMARY_STATISTIC_BAR => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_mix::INIT_POINT_RECORD => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_mix::FRIENDLY_CONTINENTS_DIFFER => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_mix::RETIREMENT_TEST => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_more::FILL_PITCH_STATE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::ON_PITCH_WIDE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::IN_PENALTY_STRIP => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::INIT_BALL_RECORD => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_more::DEFENDING_KEEPER_IN_STATE13 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::RUN_STAGE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_more::MOVE_BYTES => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: false },
        wave_more::LINE_STRENGTH_BARS_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::ADJUST_PLAYER_CONFIDENCE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_more::ADD_MANAGER_DELTA => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_more::KIND_TITLE => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_more::DIGIT_SEGMENTS_MEMORY => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_more::WAIT_OR_KEY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::SQUAD_SLOT_OF_PLAYER => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_more::FIXTURE_KIND_IN_RESULT_SET => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_more::FORCE_TACTIC4_OFF => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_more::COUNTRY_COLOUR => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::PLAYER_NAME_COLOUR => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_more::PLAYER_NAME => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_more::SWAP_SQUAD_SLOTS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_more::RESET_OFFSIDE_LINE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_more::FULLTIME_SWEEPS => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_next::SAVE_BOTTOM_LINE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_next::RESTORE_BOTTOM_LINE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_next::PERFORMANCE_TEXT_STATE => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_next::PLAYER_NAME_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_next::COUNTRY_NAME_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_next::COUNTRY_NAME_RIGHT_MEMORY => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_next::MARK_ROW_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_next::NOTE_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_next::ASK_YES_NO => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_next::EDIT_PLAYER_NAME => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_next::RESET_OFFSIDE_LINES => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_next::BEGIN_CHASE => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_next::BEST_LEADER_AVAILABLE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_next::PICK_UNRETIRED_PLAYER => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_next::HOST_COUNTRY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_next::SET_MANAGER_GROUPS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_next::RANK_WITHIN_CONTINENT => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_next::ADD_PLACEMENT_BONUS => EntryInfo { far: false, pop: 10, return_stack_delta: 0, long: false },
        wave_next::MARK_PLAYOFF_FIXTURE_MANAGED => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_next::POST_FIXTURE_STATUS_UPDATE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_next::RECOVERY_ROUTE_GRADUAL => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_tiny::IS_MANAGED => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_tiny::TOGGLE_SOUND_MEMORY => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_tiny::STAGE_USES_FINALS_TABLE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_tiny::SECOND_TEAM_IS_HOST => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::SYS_UPCASE => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_tiny::MANAGER_NAME_MEMORY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_tiny::FILL_WORDS => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_tiny::TAKE_POSSESSION => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::PLAY_TUNE_PART => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::SQUAD_ROW_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_tiny::MESSAGE_WAIT_KEY => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::JINGLE_MEMORY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_tiny::RESET_SPRITE_STATE => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::SYS_LONG_TO_DIGITS => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_tiny::CHASE_COUNTDOWN => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tiny::SECOND_SLOT_IN_SIDE => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_tiny::MOVE_BYTE_WRAP => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_tiny::MOVE_WORD_WRAP => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_tiny::COUNTRY_RATING => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_tiny::RESEED => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_tiny::SYS_STR_COMPARE => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_tiny::KIT_COLOURS => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mid::WHISTLE_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mid::COMPUTE_ABILITY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_mid::CHALLENGER_WOULD_FOUL => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_mid::LIVE_LINE_PERFORMANCE_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mid::TAKER_SQUAD_INDEX => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mid::FIND_NEXT_MANAGED_FIXTURE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_mid::BUILD_DRAW_ORDER => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mid::RETIREMENT_NEWS_CHOICE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_mid::TEAM_STRENGTH_GREATER => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_mid::RESTORE_MATCH_PLAYER_STATE => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mid::UPCASE_STRING => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_mid::ASSIGN_START_POSTS => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_mid::SET_PLAYER_TACTICS => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_mid::SYS_STR_COPY => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_geo::ADVANCE_PLAYER_AGE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::NEXT_FIXTURE_IS_TOUR => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::NEWS_HEADING => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_geo::RESET_OWN_TACTICS => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::SET_TEAM_TACTICS => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_geo::COMMENTARY_FOR_RECORD => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_geo::BALL_HOLDER_FARTHER_FLAG => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_geo::ALL_PLAYERS_IN_STATE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::FAILED_QUALIFICATION_NEWS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::APPEND_COUNTRY_FIXTURE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_geo::COMMENTARY_WITH_BOTH_SLOTS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_geo::COMMENTARY_WITH_BALL_SLOT => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_ord::COMPUTER_ORDER => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_ord::AGE_ONE_PLAYER => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::SQUAD_LIST_MEMORY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_ord::TIMED_NOTICE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::SUBSTITUTION_NOTICE_MEMORY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::SAVED_LINE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::WOODWORK_BOUNCE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::ON_TOUR => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_ord::ADD_FIXTURE => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_ord::BOOKING => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::BENCH_BEST_FOR_POSITION => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ord::SELECT_MAN_OF_THE_MATCH => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_tak::SYS_STR_POS => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_tak::MESSAGE_LINE_MEMORY => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: false },
        wave_tak::ASK_DO_YOU_WANT => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_tak::NUMBER_TO_STRING => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tak::BIG_DIGITS_MEMORY => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_tak::SCORE_INTO_BUFFER => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_tak::ADD_FIXTURE_WITH_BONUS => EntryInfo { far: false, pop: 10, return_stack_delta: 0, long: false },
        wave_tak::SQUAD_CHANGE_ALLOWED => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_tak::PITCH_SLOT_OF_PLAYER => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_tak::PICK_MARKER_BY_SKILL => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_tak::TACTICS_PANEL_MEMORY => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_card::PLAYER_CARD_MEMORY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_card::MANAGED_ORDER => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_unpack::UNPACK_SCREEN_RLE | wave_unpack::UNPACK_SCREEN_TO_BUFFER => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_unpack::UNPACK_SCREEN_796A_TO_BACK => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_unpack::UNPACK_SCREEN_ROW_RECORD => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_prompt::CHOOSE_CAPTAIN_OR_TAKER => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_stop::PICK_DEAD_BALL_TAKER => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_stop::BALL_OVER_GOAL_LINE | wave_stop::FOUL_WHISTLE | wave_stop::WALK_PLAYER_OFF | wave_stop::SIDE_MAY_LOSE_A_PLAYER => {
            EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false }
        }
        wave_stop::OFFSIDE => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_stop::MOVE_REFEREE => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_stop::ADJUST_PLAYER_FORM => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_goal::REPICK_KICKOFF_KEEPER | wave_goal::RESET_PITCH_STATES | wave_goal::AFTER_GOAL => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_goal::RECORD_GOAL | wave_goal::COMPUTER_TACTIC_SHIFT => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_goal::GOAL_SCORED | wave_goal::COMPUTER_TACTIC_CHANGE | wave_goal::UPDATE_COMPUTER_TACTICS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_goal_listing::LISTING_B3B7 | wave_goal_listing::LISTING_C01A | wave_goal_listing::LISTING_C0DF => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_view::COMPETITION_HEADER_MEMORY | wave_view::COMPETITION_GROUPS_MEMORY | wave_view_listing::LISTING_883F | wave_view_listing::LISTING_89C1 | wave_view_listing::LISTING_89FE | wave_view_listing::LISTING_91CE | wave_view_listing::LISTING_937C | wave_view_listing::LISTING_8D84 | wave_view_listing::LISTING_9028 | wave_view_listing::LISTING_9509 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_view::GROUP_ROWS_MEMORY | wave_view_listing::LISTING_8A5D => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_view::COMPETITION_STAGE_HEADER_MEMORY => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_view::FIXTURE_ROW_MEMORY | wave_view::COMPETITION_FIXTURE_MEMORY => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_view_listing::LISTING_8CCF => EntryInfo { far: false, pop: 12, return_stack_delta: 0, long: false },
        wave_view_listing::LISTING_5C94 | wave_view_listing::LISTING_5CCB => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_view::COMPETITION_VIEW_MEMORY => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_view::FIXTURE_SCORE_MEMORY => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_match::MATCH_CLOCK | wave_match::MATCH_TICK_LOOP | wave_match::PLAY_MATCH => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_match::RUN_ONE_HALF | wave_match::KICKOFF_SWEEPS | wave_match::START_OF_HALF | wave_match::PRE_HALF_SEQUENCE | wave_match::EXTRA_TIME_FIRST | wave_match::EXTRA_TIME_SECOND | wave_match::REPLAY_NO_BOUNDARY | wave_match::SNAPSHOT_STATE => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_match::SILENT_RESULTS_HEADER => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_match::SILENT_FIXTURE_ROW => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_settle::PREPARE_COMPUTER_SIDES | wave_settle::MATCH_SETUP | wave_settle::SWAP_BENCH_INTO_SLOT => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_settle::FILL_STARTERS_FROM_BENCH | wave_settle::SIMULATE_FIXTURE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_settle::CHOOSE_COMPUTER_LINEUP | wave_settle::RESET_TEAM_TACTICS => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_settle::CREDIT_SILENT_MATCH_SCORERS | wave_settle::PREPARE_UNPLAYED_MATCH | wave_settle::QUICK_RESULT_SILENT | wave_settle::UPDATE_COUNTRY_MATCH_RECORDS | wave_settle::RUN_MATCH => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_condition::FIXTURE_CONFIDENCE_DELTA | wave_condition::DOS_INTR => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_condition::UPDATE_FIXTURE_PLAYER_STATE | wave_condition::RECOVER_FITNESS_ENERGY => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_condition::UPDATE_POOL_PLAYER_STATE => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_condition::ROLL_FITNESS_ENERGY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_condition::SYS_STR_INSERT | wave_condition::SYS_STR_OF_LONG => EntryInfo { far: true, pop: 12, return_stack_delta: 0, long: false },
        wave_press_listing::UNMANAGE_COUNTRY | wave_press_listing::RESULT_COLUMN | wave_press_listing::RECOMMEND_POOL_PLAYER | wave_press_listing::SECONDARY_RESULT_COLUMN | wave_press_listing::RESULT_HEADLINE_AND_SACK | wave_press_listing::STATISTICS_FAN_QUOTE | wave_press_listing::STATISTICS_BOARD_QUOTE | wave_press_listing::HEADLINE_STATISTICS_PAGES => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_press_listing::CROWD_ANIMATION | wave_press_listing::STATISTICS_MANAGER_QUOTE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_press_listing::POST_MATCH_NEWS_AND_SACK => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_newgame::MANAGER_COUNT_MENU | wave_newgame::LOAD_COUNTRIES => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_newgame::OPEN_DATA_FILE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_newgame::LOAD_GOAL_DAT | wave_newgame::INIT_NEW_GAME | wave_newgame::DOS_CLOSE_HANDLE => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_newgame::MAKE_SQUAD => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_newgame::DOS_READ_FILE => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_newgame::DOS_OPEN_FILE_RW => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_season::MAKE_PLAYER => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_season::RECREATE_RETIRED_PLAYER | wave_season::AGE_COUNTRY_SQUAD => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_season::YEARLY_AGEING => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_season::STAGE_NEWS => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_season::STAGE_END => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_retire::RETIREMENT_NEWS | wave_retire::CREATE_MANAGED_REPLACEMENT => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_retire::REPLACE_RETIREE => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_retire::MANAGED_RETIREMENT_SCAN | wave_retire::FINALS_SQUAD_PAGE | wave_retire::FINALS_SQUAD_NEWS => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_retire::RANK_TABLE_INSERT => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_retire::PLAY_ACTION => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_route::NEWS_COMPETITION_RESULT | wave_route::MAYBE_ASK_WATCH_MATCH => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_route::ROUTE_FIXTURE | wave_route::PLAY_ROUND_BODY => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_route::ASK_WATCH_MATCH => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_dead::KEEPER_CLEARANCE | wave_dead::CHECK_WOODWORK | wave_dead::KICK_OFF_TO_CONCEDING_SIDE | wave_dead::ASSIGN_MARKING_SLOTS | wave_dead::DEAD_BALL_THROW_IN | wave_stages::RECOMPUTE_COUNTRY_RANKS | wave_stages::STAGE_QUALIFYING | wave_stages::STAGE_CONTINENTAL_FINALS | wave_stages::STAGE_CONTINENTAL_KNOCKOUT | wave_stages::STAGE_PLAYOFFS | wave_stages::STAGE_WORLD_CUP_GROUPS | wave_stages::STAGE_WORLD_CUP_KNOCKOUT => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_dead::FOUL_OUTCOME_LINE | wave_dead::TACKLE_ROLL | wave_dead::CHALLENGE_FOUL_GATE | wave_dead::CHALLENGE_DUEL | wave_dead::FREE_KICK_TAKER | wave_dead::NEWS_CELEBRATION | wave_stages::WORLD_PLACEMENT_BONUSES | wave_stages::CONTINENT_PLACEMENT_BONUSES | wave_stages::ADD_GROUP_POINTS | wave_stages::MARK_GROUP_FIXTURES | wave_dead_listing::LISTING_72F2 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_dead::KICK_OFF_STATE | wave_dead::MOVE_BALL | wave_dead::KICKOFF_PLACEMENT | wave_dead::THROW_IN_STATE | wave_dead::FREE_KICK_STATE | wave_dead_listing::LISTING_73BA => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_dead::SEED_FROM_REGISTERS => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_724A | wave_screens_listing::LISTING_D733 => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_B19D | wave_screens_listing::LISTING_101A | wave_screens_listing::LISTING_1934 | wave_screens_listing::LISTING_1C85 | wave_screens_listing::LISTING_1D5C | wave_screens_listing::LISTING_793F | wave_screens_listing::LISTING_7A9A | wave_screens_listing::LISTING_0E41 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_1A7D | wave_screens_listing::LISTING_25EA | wave_screens_listing::LISTING_78BA | wave_screens_listing::LISTING_9873 | wave_screens_listing::LISTING_0FB5 => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_715E | wave_screens_listing::LISTING_0D90 => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_721E => EntryInfo { far: false, pop: 8, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_7439 | wave_screens_listing::LISTING_2D15 | wave_screens_listing::LISTING_98C4 => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_68A4 | wave_screens_listing::LISTING_26B9 | wave_screens_listing::LISTING_7BA2 => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_09A0 => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_screens_listing::LISTING_1086 => EntryInfo { far: true, pop: 12, return_stack_delta: 0, long: false },
        wave_stages::SORT_COUNTRIES_BY_POINTS => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_ball::CHECK_SUBSTITUTIONS | wave_ball::RECOMMEND_SQUAD | wave_ball_listing::LISTING_6ECF | wave_menu::LINEUP_MEMORY | wave_menu::DECIDE_PLAYOFF_AGGREGATES => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_ball::WATCHED_FOUL_SEQUENCE | wave_ball::IN_MATCH_MENU | wave_menu::TEAM_PANEL_MEMORY | wave_menu::CYCLE_MARKING | wave_sel::SWAP_PRE_MATCH_SQUAD | wave_sel::SWAP_IN_MATCH | wave_sel::DRAW_POOL_VIEW | wave_sel::OPEN_SELECTION | wave_sel::FIRST_TEAM_VALID => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_menu::SORT_GROUP_TABLE => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_ball::PICK_MARK_TARGET | wave_menu::COUNTRY_NICKNAME | wave_sel::QUICKSORT_WORDS | wave_sel::POOL_QUICKSORT => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_ball::SET_MARKING_WORDS | wave_menu::UPDATE_GROUP_TABLES | wave_sel::SORT_POOL => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_ball::FORMATION_LABEL | wave_menu::EDIT_TEAM_TACTICS | wave_menu::EDIT_POSITION | wave_sel::SELECT_TEAM | wave_sel::SORT_SQUAD_BY_POSITION => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_ball::DUEL_LINE | wave_ball::HANDLE_PLAYER_AT_BALL | wave_menu::SQUAD_SCREEN_MEMORY | wave_menu::EDIT_OWN_TACTICS | wave_menu::SHOW_UPDATED_GROUP_TABLES => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_menu::MANAGER_NAME => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_menu::LIST_SCROLL => EntryInfo { far: true, pop: 12, return_stack_delta: 0, long: false },
        wave_foul::INJURE => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_foul::FOUL_DISPATCH => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_foul::BIND_PITCH_PLAYER | wave_foul::INITIALIZE_PITCH_PLAYER => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_foul::PICK_BEST_BENCH_KEEPER | wave_foul::PICK_BENCH_BY_FORMATION | wave_foul::REFRESH_PITCH_SLOT => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_foul::MAP_BENCH_ROLES => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_foul::SUBSTITUTE_PLAYER => EntryInfo { far: false, pop: 0xA, return_stack_delta: 0, long: false },
        wave_bench::RESORT => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_listing::LISTING_BEC7 | wave_listing::LISTING_C2A8 => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_listing::LISTING_C24D | wave_listing::LISTING_C406 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_listing::LISTING_C48D => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_leaf::NEWS_LEFT | wave_leaf::NEWS_RIGHT => EntryInfo { far: false, pop: 0xC, return_stack_delta: 0, long: false },
        wave_leaf::NEWS_CHAMPIONSHIP | wave_leaf::COUNT_EVENT => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_leaf::STAGE_TOUR_LINE | wave_leaf::PITCH_GLYPH | wave_leaf::SWITCH_TO_QUICK => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_leaf::STR_DELETE => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        real::LOGARITHM | real::EXPONENTIAL => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: false },
        wave_leaf::REFRESH_GLYPHS | wave_leaf::SHOOTOUT_NUMBERS => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        wave_leaf::SUMMARY_BOUNDARY => EntryInfo { far: true, pop: 2, return_stack_delta: 0, long: false },
        wave_pass::PICK_PASS_TARGET | wave_pass::PASS_TO_RECEIVER | wave_pass::PASS_OR_LONG_BALL | wave_pass::CHOOSE_CLEARANCE | wave_pass::DEFLECT_FROM_RECORD
        | wave_pass::LOOSE_BALL_TO_NEAREST => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_pass::MOVE_BALL_TO_SLOT | wave_pass::CLEAR_TO_RANDOM => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_pass::WRITE_SAVE_LINE | wave_pass::DEFLECTION | wave_pass::REACT_OFF_BALL => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_kick::LAUNCH_BALL | wave_kick::SHOT_OR_HEADER => EntryInfo { far: true, pop: 8, return_stack_delta: 0, long: false },
        wave_kick::LONG_BALL_TARGET | wave_kick::CROSS_TO_CANDIDATE | wave_kick::TAKE_HEADER => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_kick::LAUNCH_TO_SLOT | wave_kick::TAKE_SHOT | wave_kick::LONG_KICK_TARGET => EntryInfo { far: true, pop: 6, return_stack_delta: 0, long: false },
        wave_kick::FIND_CROSS_TARGET => EntryInfo { far: false, pop: 6, return_stack_delta: 0, long: false },
        wave_shoot::IN_ATTACK_ZONE => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        wave_shoot::RESTART_SETUP => EntryInfo { far: false, pop: 4, return_stack_delta: 0, long: false },
        wave_shoot::SHOOTOUT_KICK => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        wave_shoot::ADVANCE_UNAVAILABLE_BALL_SLOT | wave_shoot::SETUP_SCREEN | wave_shoot::SHOOTOUT => {
            EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false }
        }
        probe::PROBE_LONG => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: true },
        probe::PROBE_DELTA => EntryInfo { far: false, pop: 4, return_stack_delta: 2, long: false },
        probe::PROBE_STRINGS | probe::PROBE_STORES => EntryInfo { far: false, pop: 0, return_stack_delta: 0, long: false },
        pilot_quick::LISTING_D5C1 => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        pilot_rare::LISTING_7B77 => EntryInfo { far: true, pop: 4, return_stack_delta: 0, long: false },
        holder::HOLDER_ACTION_CHOICE | holder::ENERGY_CHANCE_BRANCH => EntryInfo { far: false, pop: 2, return_stack_delta: 0, long: false },
        rtl::SYS_LONG_DIV => EntryInfo { far: true, pop: 0, return_stack_delta: 0, long: true },
        rtl::WRAP_ADD_IN_RANGE => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: true },
        rtl::WRAP_ADD_IN_RANGE_BYTE => EntryInfo { far: true, pop: 10, return_stack_delta: 0, long: false },
        _ if goal2_core::kernels::entry(address).is_some() => goal2_core::kernels::entry(address).unwrap(),
        _ => {
            let ret = restarts::ENTRIES.iter().find(|(a, _)| *a == address).unwrap_or_else(|| panic!("no routine {address}")).1;
            let far = ret.starts_with("retf");
            let pop = ret.split_whitespace().nth(1).map(|n| n.parse().unwrap()).unwrap_or(0);
            EntryInfo { far, pop, return_stack_delta: 0, long: false }
        }
    }
}

fn routine<'a, H: Machine + 'a>(address: &str, cx: &'a Cx<H>, variant: Option<&'a str>) -> Routine<'a, H> {
    match address {
        real::ADD => Box::pin(async move { real::real_add(&mut *cx.h()) }),
        real::MULTIPLY => Box::pin(async move { real::real_multiply(&mut *cx.h()) }),
        real::DIVIDE => Box::pin(async move { real::real_divide(&mut *cx.h()) }),
        real::LONG_TO_REAL => Box::pin(async move { real::long_to_real(&mut *cx.h()) }),
        real::REAL_TO_LONG => Box::pin(async move { real::real_to_long(&mut *cx.h()) }),
        dos::DOS_MSDOS => Box::pin(dos::dos_msdos(cx)),
        probe::PROBE_LONG => Box::pin(probe::probe_long(cx)),
        wave_rt::SYS_MOVE => Box::pin(async move { wave_rt::sys_move(&mut *cx.h()) }),
        wave_rt::SYS_SET_COMPACT => Box::pin(async move { wave_rt::sys_set_compact(&mut *cx.h()) }),
        wave_rt::RANDOM_IS_ONE => Box::pin(async move { wave_rt::random_is_one(&mut *cx.h()) }),
        wave_rt::SKILL_DRAW_PASSES => Box::pin(wave_rt::skill_draw_passes(cx)),
        wave_match::MATCH_CLOCK => Box::pin(wave_match::match_clock(cx, variant.unwrap_or(""))),
        wave_match::MATCH_TICK_LOOP => Box::pin(wave_match::match_tick_loop(cx)),
        wave_match::RUN_ONE_HALF => Box::pin(wave_match::run_one_half(cx)),
        wave_match::KICKOFF_SWEEPS => Box::pin(wave_match::kickoff_sweeps(cx)),
        wave_match::START_OF_HALF => Box::pin(wave_match::start_of_half(cx)),
        wave_match::PRE_HALF_SEQUENCE => Box::pin(wave_match::pre_half_sequence(cx)),
        wave_match::PLAY_MATCH => Box::pin(wave_match::play_match(cx)),
        wave_match::EXTRA_TIME_FIRST => Box::pin(wave_match::extra_time_first(cx, variant.unwrap_or(""))),
        wave_match::EXTRA_TIME_SECOND => Box::pin(wave_match::extra_time_second(cx)),
        wave_match::REPLAY_NO_BOUNDARY => Box::pin(wave_match::replay_no_boundary(cx, variant.unwrap_or(""))),
        wave_match::SNAPSHOT_STATE => Box::pin(wave_match::snapshot_state(cx, variant.unwrap_or(""))),
        wave_match::SILENT_RESULTS_HEADER => Box::pin(wave_match::silent_results_header(cx)),
        wave_match::SILENT_FIXTURE_ROW => Box::pin(wave_match::silent_fixture_row(cx)),
        wave_settle::PREPARE_COMPUTER_SIDES => Box::pin(wave_settle::prepare_computer_sides(cx)),
        wave_settle::MATCH_SETUP => Box::pin(wave_settle::match_setup(cx, variant.unwrap_or(""))),
        wave_settle::SWAP_BENCH_INTO_SLOT => Box::pin(wave_settle::swap_bench_into_slot(cx)),
        wave_settle::FILL_STARTERS_FROM_BENCH => Box::pin(wave_settle::fill_starters_from_bench(cx)),
        wave_settle::CHOOSE_COMPUTER_LINEUP => Box::pin(wave_settle::choose_computer_lineup(cx)),
        wave_settle::SIMULATE_FIXTURE => Box::pin(wave_settle::simulate_fixture(cx)),
        wave_settle::CREDIT_SILENT_MATCH_SCORERS => Box::pin(wave_settle::credit_silent_match_scorers(cx, variant.unwrap_or(""))),
        wave_settle::PREPARE_UNPLAYED_MATCH => Box::pin(wave_settle::prepare_unplayed_match(cx)),
        wave_settle::QUICK_RESULT_SILENT => Box::pin(wave_settle::quick_result_silent(cx, variant.unwrap_or(""))),
        wave_settle::RESET_TEAM_TACTICS => Box::pin(wave_settle::reset_team_tactics(cx)),
        wave_settle::UPDATE_COUNTRY_MATCH_RECORDS => Box::pin(wave_settle::update_country_match_records(cx, variant.unwrap_or(""))),
        wave_settle::RUN_MATCH => Box::pin(wave_settle::run_match(cx)),
        wave_condition::FIXTURE_CONFIDENCE_DELTA => Box::pin(wave_condition::fixture_confidence_delta(cx)),
        wave_condition::UPDATE_FIXTURE_PLAYER_STATE => Box::pin(wave_condition::update_fixture_player_state(cx)),
        wave_condition::UPDATE_POOL_PLAYER_STATE => Box::pin(wave_condition::update_pool_player_state(cx)),
        wave_condition::ROLL_FITNESS_ENERGY => Box::pin(wave_condition::roll_fitness_energy(cx, variant.unwrap_or(""))),
        wave_condition::RECOVER_FITNESS_ENERGY => Box::pin(wave_condition::recover_fitness_energy(cx, variant.unwrap_or(""))),
        wave_condition::DOS_INTR => Box::pin(wave_condition::dos_intr(cx)),
        wave_condition::SYS_STR_INSERT => Box::pin(async move { wave_condition::sys_str_insert(&mut *cx.h()) }),
        wave_condition::SYS_STR_OF_LONG => Box::pin(async move { wave_condition::sys_str_of_long(&mut *cx.h()) }),
        wave_press_listing::UNMANAGE_COUNTRY => Box::pin(wave_press_listing::unmanage_country(cx, variant.unwrap_or(""))),
        wave_press_listing::CROWD_ANIMATION => Box::pin(wave_press_listing::crowd_animation(cx, variant.unwrap_or(""))),
        wave_press_listing::RESULT_COLUMN => Box::pin(wave_press_listing::result_column(cx, variant.unwrap_or(""))),
        wave_press_listing::RECOMMEND_POOL_PLAYER => Box::pin(wave_press_listing::recommend_pool_player(cx, variant.unwrap_or(""))),
        wave_press_listing::SECONDARY_RESULT_COLUMN => Box::pin(wave_press_listing::secondary_result_column(cx, variant.unwrap_or(""))),
        wave_press_listing::RESULT_HEADLINE_AND_SACK => Box::pin(wave_press_listing::result_headline_and_sack(cx, variant.unwrap_or(""))),
        wave_press_listing::STATISTICS_FAN_QUOTE => Box::pin(wave_press_listing::statistics_fan_quote(cx, variant.unwrap_or(""))),
        wave_press_listing::STATISTICS_MANAGER_QUOTE => Box::pin(wave_press_listing::statistics_manager_quote(cx, variant.unwrap_or(""))),
        wave_press_listing::STATISTICS_BOARD_QUOTE => Box::pin(wave_press_listing::statistics_board_quote(cx, variant.unwrap_or(""))),
        wave_press_listing::HEADLINE_STATISTICS_PAGES => Box::pin(wave_press_listing::headline_statistics_pages(cx, variant.unwrap_or(""))),
        wave_press_listing::POST_MATCH_NEWS_AND_SACK => Box::pin(wave_press_listing::post_match_news_and_sack(cx, variant.unwrap_or(""))),
        wave_newgame::MANAGER_COUNT_MENU => Box::pin(wave_newgame::manager_count_menu(cx)),
        wave_newgame::OPEN_DATA_FILE => Box::pin(wave_newgame::open_data_file(cx)),
        wave_newgame::LOAD_GOAL_DAT => Box::pin(wave_newgame::load_goal_dat(cx)),
        wave_newgame::MAKE_SQUAD => Box::pin(wave_newgame::make_squad(cx)),
        wave_newgame::LOAD_COUNTRIES => Box::pin(wave_newgame::load_countries(cx)),
        wave_newgame::INIT_NEW_GAME => Box::pin(wave_newgame::init_new_game(cx)),
        wave_newgame::DOS_CLOSE_HANDLE => Box::pin(async move { wave_newgame::dos_close_handle(&mut *cx.h()) }),
        wave_newgame::DOS_READ_FILE => Box::pin(async move { wave_newgame::dos_read_file(&mut *cx.h()) }),
        wave_newgame::DOS_OPEN_FILE_RW => Box::pin(async move { wave_newgame::dos_open_file_rw(&mut *cx.h()) }),
        wave_season::MAKE_PLAYER => Box::pin(wave_season::make_player(cx)),
        wave_season::RECREATE_RETIRED_PLAYER => Box::pin(wave_season::recreate_retired_player(cx, variant.unwrap_or(""))),
        wave_season::AGE_COUNTRY_SQUAD => Box::pin(wave_season::age_country_squad(cx)),
        wave_season::YEARLY_AGEING => Box::pin(wave_season::yearly_ageing(cx, variant.unwrap_or(""))),
        wave_season::STAGE_NEWS => Box::pin(wave_season::stage_news(cx, variant.unwrap_or(""))),
        wave_season::STAGE_END => Box::pin(wave_season::stage_end(cx, variant.unwrap_or(""))),
        wave_retire::RETIREMENT_NEWS => Box::pin(wave_retire::retirement_news(cx, variant.unwrap_or(""))),
        wave_retire::CREATE_MANAGED_REPLACEMENT => Box::pin(wave_retire::create_managed_replacement(cx, variant.unwrap_or(""))),
        wave_retire::REPLACE_RETIREE => Box::pin(wave_retire::replace_retiree(cx, variant.unwrap_or(""))),
        wave_retire::MANAGED_RETIREMENT_SCAN => Box::pin(wave_retire::managed_retirement_scan(cx, variant.unwrap_or(""))),
        wave_retire::RANK_TABLE_INSERT => Box::pin(wave_retire::rank_table_insert(cx, variant.unwrap_or(""))),
        wave_retire::FINALS_SQUAD_PAGE => Box::pin(wave_retire::finals_squad_page(cx, variant.unwrap_or(""))),
        wave_retire::FINALS_SQUAD_NEWS => Box::pin(wave_retire::finals_squad_news(cx, variant.unwrap_or(""))),
        wave_retire::PLAY_ACTION => Box::pin(wave_retire::play_action(cx, variant.unwrap_or(""))),
        wave_route::NEWS_COMPETITION_RESULT => Box::pin(wave_route::news_competition_result(cx, variant.unwrap_or(""))),
        wave_route::MAYBE_ASK_WATCH_MATCH => Box::pin(wave_route::maybe_ask_watch_match(cx)),
        wave_route::ROUTE_FIXTURE => Box::pin(wave_route::route_fixture(cx, variant.unwrap_or(""))),
        wave_route::PLAY_ROUND_BODY => Box::pin(wave_route::play_round_body(cx)),
        wave_route::ASK_WATCH_MATCH => Box::pin(wave_route::ask_watch_match(cx)),
        wave_ui::WAIT_KEY_IN_SET => Box::pin(wave_ui::wait_key_in_set(cx)),
        wave_ui::MENU_READ_MOVE => Box::pin(wave_ui::menu_read_move(cx)),
        wave_ui::SUBSTITUTION_INSTRUCTIONS => Box::pin(wave_ui::substitution_instructions(cx)),
        wave_ui::NEWS_KEY_WAIT => Box::pin(wave_ui::news_key_wait(cx)),
        wave_news::CENTER_TEXT => Box::pin(wave_news::center_text(cx, variant)),
        wave_news::MANAGER_QUOTE => Box::pin(wave_news::manager_quote(cx)),
        wave_news::PLAYER_NAME => Box::pin(wave_news::player_name(cx)),
        wave_news::SENT_OFF_NAME => Box::pin(wave_news::sent_off_name(cx)),
        wave_news::OPPONENT_OUTCLASSED => Box::pin(wave_news::opponent_outclassed(cx)),
        wave_news::OWN_SIDE_COMPETITIVE => Box::pin(wave_news::own_side_competitive(cx)),
        wave_news::MANAGER_NAME => Box::pin(wave_news::manager_name(cx)),
        wave_news::OPPONENT_NAME => Box::pin(wave_news::opponent_name(cx)),
        wave_news::OWN_NAME => Box::pin(wave_news::own_name(cx)),
        wave_news::MANAGER_SACK_SCORE => Box::pin(wave_news::manager_sack_score(cx)),
        wave_news::RED_CARD_HEADLINE => Box::pin(wave_news::red_card_headline(cx)),
        wave_news::OWN_STATS_AHEAD => Box::pin(wave_news::own_stats_ahead(cx)),
        wave_news::RESULT_HEADINGS => Box::pin(wave_news::result_headings(cx)),
        wave_news::FAN_QUOTE => Box::pin(wave_news::fan_quote(cx)),
        wave_news::MANAGER_QUOTE_AT_PARENT_ROW => Box::pin(wave_news::manager_quote_at_parent_row(cx)),
        wave_news::BOARD_QUOTE => Box::pin(wave_news::board_quote(cx)),
        wave_news::EXCESSIVE_FOULS => Box::pin(async move { wave_news::excessive_fouls(&mut *cx.h()) }),
        wave_small::UNION_SETS => Box::pin(async move { wave_small::union_sets(&mut *cx.h()) }),
        wave_small::EXPAND_SMALL_SET => Box::pin(async move { wave_small::expand_small_set(&mut *cx.h()) }),
        wave_small::SET_INCLUDE_BIT => Box::pin(async move { wave_small::set_include_bit(&mut *cx.h()) }),
        wave_small::SET_EXCLUDE_BIT => Box::pin(async move { wave_small::set_exclude_bit(&mut *cx.h()) }),
        wave_small::SET_ASSIGN_BIT => Box::pin(async move { wave_small::set_assign_bit(&mut *cx.h()) }),
        wave_small::SET_TOGGLE_BIT => Box::pin(async move { wave_small::set_toggle_bit(&mut *cx.h()) }),
        wave_small::SWAP_BYTES => Box::pin(async move { wave_small::swap_bytes(&mut *cx.h()) }),
        wave_small::SYS_CHAR_TO_STR => Box::pin(async move { wave_small::sys_char_to_str(&mut *cx.h()) }),
        wave_small::MOVE_BYTE_CLAMP => Box::pin(async move { wave_small::move_byte_clamp(&mut *cx.h()) }),
        wave_small::MOVE_WORD_CLAMP => Box::pin(async move { wave_small::move_word_clamp(&mut *cx.h()) }),
        wave_small::SET_LIST_PAIR => Box::pin(async move { wave_small::set_list_pair(&mut *cx.h()) }),
        wave_small::INCREMENT_STREAK => Box::pin(async move { wave_small::increment_streak(&mut *cx.h()) }),
        wave_small::CLEAR_STREAK => Box::pin(async move { wave_small::clear_streak(&mut *cx.h()) }),
        wave_small::COUNT_ON_TARGET => Box::pin(async move { wave_small::count_on_target(&mut *cx.h()) }),
        wave_small::POOL_SELECTION_INDEX => Box::pin(async move { wave_small::pool_selection_index(&mut *cx.h()) }),
        wave_small::SPEAKER_ON_MEMORY => Box::pin(async move { wave_small::speaker_on_memory(&mut *cx.h()) }),
        wave_small::CLAMP_INT => Box::pin(async move { wave_small::clamp_int(&mut *cx.h(), variant) }),
        wave_small::ATTRIBUTE_CELLS => Box::pin(async move { wave_small::attribute_cells(&mut *cx.h(), variant) }),
        wave_small::DELAY_FRAME_MEMORY => Box::pin(async move { wave_small::delay_frame_memory(&mut *cx.h(), variant) }),
        wave_mix::SHAREWARE_LIMIT_REACHED => Box::pin(async move { wave_mix::shareware_limit_reached(&mut *cx.h()) }),
        wave_mix::RAISE_SPEED => Box::pin(async move { wave_mix::raise_speed(&mut *cx.h()) }),
        wave_mix::CONTINENT_ORDER_OFFSET => Box::pin(async move { wave_mix::continent_order_offset(&mut *cx.h()) }),
        wave_mix::PITCH => Box::pin(async move { wave_mix::pitch(&mut *cx.h()) }),
        wave_mix::DESTINATION => Box::pin(async move { wave_mix::destination(&mut *cx.h()) }),
        wave_mix::SELECTED_POINTER => Box::pin(async move { wave_mix::selected_pointer(&mut *cx.h()) }),
        wave_mix::FIXTURE_ABSOLUTE_MARGIN => Box::pin(async move { wave_mix::fixture_absolute_margin(&mut *cx.h()) }),
        wave_mix::INIT_POINT_RECORD => Box::pin(async move { wave_mix::init_point_record(&mut *cx.h()) }),
        wave_mix::FRIENDLY_CONTINENTS_DIFFER => Box::pin(async move { wave_mix::friendly_continents_differ(&mut *cx.h()) }),
        wave_mix::DIGIT_VERTICAL_MEMORY => Box::pin(async move { wave_mix::digit_vertical_memory(&mut *cx.h(), variant) }),
        wave_mix::RETIREMENT_TEST => Box::pin(async move { wave_mix::retirement_test(&mut *cx.h(), variant) }),
        wave_mix::DRAW_INITIAL => Box::pin(wave_mix::draw_initial(cx)),
        wave_mix::SHOW_MESSAGE_8304 => Box::pin(wave_mix::show_message_8304(cx)),
        wave_mix::UNPACK_SCREEN_7AEC => Box::pin(wave_mix::unpack_screen_7aec(cx)),
        wave_mix::NEWS_BACKGROUND => Box::pin(wave_mix::news_background(cx)),
        wave_mix::SELECTED_INDEX => Box::pin(wave_mix::selected_index(cx)),
        wave_mix::ROLL_PEAK_AGE => Box::pin(wave_mix::roll_peak_age(cx)),
        wave_mix::NEXT_POSITION => Box::pin(wave_mix::next_position(cx)),
        wave_mix::MESSAGE_IF_FLAG => Box::pin(wave_mix::message_if_flag(cx)),
        wave_mix::RESULT_NEEDS_WINNER => Box::pin(wave_mix::result_needs_winner(cx)),
        wave_mix::SUMMARY_STATISTIC_BAR => Box::pin(wave_mix::summary_statistic_bar(cx)),
        wave_mix::HIGHLIGHT_MEMORY => Box::pin(wave_mix::highlight_memory(cx, variant)),
        wave_mix::SAVE_PITCH_COPY => Box::pin(wave_mix::save_pitch_copy(cx, variant)),
        wave_mix::MARK_TEXT_MEMORY => Box::pin(wave_mix::mark_text_memory(cx, variant)),
        wave_more::FILL_PITCH_STATE => Box::pin(async move { wave_more::fill_pitch_state(&mut *cx.h()) }),
        wave_more::ON_PITCH_WIDE => Box::pin(async move { wave_more::on_pitch_wide(&mut *cx.h()) }),
        wave_more::INIT_BALL_RECORD => Box::pin(async move { wave_more::init_ball_record(&mut *cx.h()) }),
        wave_more::MOVE_BYTES => Box::pin(async move { wave_more::move_bytes(&mut *cx.h()) }),
        wave_more::ADD_MANAGER_DELTA => Box::pin(async move { wave_more::add_manager_delta(&mut *cx.h()) }),
        wave_more::SQUAD_SLOT_OF_PLAYER => Box::pin(async move { wave_more::squad_slot_of_player(&mut *cx.h()) }),
        wave_more::IN_PENALTY_STRIP => Box::pin(async move { wave_more::in_penalty_strip(&mut *cx.h(), variant) }),
        wave_more::ADJUST_PLAYER_CONFIDENCE => Box::pin(async move { wave_more::adjust_player_confidence(&mut *cx.h(), variant) }),
        wave_more::DEFENDING_KEEPER_IN_STATE13 => Box::pin(wave_more::defending_keeper_in_state13(cx)),
        wave_more::KIND_TITLE => Box::pin(wave_more::kind_title(cx)),
        wave_more::WAIT_OR_KEY => Box::pin(wave_more::wait_or_key(cx)),
        wave_more::FIXTURE_KIND_IN_RESULT_SET => Box::pin(wave_more::fixture_kind_in_result_set(cx)),
        wave_more::FORCE_TACTIC4_OFF => Box::pin(wave_more::force_tactic4_off(cx)),
        wave_more::COUNTRY_COLOUR => Box::pin(wave_more::country_colour(cx)),
        wave_more::PLAYER_NAME_COLOUR => Box::pin(wave_more::player_name_colour(cx)),
        wave_more::PLAYER_NAME => Box::pin(wave_more::player_name(cx)),
        wave_more::SWAP_SQUAD_SLOTS => Box::pin(wave_more::swap_squad_slots(cx)),
        wave_more::RESET_OFFSIDE_LINE => Box::pin(wave_more::reset_offside_line(cx)),
        wave_more::FULLTIME_SWEEPS => Box::pin(wave_more::fulltime_sweeps(cx)),
        wave_next::SET_MANAGER_GROUPS => Box::pin(async move { wave_next::set_manager_groups(&mut *cx.h(), variant) }),
        wave_next::RANK_WITHIN_CONTINENT => Box::pin(async move { wave_next::rank_within_continent(&mut *cx.h()) }),
        wave_next::ADD_PLACEMENT_BONUS => Box::pin(async move { wave_next::add_placement_bonus(&mut *cx.h(), variant) }),
        wave_next::MARK_PLAYOFF_FIXTURE_MANAGED => Box::pin(async move { wave_next::mark_playoff_fixture_managed(&mut *cx.h(), variant) }),
        wave_next::SAVE_BOTTOM_LINE => Box::pin(wave_next::save_bottom_line(cx, variant)),
        wave_next::RESTORE_BOTTOM_LINE => Box::pin(wave_next::restore_bottom_line(cx, variant)),
        wave_next::PERFORMANCE_TEXT_STATE => Box::pin(wave_next::performance_text_state(cx, variant)),
        wave_next::PLAYER_NAME_MEMORY => Box::pin(wave_next::player_name_memory(cx, variant)),
        wave_next::COUNTRY_NAME_MEMORY => Box::pin(wave_next::country_name_memory(cx, variant)),
        wave_next::COUNTRY_NAME_RIGHT_MEMORY => Box::pin(wave_next::country_name_right_memory(cx, variant)),
        wave_next::MARK_ROW_MEMORY => Box::pin(wave_next::mark_row_memory(cx, variant)),
        wave_next::NOTE_MEMORY => Box::pin(wave_next::note_memory(cx, variant)),
        wave_next::ASK_YES_NO => Box::pin(wave_next::ask_yes_no(cx)),
        wave_next::EDIT_PLAYER_NAME => Box::pin(wave_next::edit_player_name(cx)),
        wave_next::RESET_OFFSIDE_LINES => Box::pin(wave_next::reset_offside_lines(cx)),
        wave_next::BEGIN_CHASE => Box::pin(wave_next::begin_chase(cx, variant)),
        wave_next::BEST_LEADER_AVAILABLE => Box::pin(wave_next::best_leader_available(cx)),
        wave_next::PICK_UNRETIRED_PLAYER => Box::pin(wave_next::pick_unretired_player(cx, variant)),
        wave_next::HOST_COUNTRY => Box::pin(wave_next::host_country(cx)),
        wave_next::POST_FIXTURE_STATUS_UPDATE => Box::pin(wave_next::post_fixture_status_update(cx)),
        wave_next::RECOVERY_ROUTE_GRADUAL => Box::pin(wave_next::recovery_route_gradual(cx)),
        wave_tiny::IS_MANAGED => Box::pin(async move { wave_tiny::is_managed(&mut *cx.h()) }),
        wave_tiny::TOGGLE_SOUND_MEMORY => Box::pin(wave_tiny::toggle_sound_memory(cx)),
        wave_tiny::STAGE_USES_FINALS_TABLE => Box::pin(wave_tiny::stage_uses_finals_table(cx)),
        wave_tiny::SECOND_TEAM_IS_HOST => Box::pin(wave_tiny::second_team_is_host(cx)),
        wave_tiny::SYS_UPCASE => Box::pin(async move { wave_tiny::sys_upcase(&mut *cx.h()) }),
        wave_tiny::MANAGER_NAME_MEMORY => Box::pin(wave_tiny::manager_name_memory(cx, variant)),
        wave_tiny::FILL_WORDS => Box::pin(async move { wave_tiny::fill_words(&mut *cx.h()) }),
        wave_tiny::TAKE_POSSESSION => Box::pin(async move { wave_tiny::take_possession(&mut *cx.h()) }),
        wave_tiny::PLAY_TUNE_PART => Box::pin(wave_tiny::play_tune_part(cx)),
        wave_tiny::SQUAD_ROW_MEMORY => Box::pin(wave_tiny::squad_row_memory(cx, variant)),
        wave_tiny::MESSAGE_WAIT_KEY => Box::pin(wave_tiny::message_wait_key(cx)),
        wave_tiny::JINGLE_MEMORY => Box::pin(wave_tiny::jingle_memory(cx, variant)),
        wave_tiny::RESET_SPRITE_STATE => Box::pin(wave_tiny::reset_sprite_state(cx, variant)),
        wave_tiny::SYS_LONG_TO_DIGITS => Box::pin(async move { wave_tiny::sys_long_to_digits(&mut *cx.h()) }),
        wave_tiny::CHASE_COUNTDOWN => Box::pin(wave_tiny::chase_countdown(cx, variant)),
        wave_tiny::SECOND_SLOT_IN_SIDE => Box::pin(async move { wave_tiny::second_slot_in_side(&mut *cx.h(), variant) }),
        wave_tiny::MOVE_BYTE_WRAP => Box::pin(wave_tiny::move_byte_wrap(cx)),
        wave_tiny::MOVE_WORD_WRAP => Box::pin(wave_tiny::move_word_wrap(cx)),
        wave_tiny::COUNTRY_RATING => Box::pin(async move { wave_tiny::country_rating(&mut *cx.h()) }),
        wave_tiny::RESEED => Box::pin(wave_tiny::reseed(cx, variant)),
        wave_tiny::SYS_STR_COMPARE => Box::pin(async move { wave_tiny::sys_str_compare(&mut *cx.h()) }),
        wave_tiny::KIT_COLOURS => Box::pin(async move { wave_tiny::kit_colours(&mut *cx.h()) }),
        wave_mid::WHISTLE_MEMORY => Box::pin(wave_mid::whistle_memory(cx, variant)),
        wave_mid::COMPUTE_ABILITY => Box::pin(async move { wave_mid::compute_ability(&mut *cx.h()) }),
        wave_mid::CHALLENGER_WOULD_FOUL => Box::pin(wave_mid::challenger_would_foul(cx)),
        wave_mid::LIVE_LINE_PERFORMANCE_MEMORY => Box::pin(wave_mid::live_line_performance_memory(cx, variant)),
        wave_mid::TAKER_SQUAD_INDEX => Box::pin(async move { wave_mid::taker_squad_index(&mut *cx.h()) }),
        wave_mid::FIND_NEXT_MANAGED_FIXTURE => Box::pin(async move { wave_mid::find_next_managed_fixture(&mut *cx.h(), variant) }),
        wave_mid::BUILD_DRAW_ORDER => Box::pin(wave_mid::build_draw_order(cx)),
        wave_mid::RETIREMENT_NEWS_CHOICE => Box::pin(wave_mid::retirement_news_choice(cx, variant)),
        wave_mid::TEAM_STRENGTH_GREATER => Box::pin(wave_mid::team_strength_greater(cx)),
        wave_mid::RESTORE_MATCH_PLAYER_STATE => Box::pin(async move { wave_mid::restore_match_player_state(&mut *cx.h(), variant) }),
        wave_mid::UPCASE_STRING => Box::pin(async move { wave_mid::upcase_string(&mut *cx.h()) }),
        wave_mid::ASSIGN_START_POSTS => Box::pin(async move { wave_mid::assign_start_posts(&mut *cx.h()) }),
        wave_mid::SET_PLAYER_TACTICS => Box::pin(wave_mid::set_player_tactics(cx, variant)),
        wave_mid::SYS_STR_COPY => Box::pin(async move { wave_mid::sys_str_copy(&mut *cx.h()) }),
        wave_geo::ADVANCE_PLAYER_AGE => Box::pin(wave_geo::advance_player_age(cx, variant)),
        wave_geo::NEXT_FIXTURE_IS_TOUR => Box::pin(wave_geo::next_fixture_is_tour(cx)),
        wave_geo::NEWS_HEADING => Box::pin(wave_geo::news_heading(cx)),
        wave_geo::RESET_OWN_TACTICS => Box::pin(wave_geo::reset_own_tactics(cx)),
        wave_geo::SET_TEAM_TACTICS => Box::pin(wave_geo::set_team_tactics(cx)),
        wave_geo::COMMENTARY_FOR_RECORD => Box::pin(wave_geo::commentary_for_record(cx, variant)),
        wave_geo::BALL_HOLDER_FARTHER_FLAG => Box::pin(async move { wave_geo::ball_holder_farther_flag(&mut *cx.h()) }),
        wave_geo::ALL_PLAYERS_IN_STATE => Box::pin(wave_geo::all_players_in_state(cx)),
        wave_geo::FAILED_QUALIFICATION_NEWS => Box::pin(wave_geo::failed_qualification_news(cx, variant)),
        wave_geo::APPEND_COUNTRY_FIXTURE => Box::pin(wave_geo::append_country_fixture(cx, variant)),
        wave_geo::COMMENTARY_WITH_BOTH_SLOTS => Box::pin(wave_geo::commentary_with_both_slots(cx, variant)),
        wave_geo::COMMENTARY_WITH_BALL_SLOT => Box::pin(wave_geo::commentary_with_ball_slot(cx, variant)),
        wave_ord::COMPUTER_ORDER => Box::pin(wave_ord::computer_order(cx)),
        wave_ord::AGE_ONE_PLAYER => Box::pin(wave_ord::age_one_player(cx, variant)),
        wave_ord::SQUAD_LIST_MEMORY => Box::pin(wave_ord::squad_list_memory(cx, variant)),
        wave_ord::TIMED_NOTICE => Box::pin(wave_ord::timed_notice(cx)),
        wave_ord::SUBSTITUTION_NOTICE_MEMORY => Box::pin(wave_ord::substitution_notice_memory(cx, variant)),
        wave_ord::SAVED_LINE => Box::pin(wave_ord::saved_line(cx)),
        wave_ord::WOODWORK_BOUNCE => Box::pin(wave_ord::woodwork_bounce(cx)),
        wave_ord::ON_TOUR => Box::pin(wave_ord::on_tour(cx)),
        wave_ord::ADD_FIXTURE => Box::pin(wave_ord::add_fixture(cx, variant)),
        wave_ord::BOOKING => Box::pin(wave_ord::booking(cx)),
        wave_ord::BENCH_BEST_FOR_POSITION => Box::pin(wave_ord::bench_best_for_position(cx, variant)),
        wave_ord::SELECT_MAN_OF_THE_MATCH => Box::pin(wave_ord::select_man_of_the_match(cx, variant)),
        wave_tak::SYS_STR_POS => Box::pin(async move { wave_tak::sys_str_pos(&mut *cx.h()) }),
        wave_tak::MESSAGE_LINE_MEMORY => Box::pin(wave_tak::message_line_memory(cx, variant)),
        wave_tak::ASK_DO_YOU_WANT => Box::pin(wave_tak::ask_do_you_want(cx)),
        wave_tak::NUMBER_TO_STRING => Box::pin(async move { wave_tak::number_to_string(&mut *cx.h()) }),
        wave_tak::BIG_DIGITS_MEMORY => Box::pin(wave_tak::big_digits_memory(cx, variant)),
        wave_tak::SCORE_INTO_BUFFER => Box::pin(wave_tak::score_into_buffer(cx, variant)),
        wave_tak::ADD_FIXTURE_WITH_BONUS => Box::pin(wave_tak::add_fixture_with_bonus(cx, variant)),
        wave_tak::SQUAD_CHANGE_ALLOWED => Box::pin(wave_tak::squad_change_allowed(cx)),
        wave_tak::PITCH_SLOT_OF_PLAYER => Box::pin(async move { wave_tak::pitch_slot_of_player(&mut *cx.h()) }),
        wave_tak::PICK_MARKER_BY_SKILL => Box::pin(wave_tak::pick_marker_by_skill(cx)),
        wave_tak::TACTICS_PANEL_MEMORY => Box::pin(wave_tak::tactics_panel_memory(cx, variant)),
        wave_card::PLAYER_CARD_MEMORY => Box::pin(wave_card::player_card_memory(cx, variant)),
        wave_card::MANAGED_ORDER => Box::pin(wave_card::managed_order(cx, variant)),
        wave_shoot::ADVANCE_UNAVAILABLE_BALL_SLOT => Box::pin(wave_shoot::advance_unavailable_ball_slot(cx)),
        wave_shoot::IN_ATTACK_ZONE => Box::pin(wave_shoot::in_attack_zone(cx, variant)),
        wave_shoot::RESTART_SETUP => Box::pin(wave_shoot::restart_setup(cx)),
        wave_shoot::SHOOTOUT_KICK => Box::pin(wave_shoot::shootout_kick(cx)),
        wave_shoot::SETUP_SCREEN => Box::pin(wave_shoot::setup_screen(cx)),
        wave_shoot::SHOOTOUT => Box::pin(wave_shoot::shootout(cx)),
        wave_goal::REPICK_KICKOFF_KEEPER => Box::pin(wave_goal::repick_kickoff_keeper(cx)),
        wave_goal::RECORD_GOAL => Box::pin(wave_goal::record_goal(cx)),
        wave_goal::RESET_PITCH_STATES => Box::pin(wave_goal::reset_pitch_states(cx)),
        wave_goal::AFTER_GOAL => Box::pin(wave_goal::after_goal(cx, variant)),
        wave_goal::GOAL_SCORED => Box::pin(wave_goal::goal_scored(cx)),
        wave_goal::COMPUTER_TACTIC_CHANGE => Box::pin(wave_goal::computer_tactic_change(cx)),
        wave_goal::COMPUTER_TACTIC_SHIFT => Box::pin(wave_goal::computer_tactic_shift(cx)),
        wave_goal::UPDATE_COMPUTER_TACTICS => Box::pin(wave_goal::update_computer_tactics(cx, variant)),
        wave_goal_listing::LISTING_B3B7 => Box::pin(wave_goal_listing::listing_0791_b3b7(cx)),
        wave_goal_listing::LISTING_C01A => Box::pin(wave_goal_listing::listing_0791_c01a(cx)),
        wave_goal_listing::LISTING_C0DF => Box::pin(wave_goal_listing::listing_0791_c0df(cx)),
        // T67: a listing's `omit` variant returns at once, as its port does
        wave_view_listing::LISTING_5C94 | wave_view_listing::LISTING_5CCB | wave_view_listing::LISTING_883F | wave_view_listing::LISTING_89C1 | wave_view_listing::LISTING_89FE | wave_view_listing::LISTING_8A5D | wave_view_listing::LISTING_8CCF | wave_view_listing::LISTING_91CE | wave_view_listing::LISTING_937C | wave_view_listing::LISTING_8D84 | wave_view_listing::LISTING_9028 | wave_view_listing::LISTING_9509
            if variant.is_some() => Box::pin(async { Ok(None) }),
        wave_view_listing::LISTING_5C94 => Box::pin(wave_view_listing::listing_1771_5c94(cx)),
        wave_view_listing::LISTING_5CCB => Box::pin(wave_view_listing::listing_1771_5ccb(cx)),
        wave_view_listing::LISTING_883F => Box::pin(wave_view_listing::listing_1771_883f(cx)),
        wave_view_listing::LISTING_89C1 => Box::pin(wave_view_listing::listing_1771_89c1(cx)),
        wave_view_listing::LISTING_89FE => Box::pin(wave_view_listing::listing_1771_89fe(cx)),
        wave_view_listing::LISTING_8A5D => Box::pin(wave_view_listing::listing_1771_8a5d(cx)),
        wave_view_listing::LISTING_8CCF => Box::pin(wave_view_listing::listing_1771_8ccf(cx)),
        wave_view_listing::LISTING_91CE => Box::pin(wave_view_listing::listing_1771_91ce(cx)),
        wave_view_listing::LISTING_937C => Box::pin(wave_view_listing::listing_1771_937c(cx)),
        wave_view_listing::LISTING_8D84 => Box::pin(wave_view_listing::listing_1771_8d84(cx)),
        wave_view_listing::LISTING_9028 => Box::pin(wave_view_listing::listing_1771_9028(cx)),
        wave_view_listing::LISTING_9509 => Box::pin(wave_view_listing::listing_1771_9509(cx)),
        wave_view::FIXTURE_SCORE_MEMORY => Box::pin(wave_view::fixture_score_memory(cx, variant)),
        wave_view::FIXTURE_ROW_MEMORY => Box::pin(wave_view::fixture_row_memory(cx, variant)),
        wave_view::COMPETITION_FIXTURE_MEMORY => Box::pin(wave_view::competition_fixture_memory(cx, variant)),
        wave_view::COMPETITION_STAGE_HEADER_MEMORY => Box::pin(wave_view::competition_stage_header_memory(cx, variant)),
        wave_view::COMPETITION_HEADER_MEMORY => Box::pin(wave_view::competition_header_memory(cx, variant)),
        wave_view::GROUP_ROWS_MEMORY => Box::pin(wave_view::group_rows_memory(cx, variant)),
        wave_view::COMPETITION_GROUPS_MEMORY => Box::pin(wave_view::competition_groups_memory(cx, variant)),
        wave_view::COMPETITION_VIEW_MEMORY => Box::pin(wave_view::competition_view_memory(cx, variant)),
        wave_ball::DUEL_LINE => Box::pin(wave_ball::duel_line(cx)),
        wave_ball::HANDLE_PLAYER_AT_BALL => Box::pin(wave_ball::handle_player_at_ball(cx)),
        wave_ball::CHECK_SUBSTITUTIONS => Box::pin(wave_ball::check_substitutions(cx)),
        wave_ball::WATCHED_FOUL_SEQUENCE => Box::pin(wave_ball::watched_foul_sequence(cx)),
        wave_ball::RECOMMEND_SQUAD => Box::pin(wave_ball::recommend_squad(cx, variant)),
        wave_ball::IN_MATCH_MENU => Box::pin(wave_ball::in_match_menu(cx, variant)),
        wave_ball_listing::LISTING_6ECF => Box::pin(wave_ball_listing::listing_0791_6ecf(cx)),
        wave_ball::FORMATION_LABEL => Box::pin(wave_ball::formation_label(cx)),
        wave_ball::PICK_MARK_TARGET => Box::pin(wave_ball::pick_mark_target(cx, variant)),
        wave_ball::SET_MARKING_WORDS => Box::pin(wave_ball::set_marking_words(cx)),
        wave_screens_listing::LISTING_68A4 => Box::pin(wave_screens_listing::listing_000e_68a4(cx)),
        wave_screens_listing::LISTING_715E => Box::pin(wave_screens_listing::listing_000e_715e(cx)),
        wave_screens_listing::LISTING_721E => Box::pin(wave_screens_listing::listing_000e_721e(cx)),
        wave_screens_listing::LISTING_724A => Box::pin(wave_screens_listing::listing_000e_724a(cx)),
        wave_screens_listing::LISTING_7439 => Box::pin(wave_screens_listing::listing_000e_7439(cx)),
        wave_screens_listing::LISTING_B19D => Box::pin(wave_screens_listing::listing_0791_b19d(cx, variant.unwrap_or(""))),
        wave_screens_listing::LISTING_D733 => Box::pin(wave_screens_listing::listing_0791_d733(cx, variant.unwrap_or(""))),
        wave_screens_listing::LISTING_09A0 => Box::pin(wave_screens_listing::listing_1771_09a0(cx)),
        wave_screens_listing::LISTING_101A => Box::pin(wave_screens_listing::listing_1771_101a(cx)),
        wave_screens_listing::LISTING_1934 => Box::pin(wave_screens_listing::listing_1771_1934(cx)),
        wave_screens_listing::LISTING_1A7D => Box::pin(wave_screens_listing::listing_1771_1a7d(cx)),
        wave_screens_listing::LISTING_1C85 => Box::pin(wave_screens_listing::listing_1771_1c85(cx)),
        wave_screens_listing::LISTING_1D5C => Box::pin(wave_screens_listing::listing_1771_1d5c(cx)),
        wave_screens_listing::LISTING_25EA => Box::pin(wave_screens_listing::listing_1771_25ea(cx)),
        wave_screens_listing::LISTING_26B9 => Box::pin(wave_screens_listing::listing_1771_26b9(cx)),
        wave_screens_listing::LISTING_2D15 => Box::pin(wave_screens_listing::listing_1771_2d15(cx)),
        wave_screens_listing::LISTING_78BA => Box::pin(wave_screens_listing::listing_1771_78ba(cx)),
        wave_screens_listing::LISTING_793F => Box::pin(wave_screens_listing::listing_1771_793f(cx)),
        wave_screens_listing::LISTING_7A9A => Box::pin(wave_screens_listing::listing_1771_7a9a(cx)),
        wave_screens_listing::LISTING_7BA2 => Box::pin(wave_screens_listing::listing_1771_7ba2(cx)),
        wave_screens_listing::LISTING_9873 => Box::pin(wave_screens_listing::listing_1771_9873(cx)),
        wave_screens_listing::LISTING_98C4 => Box::pin(wave_screens_listing::listing_1771_98c4(cx)),
        wave_screens_listing::LISTING_0D90 => Box::pin(wave_screens_listing::listing_214b_0d90(cx)),
        wave_screens_listing::LISTING_0E41 => Box::pin(wave_screens_listing::listing_214b_0e41(cx)),
        wave_screens_listing::LISTING_0FB5 => Box::pin(wave_screens_listing::listing_214b_0fb5(cx)),
        wave_screens_listing::LISTING_1086 => Box::pin(wave_screens_listing::listing_214b_1086(cx)),
        wave_dead::KEEPER_CLEARANCE => Box::pin(wave_dead::keeper_clearance_if_in_strip(cx)),
        wave_dead::FOUL_OUTCOME_LINE => Box::pin(wave_dead::foul_outcome_line(cx)),
        wave_dead::TACKLE_ROLL => Box::pin(wave_dead::tackle_roll(cx)),
        wave_dead::CHALLENGE_FOUL_GATE => Box::pin(wave_dead::challenge_foul_gate(cx)),
        wave_dead::CHALLENGE_DUEL => Box::pin(wave_dead::challenge_duel(cx)),
        wave_dead::CHECK_WOODWORK => Box::pin(wave_dead::check_woodwork(cx)),
        wave_dead::KICK_OFF_TO_CONCEDING_SIDE => Box::pin(wave_dead::kick_off_to_conceding_side(cx)),
        wave_dead::KICK_OFF_STATE => Box::pin(wave_dead::kick_off_state(cx)),
        wave_dead::MOVE_BALL => Box::pin(wave_dead::move_ball(cx)),
        wave_dead::ASSIGN_MARKING_SLOTS => Box::pin(wave_dead::assign_marking_slots(cx)),
        wave_dead::DEAD_BALL_THROW_IN => Box::pin(wave_dead::dead_ball_throw_in(cx, variant.unwrap_or(""))),
        wave_dead::KICKOFF_PLACEMENT => Box::pin(wave_dead::kickoff_placement(cx, variant.unwrap_or(""))),
        wave_dead::THROW_IN_STATE => Box::pin(wave_dead::throw_in_state(cx, variant.unwrap_or(""))),
        wave_dead::FREE_KICK_TAKER => Box::pin(wave_dead::free_kick_taker(cx)),
        wave_dead::FREE_KICK_STATE => Box::pin(wave_dead::free_kick_state(cx)),
        wave_dead::NEWS_CELEBRATION => Box::pin(wave_dead::news_celebration(cx)),
        wave_dead::SEED_FROM_REGISTERS => Box::pin(async move { wave_dead::reference_seed_from_registers(&mut *cx.h()) }),
        wave_dead_listing::LISTING_72F2 => Box::pin(wave_dead_listing::listing_0791_72f2(cx)),
        wave_dead_listing::LISTING_73BA => Box::pin(wave_dead_listing::listing_0791_73ba(cx)),
        wave_stages::SORT_COUNTRIES_BY_POINTS => Box::pin(wave_stages::sort_countries_by_points(cx)),
        wave_stages::WORLD_PLACEMENT_BONUSES => Box::pin(wave_stages::world_placement_bonuses(cx)),
        wave_stages::CONTINENT_PLACEMENT_BONUSES => Box::pin(wave_stages::continent_placement_bonuses(cx)),
        wave_stages::ADD_GROUP_POINTS => Box::pin(wave_stages::add_group_points(cx)),
        wave_stages::RECOMPUTE_COUNTRY_RANKS => Box::pin(wave_stages::recompute_country_ranks(cx, variant.unwrap_or(""))),
        wave_stages::MARK_GROUP_FIXTURES => Box::pin(wave_stages::mark_group_fixtures_managed(cx, variant.unwrap_or(""))),
        wave_stages::STAGE_QUALIFYING => Box::pin(wave_stages::stage_qualifying(cx, variant.unwrap_or(""))),
        wave_stages::STAGE_CONTINENTAL_FINALS => Box::pin(wave_stages::stage_continental_finals(cx, variant.unwrap_or(""))),
        wave_stages::STAGE_CONTINENTAL_KNOCKOUT => Box::pin(wave_stages::stage_continental_knockout(cx, variant.unwrap_or(""))),
        wave_stages::STAGE_PLAYOFFS => Box::pin(wave_stages::stage_playoffs(cx)),
        wave_stages::STAGE_WORLD_CUP_GROUPS => Box::pin(wave_stages::stage_world_cup_groups(cx, variant.unwrap_or(""))),
        wave_stages::STAGE_WORLD_CUP_KNOCKOUT => Box::pin(wave_stages::stage_world_cup_knockout(cx, variant.unwrap_or(""))),
        wave_menu::LINEUP_MEMORY => Box::pin(wave_menu::lineup_memory(cx, variant)),
        wave_menu::SQUAD_SCREEN_MEMORY => Box::pin(wave_menu::squad_screen_memory(cx, variant)),
        wave_menu::TEAM_PANEL_MEMORY => Box::pin(wave_menu::team_panel_memory(cx, variant)),
        wave_menu::LIST_SCROLL => Box::pin(wave_menu::list_scroll(cx)),
        wave_menu::EDIT_TEAM_TACTICS => Box::pin(wave_menu::edit_team_tactics(cx, variant)),
        wave_menu::EDIT_POSITION => Box::pin(wave_menu::edit_position(cx)),
        wave_menu::CYCLE_MARKING => Box::pin(wave_menu::cycle_marking(cx)),
        wave_menu::EDIT_OWN_TACTICS => Box::pin(wave_menu::edit_own_tactics(cx)),
        wave_menu::SORT_GROUP_TABLE => Box::pin(wave_menu::sort_group_table(cx, variant)),
        wave_menu::DECIDE_PLAYOFF_AGGREGATES => Box::pin(wave_menu::decide_playoff_aggregates(cx)),
        wave_menu::UPDATE_GROUP_TABLES => Box::pin(wave_menu::update_group_tables(cx)),
        wave_menu::SHOW_UPDATED_GROUP_TABLES => Box::pin(wave_menu::show_updated_group_tables(cx)),
        wave_menu::MANAGER_NAME | wave_menu::COUNTRY_NICKNAME => Box::pin(wave_menu::omitted(cx)),
        wave_sel::SWAP_PRE_MATCH_SQUAD => Box::pin(wave_sel::swap_pre_match_squad(cx, variant)),
        wave_sel::SWAP_IN_MATCH => Box::pin(wave_sel::swap_in_match(cx, variant)),
        wave_sel::DRAW_POOL_VIEW => Box::pin(wave_sel::draw_pool_view(cx, variant)),
        wave_sel::SELECT_TEAM => Box::pin(wave_sel::select_team(cx, variant)),
        wave_sel::OPEN_SELECTION => Box::pin(wave_sel::open_selection(cx)),
        wave_sel::FIRST_TEAM_VALID => Box::pin(wave_sel::first_team_valid(cx, variant)),
        wave_sel::QUICKSORT_WORDS => Box::pin(wave_sel::quicksort_words(cx, variant)),
        wave_sel::SORT_SQUAD_BY_POSITION => Box::pin(wave_sel::sort_squad_by_position(cx)),
        wave_sel::POOL_QUICKSORT => Box::pin(wave_sel::pool_quicksort(cx)),
        wave_sel::SORT_POOL => Box::pin(wave_sel::sort_pool(cx)),
        wave_foul::INJURE => Box::pin(wave_foul::injure(cx)),
        wave_foul::FOUL_DISPATCH => Box::pin(wave_foul::foul_dispatch(cx)),
        wave_foul::BIND_PITCH_PLAYER => Box::pin(wave_foul::bind_pitch_player(cx)),
        wave_foul::INITIALIZE_PITCH_PLAYER => Box::pin(wave_foul::initialize_pitch_player(cx, variant)),
        wave_foul::PICK_BEST_BENCH_KEEPER => Box::pin(wave_foul::pick_best_bench_keeper(cx)),
        wave_foul::PICK_BENCH_BY_FORMATION => Box::pin(wave_foul::pick_bench_by_formation(cx)),
        wave_foul::REFRESH_PITCH_SLOT => Box::pin(wave_foul::refresh_pitch_slot(cx)),
        wave_foul::MAP_BENCH_ROLES => Box::pin(wave_foul::map_bench_roles(cx)),
        wave_foul::SUBSTITUTE_PLAYER => Box::pin(wave_foul::substitute_player(cx)),
        wave_bench::RESORT => Box::pin(wave_bench::resort_pitch_and_bench(cx, variant)),
        wave_listing::LISTING_BEC7 => Box::pin(wave_listing::listing_0791_bec7(cx)),
        wave_listing::LISTING_C24D => Box::pin(wave_listing::listing_0791_c24d(cx)),
        wave_listing::LISTING_C2A8 => Box::pin(wave_listing::listing_0791_c2a8(cx)),
        wave_listing::LISTING_C406 => Box::pin(wave_listing::listing_0791_c406(cx)),
        wave_listing::LISTING_C48D => Box::pin(wave_listing::listing_0791_c48d(cx)),
        wave_leaf::NEWS_LEFT => Box::pin(wave_leaf::news_columns(cx, false)),
        wave_leaf::NEWS_RIGHT => Box::pin(wave_leaf::news_columns(cx, true)),
        wave_leaf::NEWS_CHAMPIONSHIP => Box::pin(wave_leaf::news_championship(cx)),
        wave_leaf::STAGE_TOUR_LINE => Box::pin(wave_leaf::stage_tour_line(cx)),
        wave_leaf::STR_DELETE => Box::pin(async move { wave_leaf::sys_str_delete(&mut *cx.h()) }),
        real::LOGARITHM => Box::pin(async move { real::real_logarithm(&mut *cx.h()) }),
        real::EXPONENTIAL => Box::pin(async move { real::real_exponential(&mut *cx.h()) }),
        wave_leaf::PITCH_GLYPH => Box::pin(async move { wave_leaf::pitch_glyph(&mut *cx.h(), variant) }),
        wave_leaf::REFRESH_GLYPHS => Box::pin(wave_leaf::refresh_pitch_glyphs(cx, variant)),
        wave_leaf::SHOOTOUT_NUMBERS => Box::pin(wave_leaf::shootout_board_numbers(cx, variant)),
        wave_leaf::SWITCH_TO_QUICK => Box::pin(wave_leaf::switch_to_quick(cx)),
        wave_leaf::SUMMARY_BOUNDARY => Box::pin(wave_leaf::summary_boundary(cx, variant)),
        wave_leaf::COUNT_EVENT => Box::pin(wave_leaf::count_event(cx)),
        wave_pass::PICK_PASS_TARGET => Box::pin(wave_pass::pick_pass_target(cx, variant)),
        wave_pass::PASS_TO_RECEIVER => Box::pin(wave_pass::pass_to_selected_receiver(cx)),
        wave_pass::MOVE_BALL_TO_SLOT => Box::pin(wave_pass::move_ball_to_slot(cx)),
        wave_pass::PASS_OR_LONG_BALL => Box::pin(wave_pass::choose_pass_or_long_ball(cx)),
        wave_pass::CLEAR_TO_RANDOM => Box::pin(wave_pass::clear_to_random_target(cx)),
        wave_pass::CHOOSE_CLEARANCE => Box::pin(wave_pass::choose_clearance(cx)),
        wave_pass::WRITE_SAVE_LINE => Box::pin(wave_pass::write_save_line(cx)),
        wave_pass::DEFLECT_FROM_RECORD => Box::pin(wave_pass::deflect_from_record(cx, variant)),
        wave_pass::LOOSE_BALL_TO_NEAREST => Box::pin(wave_pass::loose_ball_to_nearest(cx)),
        wave_pass::DEFLECTION => Box::pin(wave_pass::deflection(cx)),
        wave_pass::REACT_OFF_BALL => Box::pin(wave_pass::react_off_ball(cx, variant)),
        wave_kick::LAUNCH_BALL => Box::pin(wave_kick::launch_ball(cx, variant)),
        wave_kick::LONG_BALL_TARGET => Box::pin(wave_kick::long_ball_target(cx)),
        wave_kick::LAUNCH_TO_SLOT => Box::pin(wave_kick::launch_to_slot_with_half_event(cx)),
        wave_kick::SHOT_OR_HEADER => Box::pin(wave_kick::shot_or_header(cx, variant)),
        wave_kick::FIND_CROSS_TARGET => Box::pin(wave_kick::find_cross_target(cx)),
        wave_kick::CROSS_TO_CANDIDATE => Box::pin(wave_kick::cross_to_candidate_or_random_point(cx)),
        wave_kick::TAKE_SHOT => Box::pin(wave_kick::take_shot(cx)),
        wave_kick::TAKE_HEADER => Box::pin(wave_kick::take_header(cx)),
        wave_kick::LONG_KICK_TARGET => Box::pin(wave_kick::long_kick_target(cx)),
        wave_stop::PICK_DEAD_BALL_TAKER => Box::pin(wave_stop::pick_dead_ball_taker(cx)),
        wave_stop::BALL_OVER_GOAL_LINE => Box::pin(wave_stop::ball_over_goal_line(cx)),
        wave_stop::OFFSIDE => Box::pin(wave_stop::offside(cx, variant)),
        wave_stop::FOUL_WHISTLE => Box::pin(wave_stop::foul_whistle(cx)),
        wave_stop::MOVE_REFEREE => Box::pin(wave_stop::move_referee(cx, variant)),
        wave_stop::WALK_PLAYER_OFF => Box::pin(wave_stop::walk_player_off(cx)),
        wave_stop::SIDE_MAY_LOSE_A_PLAYER => Box::pin(wave_stop::side_may_lose_a_player(cx)),
        wave_stop::ADJUST_PLAYER_FORM => Box::pin(wave_stop::adjust_player_form(cx, variant)),
        wave_prompt::CHOOSE_CAPTAIN_OR_TAKER => Box::pin(wave_prompt::choose_captain_or_taker(cx, variant)),
        wave_unpack::UNPACK_SCREEN_RLE => Box::pin(wave_unpack::unpack_screen_rle(cx)),
        wave_unpack::UNPACK_SCREEN_TO_BUFFER => Box::pin(wave_unpack::unpack_screen_to_buffer(cx)),
        wave_unpack::UNPACK_SCREEN_796A_TO_BACK => Box::pin(wave_unpack::unpack_screen_796a_to_back(cx)),
        wave_unpack::UNPACK_SCREEN_ROW_RECORD => Box::pin(wave_unpack::unpack_screen_row_record(cx)),
        wave_more::RUN_STAGE => Box::pin(wave_more::run_stage(cx, variant)),
        wave_more::LINE_STRENGTH_BARS_MEMORY => Box::pin(wave_more::line_strength_bars_memory(cx, variant)),
        wave_more::DIGIT_SEGMENTS_MEMORY => Box::pin(wave_more::digit_segments_memory(cx, variant)),
        wave_attr::PLAYER_HARDNESS => Box::pin(async move { wave_attr::player_hardness(&mut *cx.h()) }),
        wave_attr::PLAYER_HEIGHT => Box::pin(async move { wave_attr::player_height(&mut *cx.h()) }),
        wave_attr::PLAYER_LEADERSHIP => Box::pin(async move { wave_attr::player_leadership(&mut *cx.h()) }),
        wave_attr::TEAM_AGGREGATE_MEMORY => Box::pin(wave_attr::team_aggregate_memory(cx, variant)),
        probe::PROBE_DELTA => Box::pin(probe::probe_delta(cx, variant)),
        probe::PROBE_STRINGS => Box::pin(async move { probe::probe_strings(&mut *cx.h()) }),
        probe::PROBE_STORES => Box::pin(async move { probe::probe_stores(&mut *cx.h()) }),
        pilot_quick::LISTING_D5C1 => Box::pin(pilot_quick::listing_d5c1(cx)),
        pilot_rare::LISTING_7B77 => Box::pin(pilot_rare::listing_7b77(cx)),
        holder::HOLDER_ACTION_CHOICE => Box::pin(holder::holder_action_choice(cx)),
        holder::ENERGY_CHANCE_BRANCH => Box::pin(holder::energy_chance_branch(cx)),
        rtl::SYS_LONG_DIV => Box::pin(async move { rtl::sys_long_div(&mut *cx.h()) }),
        rtl::WRAP_ADD_IN_RANGE => Box::pin(async move { rtl::wrap_add_in_range(&mut *cx.h(), variant) }),
        rtl::WRAP_ADD_IN_RANGE_BYTE => Box::pin(async move { rtl::wrap_add_in_range_byte(&mut *cx.h(), variant) }),
        "0791:715A" => Box::pin(restarts::corner_state(cx)),
        "0791:70F6" => Box::pin(restarts::corner_taker(cx)),
        "0791:6FB6" => Box::pin(restarts::foul_restart(cx)),
        "0791:698E" => Box::pin(restarts::ball_out_at_goal_line(cx)),
        "0791:6DEA" => Box::pin(restarts::restart_line_and_count(cx)),
        "0791:6F01" => Box::pin(restarts::dead_ball_goal_kick_or_free_kick(cx)),
        "0791:6AAD" => Box::pin(restarts::kickoff_taken(cx)),
        "0791:6FEE" => Box::pin(restarts::throw_in_taker(cx)),
        "0791:7287" => Box::pin(restarts::goal_kick_state(cx)),
        "0791:6E6E" => Box::pin(restarts::dead_ball_corner(cx)),
        "0791:6AF7" => Box::pin(restarts::walk_off_state(cx)),
        "0791:717F" => Box::pin(restarts::goal_area_clear(cx)),
        "0791:690C" => Box::pin(restarts::penalty_contest(cx)),
        "0791:6F3E" => Box::pin(restarts::dead_ball_free_kick(cx)),
        "0791:71E8" => Box::pin(restarts::goal_kick_taker(cx)),
        _ => goal2_core::kernels::routine(address, cx).unwrap_or_else(|| panic!("no routine {address}")),
    }
}

/// `case --match DIR`: T74, a whole match from DIR/script.txt and DIR/image.bin (`goal2_core::engine`); the memory it leaves is written to
/// DIR/rust.bin, its registers to DIR/rust.txt.
fn match_mode(dir: &str) {
    let text = fs::read_to_string(format!("{dir}/script.txt")).expect("read the match script");
    let memory = fs::read(format!("{dir}/image.bin")).expect("read the memory image");
    let host = engine::MatchHost::new(memory, engine::Script::parse(&text));
    let cx = Cx::new(host);
    let started = std::time::Instant::now();
    let result = engine::run(&cx, |address| (entry_of(address), routine(address, &cx, None)));
    let seconds = started.elapsed().as_secs_f64();
    let host = cx.h();
    fs::write(format!("{dir}/rust.bin"), &host.memory).expect("write the memory");
    let regs: Vec<String> = engine::NAMES.iter().zip(host.regs).map(|(n, v)| format!("{n} {v}")).collect();
    fs::write(format!("{dir}/rust.txt"), regs.join("\n") + "\n").expect("write the registers");
    match result {
        Ok(digest) => println!("ok steps {} digest {digest} seconds {seconds:.3}", host.script.end.0),
        Err(e) => {
            println!("error {e} (after {seconds:.3} s)");
            std::process::exit(1);
        }
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("case file");
    if path == "--match" {
        return match_mode(&std::env::args().nth(2).expect("match folder"));
    }
    let text = fs::read_to_string(&path).expect("read case");
    let mut case = Case { routine: String::new(), load: 0x823, ss: 0x2000, far: false, sp: 0, script: vec![], draws: vec![], answers: vec![], regs: vec![], variant: None, stop: None, badret: None, zf: vec![], bump: None, pokes: vec![], polls: vec![], kitkeys: vec![], files: None, reads: vec![], clock: None };
    let mut host = PlainHost::new(0x823);
    let mut fills: Vec<(u32, u32, u64, String)> = vec![];
    let mut mems: Vec<(u32, Vec<u8>)> = vec![];
    for line in text.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.is_empty() || t[0].starts_with('#') {
            continue;
        }
        match t[0] {
            "routine" => case.routine = t[1].to_string(),
            "load" => case.load = num(t[1]) as u16,
            "fill" => fills.push((num(t[1]) as u32, num(t[2]) as u32, num(t[3]), t[4].to_string())),
            "mem" => mems.push((
                num(t[1]) as u32,
                (0..t[2].len() / 2).map(|i| u8::from_str_radix(&t[2][2 * i..2 * i + 2], 16).unwrap()).collect(),
            )),
            "reg" => case.regs.push((t[1].to_string(), num(t[2]) as u32)),
            "entry" => {
                case.far = t[1] == "far";
                case.sp = num(t[2]) as u32;
            }
            "script" => case.script = t[1..].iter().map(|x| num(x) as u32).collect(),
            "answers" => {
                let (seg, off) = t[1].split_once(':').expect("answers SSSS:OOOO");
                let target = (u16::from_str_radix(seg, 16).unwrap(), u16::from_str_radix(off, 16).unwrap());
                case.answers.push((target, t[2..].iter().map(|x| num(x) as u32).collect(), 0));
            }
            "draws" => case.draws = t[1..].iter().map(|x| num(x) as u32).collect(),
            "ss" => case.ss = num(t[1]) as u32,
            "variant" => case.variant = Some(t[1].to_string()),
            "stop" => case.stop = Some(num(t[1]) as usize),
            "zf" => case.zf = t[1..].iter().map(|x| num(x) as u32).collect(),
            "bump" => case.bump = Some(num(t[1]) as u32),
            "polls" => case.polls = t[1..].iter().map(|x| num(x) as u32).collect(),
            "kitkeys" => case.kitkeys = t[1..].iter().map(|x| num(x) as u32).collect(),
            "files" => case.files = Some(t[1..].iter().map(|x| num(x) as u16).collect()),
            "reads" => case.reads = t[1..].iter()
                .map(|x| if *x == "-" { vec![] } else { (0..x.len() / 2).map(|k| u8::from_str_radix(&x[2 * k..2 * k + 2], 16).unwrap()).collect() })
                .collect(),
            "poke" => {
                let (seg, off) = t[1].split_once(':').expect("a return address");
                let hex = |s: &str| u16::from_str_radix(s, 16).expect("hex");
                case.pokes.push(((hex(seg), hex(off)), num(t[2]) as u32, t[3..].iter().map(|x| num(x) as u8).collect()));
            }
            "badret" => case.badret = Some(num(t[1]) as usize),
            "clock" => case.clock = Some((num(t[1]) as u16, num(t[2]) as u16)),
            _ => {}
        }
    }
    host.load = case.load;
    host.polls = case.polls.clone();
    host.kitkeys = case.kitkeys.clone();
    host.files = case.files.clone();
    host.reads = case.reads.clone();
    host.clock = case.clock;
    for (at, len, seed, mode) in &fills {
        let mut next = xorshift(*seed);
        for i in 0..*len {
            let mut v = (next() >> 24 & 0xFF) as u8;
            if mode == "small" {
                v &= 3;
            } else if mode == "sparse" && v >= 24 {
                v = 0;
            }
            host.memory[(*at + i) as usize] = v;
        }
    }
    for (at, data) in &mems {
        host.memory[*at as usize..*at as usize + data.len()].copy_from_slice(data);
    }
    let seg = u32::from_str_radix(case.routine.split(':').next().unwrap(), 16).unwrap();
    for (name, value) in &case.regs {
        let i = NAMES.iter().position(|n| n == name).expect("register");
        host.regs[i] = *value;
    }
    host.regs[12] = case.ss;
    host.regs[10] = host.ds() as u32;
    host.regs[11] = host.ds() as u32;
    host.regs[9] = host.seg(seg as u16) as u32;
    host.regs[7] = case.sp;
    let initial = host.memory.clone();
    let cx = Cx::new(host);
    let entry = entry_of(&case.routine);
    let mut out: Vec<String> = vec![];
    let mut error: Option<String> = None;
    let mut value: Option<Value> = None;
    let mut calls: Vec<String> = vec![];
    {
        let fut = routine(&case.routine, &cx, case.variant.as_deref());
        let result = (|| -> Result<Value, String> {
            let mut frame = PortFrame::new(&cx, &case.routine, entry, fut)?;
            let mut step = frame.start()?;
            let (mut n, mut drawn) = (0usize, 0usize);
            let mut poked = vec![0usize; case.pokes.len()];
            loop {
                match step {
                    Step::Done(v) => return Ok(v),
                    Step::Call(c) => {
                        if case.stop == Some(n + 1) {
                            cx.h().log.push("stopped".to_string());
                            return Ok(None);
                        }
                        if n >= CALL_CAP {
                            cx.h().log.push("capped".to_string());
                            return Ok(None);
                        }
                        calls.push(c.text());
                        let mut ax = if case.script.is_empty() { 0 } else { case.script[n % case.script.len()] };
                        // T73: the draw 214B:06B1(n) answers 1 + next % n
                        if !case.draws.is_empty() && c.target == (0x214B, 0x06B1) && !c.args.is_empty() {
                            ax = 1 + case.draws[drawn % case.draws.len()] % u32::from(c.args[0]).max(1);
                            drawn += 1;
                        }
                        if let Some((_, values, asked)) = case.answers.iter_mut().find(|(t, v, _)| *t == c.target && !v.is_empty()) {
                            ax = values[*asked % values.len()];
                            *asked += 1;
                        }
                        n += 1;
                        {
                            let mut h = cx.h();
                            // the scripted callee: AX and DX as the oracle's driver sets them, SP where `ret n` leaves it
                            let eax = h.regs[0];
                            h.regs[0] = (eax & 0xFFFF_0000) | (ax & 0xFFFF);
                            // the callee clobbers DX, BX, CX, SI and DI as a function of its answer and the call's number
                            let k = n as u32;
                            for (i, v) in [(3, (ax * 7 + 3) >> 3 & 0xFFFF), (1, (ax * 31 + k * 7 + 5) & 0xFFFF),
                                           (2, (ax * 17 + k * 13 + 11) & 0xFFFF), (4, (ax * 5 + k * 3 + 1) & 0xFFFF),
                                           (5, (ax * 3 + k * 29 + 9) & 0xFFFF)] {
                                h.regs[i] = (h.regs[i] & 0xFFFF_0000) | v;
                            }
                            let esp = h.regs[7];
                            let sp = if case.badret == Some(n) { (frame.expect_sp + 2) & 0xFFFF } else { frame.expect_sp };
                            h.regs[7] = (esp & 0xFFFF_0000) | sp;
                            if let Some(b) = case.bump {
                                h.memory[b as usize] = h.memory[b as usize].wrapping_add(1);
                            }
                            for (i, (at, lin, values)) in case.pokes.iter().enumerate() {
                                if *at == (c.ret_to.0, c.ret_to.1) {
                                    h.memory[*lin as usize] = values[poked[i] % values.len()];
                                    poked[i] += 1;
                                }
                            }
                            h.regs[9] = h.seg(c.ret_to.0) as u32; // the callee's `ret` puts CS:IP back at the return
                            h.regs[13] = c.ret_to.1 as u32;
                            if !case.zf.is_empty() {
                                // T36: the callee leaves ZF as the case says (a loop that waits for a flag ends on it)
                                let z = case.zf[(n - 1) % case.zf.len()];
                                h.regs[8] = (h.regs[8] & !0x40) | if z != 0 { 0x40 } else { 0 };
                            }
                        }
                        if !frame.returned()? {
                            cx.h().log.push("not-returned".to_string());
                            return Ok(None);
                        }
                        step = frame.resume()?;
                    }
                }
            }
        })();
        match result {
            Ok(v) => value = Some(v),
            Err(e) => error = Some(e),
        }
    }
    let host = cx.into_host();
    out.extend(host.log.iter().cloned());
    match (&error, &value) {
        (Some(e), _) => out.push(format!("error PortError: {e}")),
        (None, Some(Some(v))) => out.push(format!("value {v}")),
        _ => out.push("value None".to_string()),
    }
    let mut names: Vec<(&str, u32)> = NAMES.iter().cloned().zip(host.regs.iter().cloned()).collect();
    names.push(("fs", 0));
    names.push(("gs", 0));
    names.sort();
    for (n, v) in names {
        out.push(format!("final {n} {v}"));
    }
    for i in 0..MEM_SIZE as usize {
        if host.memory[i] != initial[i] {
            out.push(format!("m {} {}", i, host.memory[i]));
        }
    }
    out.push("end".to_string());
    println!("{}", out.join("\n"));
}
