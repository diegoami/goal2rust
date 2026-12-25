"""T31 M2: generate cases for a routine and compare the oracle with the Rust core on each.

    python cases.py ROUTINE N [SEED0]      e.g. python cases.py 23E4:0C93 200
Prints one line per failing case and a summary; the exit status is 1 if any case differs. Cases are text files in a
temporary directory; `--keep DIR` keeps them. Run with PYTHONPATH holding `original_match`, PYTHONHASHSEED=0.
"""
import json
import os
import math
import random
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import compare  # noqa: E402

SS = 0x1000
# the routines whose entry is a far return (`retf`); the others return near
ENTRIES = {'0791:715A': True, '0791:70F6': False, '0791:6FB6': False, '0791:698E': False, '0791:6DEA': False,
           '0791:6F01': False, '0791:6AAD': True, '0791:6FEE': False, '0791:7287': True, '0791:6E6E': False,
           '0791:6AF7': True, '0791:717F': False, '0791:690C': False, '0791:6F3E': False, '0791:71E8': False}
# T34: the four further routines (all far returns) and what each needs steered
T34 = {'235C:0000': 'dos_msdos', '23E4:0294': 'sys_long_div', '214B:1C86': 'wrap_add_in_range', '214B:1D6F': 'wrap_add_in_range_byte'}
ENTRIES.update({a: True for a in T34})
# T36 wave 1: twelve more routines; the far/near entry of each
WAVE1 = {'23E4:025D': ('sys_move', True), '23E4:08BF': ('sys_set_compact', True), '214B:06D0': ('random_is_one', True),
         '0791:287C': ('skill_draw_passes', True), '214B:09A7': ('wait_key_in_set', True), '214B:1560': ('menu_read_move', True),
         '0791:E2A0': ('substitution_instructions', False), '000E:05F6': ('news_key_wait', False),
         '1771:2FFB': ('player_hardness', True), '1771:2FAD': ('player_height', True), '1771:30D9': ('player_leadership', True),
         '1771:13D0': ('team_aggregate_memory', False)}
ENTRIES.update({a: far for a, (_, far) in WAVE1.items()})
# T46: the news roots, first batch (address: (name, far)); all near entries of segment 000E
NEWS1 = {'000E:03C4': ('center_text', False), '000E:0868': ('manager_quote', False), '000E:08F9': ('player_name', False),
         '000E:094A': ('sent_off_name', False), '000E:09DB': ('opponent_outclassed', False), '000E:0A53': ('own_side_competitive', False),
         '000E:0ACB': ('manager_name', False), '000E:0B0A': ('opponent_name', False), '000E:0B4D': ('own_name', False),
         '000E:0B77': ('manager_sack_score', False), '000E:0C3A': ('red_card_headline', False), '000E:1F4D': ('own_stats_ahead', False),
         '000E:2E1F': ('result_headings', False), '000E:3A5E': ('fan_quote', False), '000E:4045': ('manager_quote_at_parent_row', False),
         '000E:47E6': ('board_quote', False), '000E:4865': ('excessive_fouls', False)}
ENTRIES.update({a: far for a, (_, far) in NEWS1.items()})
# T47: the small leaves and the bit-set operations (address: (name, far)); none calls the guest
SMALL = {'23E4:0900': ('union_sets', True), '23E4:0831': ('expand_small_set', True), '214B:0C79': ('set_include_bit', True),
         '214B:0CA1': ('set_exclude_bit', True), '214B:0CCB': ('set_assign_bit', True), '214B:0CF4': ('set_toggle_bit', True),
         '214B:007B': ('swap_bytes', True), '23E4:075A': ('sys_char_to_str', True), '214B:13F6': ('move_byte_clamp', True),
         '214B:14AC': ('move_word_clamp', True), '214B:158E': ('set_list_pair', False), '214B:2000': ('clamp_int', True),
         '0791:D016': ('increment_streak', False), '0791:D032': ('clear_streak', False), '0791:3C20': ('count_on_target', False),
         '0791:DDCB': ('pool_selection_index', False), '214B:00DB': ('attribute_cells', True), '214B:1E09': ('delay_frame_memory', True),
         '214B:1E75': ('speaker_on_memory', True)}
ENTRIES.update({a: far for a, (_, far) in SMALL.items()})
# T48: the short routines of the next waves (address: (name, far)); 13 of them call the guest
MIX = {'000E:7072': ('shareware_limit_reached', False), '1771:0000': ('draw_initial', True), '0791:0C0B': ('raise_speed', False),
       '0791:26C2': ('show_message_8304', False), '214B:179C': ('unpack_screen_7aec', True), '214B:13C5': ('highlight_memory', True),
       '0791:0481': ('digit_vertical_memory', False), '000E:038E': ('news_background', False), '0791:DE27': ('selected_index', False),
       '1771:3291': ('roll_peak_age', False), '1771:56E4': ('continent_order_offset', False), '0791:2DCA': ('pitch', False),
       '0791:2CC5': ('destination', True), '1771:4925': ('next_position', False), '214B:1765': ('message_if_flag', True),
       '0791:A699': ('save_pitch_copy', False), '0791:DE51': ('selected_pointer', False), '0791:B15F': ('result_needs_winner', False),
       '1771:3AE2': ('mark_text_memory', False), '1771:5C60': ('fixture_absolute_margin', True), '0791:006C': ('summary_statistic_bar', False),
       '0791:A3B6': ('init_point_record', True), '1771:5A38': ('friendly_continents_differ', True), '1771:7F40': ('retirement_test', True)}
MIX_GUEST = ('1771:0000', '0791:26C2', '214B:179C', '214B:13C5', '000E:038E', '0791:DE27', '1771:3291', '1771:4925', '214B:1765', '0791:A699',
             '0791:B15F', '1771:3AE2', '0791:006C')      # the 13 that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in MIX.items()})
# T49: the short routines of the next waves, second batch (address: (name, far)); 14 of them call the guest
MORE = {'0791:2929': ('fill_pitch_state', False), '0791:2E00': ('on_pitch_wide', False), '0791:2E82': ('in_penalty_strip', False),
        '0791:A375': ('init_ball_record', True), '0791:500C': ('defending_keeper_in_state13', False), '1771:76B1': ('run_stage', True),
        '214B:003C': ('move_bytes', True), '1771:11E1': ('line_strength_bars_memory', False), '0791:B364': ('adjust_player_confidence', False),
        '0791:B6CC': ('add_manager_delta', True), '1771:580B': ('kind_title', True), '0791:04C9': ('digit_segments_memory', False),
        '0791:CC2E': ('wait_or_key', False), '1771:3A82': ('squad_slot_of_player', True), '1771:5A03': ('fixture_kind_in_result_set', True),
        '1771:33CD': ('force_tactic4_off', True), '1771:0E24': ('country_colour', False), '1771:2E20': ('player_name_colour', True),
        '1771:2E93': ('player_name', True), '0791:2218': ('swap_squad_slots', False), '0791:8C67': ('reset_offside_line', False),
        '0791:9955': ('fulltime_sweeps', False)}
MORE_GUEST = ('0791:500C', '1771:76B1', '1771:11E1', '1771:580B', '0791:04C9', '0791:CC2E', '1771:5A03', '1771:33CD', '1771:0E24', '1771:2E20',
              '1771:2E93', '0791:2218', '0791:8C67', '0791:9955')      # the 14 that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in MORE.items()})
# T50: the display routines and the short stage and update routines (address: (name, far)); 17 of them call the guest
NEXT = {'214B:0625': ('save_bottom_line', True), '214B:0643': ('restore_bottom_line', True), '1771:3827': ('performance_text_state', False),
        '1771:2EE5': ('player_name_memory', True), '1771:0F58': ('country_name_memory', True), '1771:0FB1': ('country_name_right_memory', False),
        '1771:3B3F': ('mark_row_memory', False), '214B:1EF1': ('note_memory', True), '214B:0566': ('ask_yes_no', True),
        '1771:4859': ('edit_player_name', True), '0791:8CCA': ('reset_offside_lines', False), '0791:4D3F': ('begin_chase', True),
        '0791:1F3C': ('best_leader_available', False), '1771:4CF7': ('pick_unretired_player', True), '0791:A6E4': ('host_country', False),
        '1771:5E99': ('set_manager_groups', False), '1771:114B': ('rank_within_continent', True), '1771:5FD1': ('add_placement_bonus', False),
        '1771:6FEB': ('mark_playoff_fixture_managed', False), '0791:B27F': ('post_fixture_status_update', False),
        '1771:5A8F': ('recovery_route_gradual', True)}
NEXT_GUEST = tuple(a for a in NEXT if a not in ('1771:5E99', '1771:114B', '1771:5FD1', '1771:6FEB'))      # the 17 that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in NEXT.items()})
# T51: the tiny leaves and the short display, menu and library routines (address: (name, far)); 13 of them call the guest
TINY = {'1771:0B77': ('is_managed', True), '214B:1E5A': ('toggle_sound_memory', True), '1771:59D8': ('stage_uses_finals_table', True),
        '0791:D44C': ('second_team_is_host', True), '23E4:19B2': ('sys_upcase', True), '1771:0947': ('manager_name_memory', True),
        '214B:0000': ('fill_words', True), '0791:869F': ('take_possession', True), '000E:04F5': ('play_tune_part', False),
        '1771:2F37': ('squad_row_memory', True), '214B:04F8': ('message_wait_key', True), '214B:1F87': ('jingle_memory', True),
        '0791:9079': ('reset_sprite_state', True), '23E4:11E4': ('sys_long_to_digits', False), '0791:58E1': ('chase_countdown', True),
        '0791:2A6D': ('second_slot_in_side', False), '214B:1452': ('move_byte_wrap', True), '214B:1507': ('move_word_wrap', True),
        '1771:10E7': ('country_rating', True), '0791:2648': ('reseed', False), '23E4:072F': ('sys_str_compare', True), '0791:1073': ('kit_colours', False)}
TINY_GUEST = ('214B:1E5A', '1771:59D8', '0791:D44C', '1771:0947', '000E:04F5', '1771:2F37', '214B:04F8', '214B:1F87', '0791:9079', '0791:58E1',
              '214B:1452', '214B:1507', '0791:2648')      # the 13 that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in TINY.items()})
# T52: fourteen routines of 25 to 50 lines (address: (name, far)); seven of them call the guest
MID = {'0791:0441': ('whistle_memory', False), '1771:32EB': ('compute_ability', True), '0791:4DA9': ('challenger_would_foul', True),
       '1771:1289': ('live_line_performance_memory', False), '0791:6B65': ('taker_squad_index', False), '1771:55FC': ('find_next_managed_fixture', True),
       '1771:56FF': ('build_draw_order', False), '000E:544D': ('retirement_news_choice', False), '0791:BD03': ('team_strength_greater', False),
       '0791:CB7D': ('restore_match_player_state', False), '214B:009C': ('upcase_string', True), '0791:419C': ('assign_start_posts', False),
       '1771:3431': ('set_player_tactics', True), '23E4:0676': ('sys_str_copy', True)}
MID_GUEST = ('0791:0441', '0791:4DA9', '1771:1289', '1771:56FF', '000E:544D', '0791:BD03', '1771:3431')      # the seven that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in MID.items()})
# T53: the invoke-chained geometry routines and the smallest of the rest (address: (name, far)); 11 of them call the guest
GEO = {'1771:7E4A': ('advance_player_age', False), '0791:DAF8': ('next_fixture_is_tour', True), '000E:070B': ('news_heading', False),
       '1771:34E7': ('reset_own_tactics', True), '0791:BBFF': ('set_team_tactics', False), '0791:2B28': ('commentary_for_record', True),
       '0791:29B3': ('ball_holder_farther_flag', False), '0791:28B2': ('all_players_in_state', False), '000E:5E6C': ('failed_qualification_news', False),
       '1771:5D02': ('append_country_fixture', False), '0791:2AD4': ('commentary_with_both_slots', False), '0791:2AA3': ('commentary_with_ball_slot', False)}
GEO_GUEST = tuple(a for a in GEO if a != '0791:29B3')      # the 11 that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in GEO.items()})
# T54: computer_order and eleven routines of 10 to 50 lines (address: (name, far)); all call the guest
ORD = {'0791:9ED3': ('computer_order', False), '1771:7FB1': ('age_one_player', False), '1771:4D8A': ('squad_list_memory', True),
       '0791:7FCF': ('timed_notice', False), '0791:C50C': ('substitution_notice_memory', False), '0791:5A33': ('saved_line', False),
       '0791:593B': ('woodwork_bounce', False), '0791:DB38': ('on_tour', True), '1771:5D94': ('add_fixture', False),
       '0791:798D': ('booking', True), '0791:AC67': ('bench_best_for_position', False), '0791:CAB0': ('select_man_of_the_match', False)}
ORD_GUEST = tuple(ORD)      # all twelve call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in ORD.items()})
# T55: the first subtree of the takers family (address: (name, far)); eight of them call the guest
TAK = {'23E4:06E3': ('sys_str_pos', True), '214B:0350': ('message_line_memory', True), '0791:0B7C': ('ask_do_you_want', False),
       '214B:09DA': ('number_to_string', True), '0791:054C': ('big_digits_memory', False), '0791:0712': ('score_into_buffer', True),
       '1771:5E3A': ('add_fixture_with_bonus', False), '0791:DBFA': ('squad_change_allowed', False), '0791:A920': ('pitch_slot_of_player', False),
       '0791:1FDD': ('pick_marker_by_skill', False), '1771:3BD3': ('tactics_panel_memory', False)}
TAK_GUEST = tuple(a for a in TAK if a not in ('23E4:06E3', '214B:09DA', '0791:A920'))      # the eight that call the guest: they get chain rows
ENTRIES.update({a: far for a, (_, far) in TAK.items()})
# T56: the player card and the computer-managed order screen (address: (name, far)); both call the guest
CARD = {'1771:42BC': ('player_card_memory', True), '0791:9B93': ('managed_order', False)}
CARD_GUEST = tuple(CARD)
ENTRIES.update({a: far for a, (_, far) in CARD.items()})
# T57: the restart set-up and the shoot-out; 2F28 has no guest call, so its chain row has nothing to stop in
SHOOT = {'0791:2A15': ('advance_unavailable_ball_slot', False), '0791:2F28': ('in_attack_zone', True), '0791:6BF1': ('restart_setup', False),
         '0791:A006': ('shootout_kick', False), '0791:A841': ('setup_screen', False), '0791:A10A': ('shootout', False)}
SHOOT_GUEST = tuple(SHOOT)
ENTRIES.update({a: far for a, (_, far) in SHOOT.items()})
# T58: the screen unpackers; none calls the guest, so none has a chain row
UNPACK = {'214B:0147': ('unpack_screen_rle', True), '214B:0329': ('unpack_screen_to_buffer', True),
          '214B:05DB': ('unpack_screen_796a_to_back', True), '214B:05F0': ('unpack_screen_row_record', True)}
ENTRIES.update({a: far for a, (_, far) in UNPACK.items()})
# T59: the captain and set-piece taker prompt
PROMPT = {'0791:CC7B': ('choose_captain_or_taker', False)}
PROMPT_GUEST = tuple(PROMPT)
ENTRIES.update({a: far for a, (_, far) in PROMPT.items()})
# T60: the dead-ball and stoppage routines
STOP = {'0791:6D4E': ('pick_dead_ball_taker', False), '0791:6755': ('ball_over_goal_line', False), '0791:82EB': ('offside', False),
        '0791:7E60': ('foul_whistle', False), '0791:9119': ('move_referee', True), '0791:7881': ('walk_player_off', False),
        '0791:7A43': ('side_may_lose_a_player', False), '0791:7CC5': ('adjust_player_form', True)}
STOP_GUEST = tuple(STOP)
ENTRIES.update({a: far for a, (_, far) in STOP.items()})
# T61: the shooting and passing routines
KICK = {'0791:34C1': ('launch_ball', True), '0791:3B15': ('long_ball_target', True), '0791:3B9E': ('launch_to_slot_with_half_event', True),
        '0791:3C3F': ('shot_or_header', True), '0791:3D38': ('find_cross_target', False), '0791:3DF6': ('cross_to_candidate_or_random_point', True),
        '0791:3EC5': ('take_shot', True), '0791:3EDF': ('take_header', True), '0791:3EF8': ('long_kick_target', True)}
KICK_GUEST = tuple(KICK)
ENTRIES.update({a: far for a, (_, far) in KICK.items()})
# T62: the passing, clearance and deflection routines
PASS = {'0791:3111': ('pick_pass_target', True), '0791:3323': ('pass_to_selected_receiver', True), '0791:384C': ('move_ball_to_slot', True),
        '0791:3BEE': ('choose_pass_or_long_ball', True), '0791:3FAD': ('clear_to_random_target', True), '0791:408E': ('choose_clearance', True),
        '0791:5A8E': ('write_save_line', False), '0791:5E41': ('deflect_from_record', True), '0791:5EAB': ('loose_ball_to_nearest', True),
        '0791:5F06': ('deflection', False), '0791:5F8A': ('react_off_ball', False)}
PASS_GUEST = tuple(PASS)
ENTRIES.update({a: far for a, (_, far) in PASS.items()})
# T63: the small routines that call nothing untranslated
LEAF = {'000E:062F': ('news_left', False), '000E:075F': ('news_right', False), '000E:5978': ('news_championship', False),
        '000E:5DAF': ('stage_tour_line', False), '23E4:07DB': ('sys_str_delete', True), '23E4:0E67': ('real_logarithm', True),
        '23E4:0F10': ('real_exponential', True), '0791:05C6': ('pitch_glyph', False), '0791:0691': ('refresh_pitch_glyphs', False),
        '0791:0000': ('shootout_board_numbers', False), '0791:92FC': ('switch_to_quick', False), '0791:0106': ('summary_boundary', True),
        '0791:7B24': ('listing_0791_7B24', False)}
LEAF_GUEST = tuple(a for a in LEAF if a not in ('23E4:07DB', '23E4:0E67', '23E4:0F10', '0791:05C6'))   # these four call nothing: no chain rows
ENTRIES.update({a: far for a, (_, far) in LEAF.items()})
# T64: the forced swap (C48D) and the routines under it
SWAP = {'0791:230C': ('resort_pitch_and_bench', False), '0791:BEC7': ('listing_0791_BEC7', False), '0791:C24D': ('listing_0791_C24D', False),
        '0791:C2A8': ('listing_0791_C2A8', False), '0791:C406': ('listing_0791_C406', False), '0791:C48D': ('listing_0791_C48D', False)}
SWAP_GUEST = tuple(SWAP)
ENTRIES.update({a: far for a, (_, far) in SWAP.items()})
# T65: the foul, injury and substitution routines
FOUL = {'0791:7D56': ('injure', True), '0791:7EEF': ('foul_dispatch', False), '0791:A260': ('bind_pitch_player', True),
        '0791:A2E6': ('initialize_pitch_player', True), '0791:A9B8': ('pick_best_bench_keeper', False), '0791:AAE8': ('pick_bench_by_formation', False),
        '0791:C5DC': ('refresh_pitch_slot', False), '0791:C7EB': ('map_bench_roles', False), '0791:C88D': ('substitute_player', False)}
FOUL_GUEST = tuple(FOUL)
ENTRIES.update({a: far for a, (_, far) in FOUL.items()})
# T66: the goal and the computer's tactics
GOAL = {'0791:6337': ('repick_kickoff_keeper', False), '0791:6443': ('record_goal', False), '0791:65A4': ('reset_pitch_states', False),
        '0791:65FE': ('after_goal', False), '0791:67B6': ('goal_scored', False), '0791:BD83': ('computer_tactic_change', False),
        '0791:BF6B': ('computer_tactic_shift', False), '0791:C173': ('update_computer_tactics', False), '0791:B3B7': ('listing_0791_B3B7', False),
        '0791:C01A': ('listing_0791_C01A', False), '0791:C0DF': ('listing_0791_C0DF', False)}
GOAL_GUEST = tuple(GOAL)
ENTRIES.update({a: far for a, (_, far) in GOAL.items()})
# T67: the competition view screen: eight display routines and the twelve finals listings
VIEW = {'1771:76FA': ('fixture_score_memory', True),
        '1771:77C3': ('fixture_row_memory', False),
        '1771:8CA2': ('competition_fixture_memory', False),
        '1771:5AC4': ('competition_stage_header_memory', False),
        '1771:8939': ('competition_header_memory', False),
        '1771:8A87': ('group_rows_memory', False),
        '1771:8E9A': ('competition_groups_memory', False),
        '1771:958D': ('competition_view_memory', True),
        '1771:5C94': ('listing_1771_5C94', True),
        '1771:5CCB': ('listing_1771_5CCB', True),
        '1771:883F': ('listing_1771_883F', False),
        '1771:89C1': ('listing_1771_89C1', False),
        '1771:89FE': ('listing_1771_89FE', False),
        '1771:8A5D': ('listing_1771_8A5D', False),
        '1771:8CCF': ('listing_1771_8CCF', False),
        '1771:91CE': ('listing_1771_91CE', False),
        '1771:937C': ('listing_1771_937C', False),
        '1771:8D84': ('listing_1771_8D84', False),
        '1771:9028': ('listing_1771_9028', False),
        '1771:9509': ('listing_1771_9509', False)}
VIEW_GUEST = tuple(VIEW)
ENTRIES.update({a: far for a, (_, far) in VIEW.items()})
# T68: the last gaps: screens, menus, squad selection, the in-match menu and the ball at a player
LAST = {'0791:5B36': ('duel_line', True),
        '0791:6188': ('handle_player_at_ball', True),
        '0791:8062': ('check_substitutions', False),
        '0791:8206': ('watched_foul_sequence', False),
        '0791:DC7E': ('recommend_squad', False),
        '0791:ED8A': ('in_match_menu', False),
        '0791:6ECF': ('listing_0791_6ECF', False),
        '1771:0E6C': ('formation_label', True),
        '1771:3E2F': ('pick_mark_target', False),
        '1771:3EF8': ('set_marking_words', True),
        '0791:A75D': ('lineup_memory', False),
        '1771:4E22': ('squad_screen_memory', True),
        '1771:157D': ('team_panel_memory', False),
        '214B:15B1': ('list_scroll', True),
        '1771:1981': ('edit_team_tactics', True),
        '1771:4952': ('edit_position', True),
        '1771:49B8': ('cycle_marking', False),
        '1771:4B61': ('edit_own_tactics', True),
        '1771:82BD': ('sort_group_table', False),
        '1771:85F7': ('decide_playoff_aggregates', False),
        '1771:8757': ('update_group_tables', True),
        '0791:E929': ('show_updated_group_tables', True),
        '1771:0AF8': ('manager_name_stub', True),
        '1771:1527': ('country_nickname_stub', False),
        '0791:DEA6': ('swap_pre_match_squad', False),
        '0791:E022': ('swap_in_match', False),
        '0791:E2E6': ('draw_pool_view', False),
        '0791:E44F': ('select_team', True),
        '0791:E949': ('open_selection', False),
        '0791:EA09': ('first_team_valid', False),
        '1771:517A': ('quicksort_words', False),
        '1771:52CC': ('sort_squad_by_position', True),
        '1771:53E8': ('pool_quicksort', False),
        '1771:5532': ('sort_pool', True)}
LAST_GUEST = tuple(LAST)
ENTRIES.update({a: far for a, (_, far) in LAST.items()})
# T70: the ports translated code calls through tables (address: (name, far))
DEAD = {'0791:4151': ('keeper_clearance_if_in_strip', False),
        '0791:539F': ('foul_outcome_line', False),
        '0791:5474': ('tackle_roll', False),
        '0791:5513': ('challenge_foul_gate', False),
        '0791:5565': ('challenge_duel', False),
        '0791:59B3': ('check_woodwork', False),
        '0791:61EC': ('kick_off_to_conceding_side', False),
        '0791:6240': ('kick_off_state', True),
        '0791:83A2': ('move_ball', True),
        '0791:20E3': ('assign_marking_slots', False),
        '0791:6E11': ('dead_ball_throw_in', False),
        '0791:69BD': ('kickoff_placement', True),
        '0791:7069': ('throw_in_state', True),
        '0791:74C2': ('free_kick_taker', False),
        '0791:7621': ('free_kick_state', True),
        '000E:0572': ('news_celebration', False),
        '23E4:11D7': ('reference_seed_from_registers', True),
        '0791:72F2': ('listing_0791_72F2', False),
        '0791:73BA': ('listing_0791_73BA', True),
        '1771:5EE1': ('sort_countries_by_points', False),
        '1771:602D': ('world_placement_bonuses', False),
        '1771:6103': ('continent_placement_bonuses', False),
        '1771:61F8': ('add_group_points', False),
        '1771:63A4': ('recompute_country_ranks', False),
        '1771:6617': ('mark_group_fixtures_managed', False),
        '1771:6730': ('stage_qualifying', False),
        '1771:6B55': ('stage_continental_finals', False),
        '1771:6E59': ('stage_continental_knockout', False),
        '1771:7090': ('stage_playoffs', False),
        '1771:71B2': ('stage_world_cup_groups', False),
        '1771:74BE': ('stage_world_cup_knockout', False)}
DEAD_GUEST = tuple(a for a in DEAD if a != '23E4:11D7')
ENTRIES.update({a: far for a, (_, far) in DEAD.items()})
# T71: the other listing-style ports, the new game's screens and two of quick (address: (name, far))
SCREENS = {'000E:68A4': ('listing_000E_68A4', True),
           '000E:715E': ('listing_000E_715E', False),
           '000E:721E': ('listing_000E_721E', False),
           '000E:724A': ('listing_000E_724A', False),
           '000E:7439': ('listing_000E_7439', True),
           '0791:B19D': ('listing_0791_B19D', False),
           '0791:D733': ('listing_0791_D733', False),
           '1771:09A0': ('listing_1771_09A0', True),
           '1771:101A': ('listing_1771_101A', False),
           '1771:1934': ('listing_1771_1934', False),
           '1771:1A7D': ('listing_1771_1A7D', False),
           '1771:1C85': ('listing_1771_1C85', False),
           '1771:1D5C': ('listing_1771_1D5C', False),
           '1771:25EA': ('listing_1771_25EA', False),
           '1771:26B9': ('listing_1771_26B9', True),
           '1771:2D15': ('listing_1771_2D15', True),
           '1771:78BA': ('listing_1771_78BA', False),
           '1771:793F': ('listing_1771_793F', False),
           '1771:7A9A': ('listing_1771_7A9A', False),
           '1771:7BA2': ('listing_1771_7BA2', True),
           '1771:9873': ('listing_1771_9873', False),
           '1771:98C4': ('listing_1771_98C4', True),
           '214B:0D90': ('listing_214B_0D90', False),
           '214B:0E41': ('listing_214B_0E41', False),
           '214B:0FB5': ('listing_214B_0FB5', False),
           '214B:1086': ('listing_214B_1086', True)}
ENTRIES.update({a: far for a, (_, far) in SCREENS.items()})

# T72: the hand-written ports of running and settling a match
MATCH = {'0791:970C': ('match_clock', False), '0791:97D0': ('match_tick_loop', False), '0791:983F': ('run_one_half', False),
         '0791:98C4': ('kickoff_sweeps', False), '0791:998C': ('start_of_half', False), '0791:9A32': ('pre_half_sequence', False),
         '0791:F098': ('play_match', False), '0791:9B0C': ('extra_time_first', False), '0791:9B5B': ('extra_time_second', False),
         '0791:0C65': ('replay_no_boundary', False), '0791:15B9': ('snapshot_state', False),
         '1771:5BF6': ('silent_results_header', True), '1771:7812': ('silent_fixture_row', True),
         '0791:A3DE': ('prepare_computer_sides', False), '0791:A4A1': ('match_setup', False), '0791:AD8F': ('swap_bench_into_slot', False),
         '0791:AFA3': ('fill_starters_from_bench', False), '0791:B11F': ('choose_computer_lineup', True),
         '000E:6970': ('simulate_fixture', False), '0791:B602': ('credit_silent_match_scorers', True),
         '0791:BB2F': ('prepare_unplayed_match', True), '0791:D47E': ('quick_result_silent', True), '0791:BC5D': ('reset_team_tactics', True),
         '0791:D050': ('update_country_match_records', True), '0791:F1F6': ('run_match', True),
         '0791:B71C': ('fixture_confidence_delta', True), '0791:B7FA': ('update_fixture_player_state', True),
         '0791:BA4E': ('update_pool_player_state', False), '1771:3558': ('roll_fitness_energy', True),
         '1771:3651': ('recover_fitness_energy', True), '23E4:0787': ('sys_str_insert', True), '23E4:12F6': ('sys_str_of_long', True),
         '235C:000B': ('dos_intr', True)}
# the routines whose cases hold a fixture record and country squads that agree with the player records
MATCH_SQUADS = ('0791:A3DE', '0791:A4A1', '0791:AD8F', '0791:AFA3', '0791:B11F', '000E:6970', '0791:B602', '0791:BB2F', '0791:D47E',
                '0791:BC5D', '0791:D050', '0791:F1F6', '0791:B71C', '0791:B7FA', '0791:BA4E', '1771:3558', '1771:3651')
ENTRIES.update({a: far for a, (_, far) in MATCH.items()})

# T73: the season's news (converted into wave_press_listing.rs)
PRESS = {'000E:01FA': ('unmanage_country', False), '000E:045D': ('crowd_animation', False), '000E:11D9': ('result_column', False),
         '000E:2071': ('recommend_pool_player', False), '000E:26F2': ('secondary_result_column', False),
         '000E:319B': ('result_headline_and_sack', False), '000E:3CC8': ('statistics_fan_quote', False),
         '000E:4440': ('statistics_manager_quote', False), '000E:4A87': ('statistics_board_quote', False),
         '000E:4DB7': ('headline_statistics_pages', False), '000E:4E0E': ('post_match_news_and_sack', False)}
ENTRIES.update({a: far for a, (_, far) in PRESS.items()})

# T73: a new game, retirements, a fixture's route, a stage's end and the yearly ageing
LAST73 = {'1771:0021': ('manager_count_menu', False), '1771:011B': ('open_data_file', False), '1771:018A': ('load_goal_dat', True),
          '1771:97CC': ('make_squad', True), '1771:9A40': ('load_countries', False), '1771:9B85': ('init_new_game', True),
          '214B:1A36': ('dos_close_handle', True), '214B:1B47': ('dos_read_file', True), '214B:1BF5': ('dos_open_file_rw', True),
          '1771:96D3': ('make_player', True), '1771:7E80': ('recreate_retired_player', False), '1771:7FDF': ('age_country_squad', False),
          '1771:80DA': ('yearly_ageing', False), '000E:60CB': ('stage_news', True), '1771:8208': ('stage_end', True),
          '000E:50D4': ('retirement_news', False), '000E:54F0': ('create_managed_replacement', False), '000E:56F3': ('replace_retiree', False),
          '000E:57E5': ('managed_retirement_scan', False), '1771:1B2E': ('rank_table_insert', True), '000E:5AC5': ('finals_squad_page', False),
          '000E:5CF4': ('finals_squad_news', False), '000E:772A': ('play_action', False),
          '000E:6685': ('news_competition_result', False), '000E:6C21': ('maybe_ask_watch_match', False),
          '000E:6CA7': ('route_fixture', False), '000E:70B9': ('play_round_body', False), '0791:E80D': ('ask_watch_match', True)}
ENTRIES.update({a: far for a, (_, far) in LAST73.items()})
# T41: the long-routine pilot, listing-faithful ports of quick and rare (address: (name, far))
PILOT = {'0791:D5C1': ('quick_d5c1', False), '0791:7B77': ('rare_7b77', True)}
ENTRIES.update({a: far for a, (_, far) in PILOT.items()})
# T42: the second-shape pilot, hand-written structured routines of `contests` with closures (address: (name, far))
SHAPE2 = {'0791:4E28': ('contests_holder_action_choice', False), '0791:5049': ('contests_energy_chance_branch', False)}
ENTRIES.update({a: far for a, (_, far) in SHAPE2.items()})
PROBES = {'0791:FFF0': 'probe_long', '0791:FFF2': 'probe_delta', '0791:FFF4': 'probe_strings', '0791:FFF6': 'probe_stores'}   # synthetic, labelled PROBE (oracle.probes)
ENTRIES.update({'0791:FFF0': True, '0791:FFF2': False, '0791:FFF4': False, '0791:FFF6': False})
IDIOM_PROBES = ('0791:FFF4', '0791:FFF6')   # T40: the library's helpers, run on the oracle's own
SPECIAL_BYTES = [0, 1, 2, 0x7F, 0x80, 0x81, 0x88, 0x9F, 0xA0, 0xC0, 0xFE, 0xFF]
SPECIAL_WORDS = [0, 1, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0x0100, 0x00FF, 0xFF00, 0x4000]


# data-segment bytes the restart routines branch on (offsets from DS) and the small values that steer them
STEER = {
    **{off: [0, 0, 0, 1, 2, 0xFF] for off in (0x8326, 0x8323, 0x830E, 0x7C39, 0x80FB, 0x8302, 0x9B55, 0x830C, 0x830D,
                                              0x831A, 0x80FD)},
    0x830B: [0, 1, 2, 5, 12, 22, 23, 0xFF], 0x8327: [0, 1, 2, 3, 4, 5, 6], 0x830A: [0, 1, 3, 9, 0xFD, 0xFF],
    0x82F6: [0, 1, 2, 3, 4, 5, 0x7F, 0x80, 0xFB, 0xFC, 0xFF], 0x82F7: [0, 1, 2, 3, 0x7F, 0x80, 0xFD, 0xFE, 0xFF],
}
POKE_WORDS = [0x0644, 0x0640, 0x0642, 0x0824, 0x8315]
DS_LINEAR = 0x2DA40


# PR #79 review F3: the restart routines read `contests.nested` (the caller's frame: a pointer in the first argument word, the
# far pointer it names at +6/+8) and `own`. The generic fill never put a pointer there, so `nested` read (0, 0) almost always.
# Only the three near entries that call `nested`: with a far entry the same word is the return segment (re-review of PR #79).
NESTED = ['0791:70F6', '0791:6FEE', '0791:71E8']


def word(rng):
    return rng.choice(SPECIAL_WORDS) if rng.random() < 0.4 else rng.randrange(1 << 16)


# GOAL2_HARNESS_FRAMES=0 reproduces the generator of the T31/T34 receipts (no caller frame), to measure what it did not reach
FRAMES = os.environ.get('GOAL2_HARNESS_FRAMES', '1') == '1'


CORPUS_ROOT = Path(__file__).resolve().parents[3] / 'out'
CORPUS_DIR = None            # a test may point this at a directory; by default the corpora are looked up in every `out/*/` (T43's are in out/T43, T44's in out/T44, T45's in out/T45)
_CORPORA = {}


def corpus_path(routine, version):
    """The file `corpus-ADDRESS-vN.json` of a routine: in CORPUS_DIR when a test sets it, else in whichever `out/*/` holds it (one file is expected; two is an error)."""
    name = f"corpus-{routine.replace(':', '_')}-v{version}.json"
    if CORPUS_DIR is not None:
        path = Path(CORPUS_DIR) / name
        return path if path.exists() else None
    found = sorted(CORPUS_ROOT.glob(f'*/{name}'))
    if len(found) > 1:
        raise RuntimeError(f'{name} exists in more than one directory: {found}')
    return found[0] if found else None


def corpus_entry(routine, seed):
    """T43: the corpus entry that makes the case `seed` of `routine`, in corpus mode and when a corpus of the routine exists: entry `seed % len`. GOAL2_HARNESS_CORPUS=N
    replays the corpora of version N (`out/*/corpus-ADDRESS-vN.json`: 1 the answers only, 2 data placement and the guided search, 4 T44's, 5 T45's); 0 or unset is the generator as before.
    **A routine without a corpus is an error when GOAL2_HARNESS_CORPUS_STRICT=1** (what every evaluation sets): T44 and T45's first run measured the default generator because the lookup
    was hard-coded to out/T43 and the missing corpus was silently the default generator.
    A corpus is the output of `search.py`; the case is still a pure function of (routine, seed), the entry holds the base seed of the generic part and what the search chose."""
    version = os.environ.get('GOAL2_HARNESS_CORPUS', '0')
    if version == '0':
        return None
    key = (routine, version)
    if key not in _CORPORA:
        path = corpus_path(routine, version)
        if path is None and os.environ.get('GOAL2_HARNESS_CORPUS_STRICT', '0') == '1':
            raise FileNotFoundError(f'corpus mode {version} but no corpus of {routine}')
        _CORPORA[key] = json.loads(path.read_text())['entries'] if path else None
    entries = _CORPORA[key]
    return entries[seed % len(entries)] if entries else None


PRESS_SEEDS_FILE = Path(__file__).with_name('press_seeds.json')
# T73: seeds a search found to reach branches of a news routine's chains (tools/press_seed_search.py): they are that routine's even main
# rows from 0 (an odd row runs a port variant and a chain row stops early, either of which leaves the searched path)
PRESS_SEEDS = json.loads(PRESS_SEEDS_FILE.read_text()) if PRESS_SEEDS_FILE.exists() else {}


def case_text(routine, far, seed, args=0, script=None, fills='full', chain=None, frames=None):
    picked = PRESS_SEEDS.get(routine, ())
    if not chain and seed % 2 == 0 and 0 <= seed // 2 < len(picked):
        seed = picked[seed // 2]
    entry = corpus_entry(routine, seed) if script is None else None
    if entry:
        seed, script = entry['seed'], entry['script']          # T43: the entry's base seed (the generic part) and the answers the search chose
    rng = random.Random(seed)
    lines = [f'routine {routine}', 'load 0x823']
    sp = rng.choice([0x100, 0x2000, 0xFFF0, 0xFFFC, 0xFFFE, rng.randrange(0x40, 0xFF00) & ~1])
    lo = max(0, sp - 0x100)
    lines.append(f'fill {SS * 16 + lo:#x} {min(0x10000, sp + 0x300) - lo:#x} {seed * 2 + 1} full')
    lines.append(f'fill {DS_LINEAR + 0x7000:#x} 0x3000 {seed * 2 + 2} {["full", "small", "sparse"][seed % 3] if fills == "full" else fills}')
    for off, values in STEER.items():
        if rng.random() < 0.85:
            lines.append(f'mem {DS_LINEAR + off:#x} {rng.choice(values):02x}')
    for off in POKE_WORDS:
        if rng.random() < 0.5:
            value = rng.choice([0, 1, 0x100, 0x7FFF, 0xFFFF, rng.randrange(1 << 16)])
            lines.append(f'mem {DS_LINEAR + off:#x} {value.to_bytes(2, "little").hex()}')
    for name in ('eax', 'ebx', 'ecx', 'edx', 'esi', 'edi', 'ebp'):
        hi = rng.randrange(1 << 16)
        lo = word(rng)
        if name in ('eax', 'ecx') and rng.random() < 0.7:
            lo = (lo & 0xFF00) | rng.choice(SPECIAL_BYTES)
        if name == 'ecx' and rng.random() < 0.4:
            lo = (rng.choice(SPECIAL_BYTES) << 8) | rng.choice(SPECIAL_BYTES)
        lines.append(f'reg {name} {hi << 16 | lo:#x}')
    flags = rng.randrange(1 << 16) & 0x8D5 | 0x202 | (rng.randrange(2) << 10)
    lines.append(f'reg eflags {flags:#x}')
    lines.append(f'entry {"far" if far else "near"} {sp:#x}')
    lines.append(f'ss {SS:#x}')
    if script is None:
        script = [rng.randrange(1 << 16) if rng.random() < 0.3 else rng.choice([0, 0, 1, 1, 2, 5, 0x80, 0xFF, 0x100, 0x101])
                  for _ in range(32)]
        script = pilot_script(routine, seed, script)      # T41: the generic script, unless the pilot's steering takes a path through the routine
        script = shape2_script(routine, seed, script)     # T42: likewise for the holder's decisions
    lines.append('script ' + ' '.join(str(x) for x in script))
    # T44: the hand steering is every routine-specific line the generator adds (T31's nested frames, T34's, T36's, T37's); corpus mode drops all of it, and so does
    # GOAL2_HARNESS_HAND=0, which gives the same base case without a corpus: the base a search runs on is the base its corpus is replayed on.
    hand = not entry and os.environ.get('GOAL2_HARNESS_HAND', '1') == '1'
    if (FRAMES if frames is None else frames) and routine in NESTED and hand:
        lines.extend(nested_lines(seed, sp))
    if routine in T34 and hand:
        lines.extend(t34_lines(routine, seed, sp))
    if routine in IDIOM_PROBES:
        lines.extend(idiom_probe_lines(routine, seed))
    if not entry:
        if routine in PILOT:
            lines.extend(pilot_lines(routine, seed, sp))
        if routine in SHAPE2:
            lines.extend(shape2_lines(routine, seed, sp))
    if routine in WAVE1:
        wave = wave1_lines(routine, seed, sp)
        lines.extend(wave if hand else [l for l in wave if l.startswith('zf ')])      # the `zf` directive is what lets a key-wait loop end, not steering: it stays
    if routine in NEWS1 and hand:
        lines.extend(news1_lines(routine, seed, sp))
    if routine in SMALL and hand:
        lines.extend(small_lines(routine, seed, sp))
    if routine in MIX and hand:
        lines.extend(mix_lines(routine, seed, sp))
    if routine in MORE and hand:
        lines.extend(more_lines(routine, seed, sp))
    if routine in NEXT and hand:
        lines.extend(next_lines(routine, seed, sp))
    if routine in TINY and hand:
        lines.extend(tiny_lines(routine, seed, sp))
    if routine in MID and hand:
        lines.extend(mid_lines(routine, seed, sp))
    if routine in GEO and hand:
        lines.extend(geo_lines(routine, seed, sp))
    if routine in ORD and hand:
        lines.extend(ord_lines(routine, seed, sp))
    if routine in TAK and hand:
        lines.extend(tak_lines(routine, seed, sp))
    if routine in CARD and hand:
        lines.extend(card_lines(routine, seed, sp))
    if routine in SHOOT and hand:
        lines.extend(shoot_lines(routine, seed, sp))
    if routine in UNPACK and hand:
        lines.extend(unpack_lines(routine, seed, sp))
    if routine in PROMPT and hand:
        lines.extend(prompt_lines(routine, seed, sp))
    if routine in STOP and hand:
        lines.extend(stop_lines(routine, seed, sp))
    if routine in KICK and hand:
        lines.extend(kick_lines(routine, seed, sp))
    if routine in PASS and hand:
        lines.extend(pass_lines(routine, seed, sp))
    if routine in LEAF and hand:
        lines.extend(leaf_lines(routine, seed, sp))
    if routine in SWAP and hand:
        lines.extend(swap_lines(routine, seed, sp))
    if routine in FOUL and hand:
        lines.extend(foul_lines(routine, seed, sp))
    if routine in GOAL and hand:
        lines.extend(goal_lines(routine, seed, sp))
    if routine in VIEW and hand:
        lines.extend(view_lines(routine, seed, sp))
    if routine in LAST and hand:
        lines.extend(last_lines(routine, seed, sp))
    if routine in DEAD and hand:
        lines.extend(dead_lines(routine, seed, sp))
    if routine in SCREENS and hand:
        lines.extend(screens_lines(routine, seed, sp))
    if routine in MATCH and hand:
        lines.extend(match_lines(routine, seed, sp))
    if routine in PRESS and hand:
        lines.extend(press_lines(routine, seed, sp))
    if routine in LAST73 and hand:
        lines.extend(last73_lines(routine, seed, sp))
    if os.environ.get('GOAL2_HARNESS_STEER', '1') == '1' and hand:     # T37: GOAL2_HARNESS_STEER=0 reproduces the cases without it
        import steering
        lines.extend(steering.steer_lines(routine, seed, sp, far))
    if entry:
        lines.extend(entry.get('lines', []))                      # T43 M2: the data placed by the search; last, where the search appends it (T44)
    lines.extend(chain or [])
    return '\n'.join(lines) + '\n'


def nested_spans(sp):
    """Where the ten-byte record of `nested_lines` may start, as ranges of stack offsets. It stays clear of the entry's words and of the
    stack words the routine pushes below SP (BP, locals, a call's words): the re-review of PR #79 saw the offset land on the pushed BP at
    SP=0x2000. At least one range is non-empty for every SP of 0 to 0xFFFF (a test runs them all, so `rng.choice` below cannot raise)."""
    lo = max(0, sp - 0x100)
    hi = min(0x10000, sp + 0x300)
    return [(a, b) for a, b in ((lo, sp - 0x80 - 10), (sp + 0x20, hi - 12)) if b > a]


def nested_lines(seed, sp):
    """The first argument word of the entry (the one `contests.nested` reads as BP+4 once the routine has built its frame) points
    inside the filled part of the stack, and the far pointer it names (offset at +6, segment at +8) is aimed, in about two cases of three,
    at the data segment's filled bytes (the others get a random segment), so `nested` reads what a caller's frame holds. Later lines override the generic ones; an own random stream
    leaves the generic part unchanged (`frames=False` is the T31/T34 receipts' generator exactly). In the other half of the
    cases the word stays as the generic fill left it, a random value that mostly points outside every filled region.
    Only near entries: the argument is at SP+2 (a far entry has the return segment there; `NESTED` holds near entries only, a test says so)."""
    rng = random.Random(seed * 1299709 + 31)
    if rng.random() < 0.5:
        return []
    a, b = rng.choice(nested_spans(sp))
    pointer = rng.randrange(a, b)
    segment = rng.choice([DS_LINEAR >> 4, DS_LINEAR >> 4, rng.randrange(1 << 16)])
    offset = rng.randrange(0x7000, 0xA000) if segment == DS_LINEAR >> 4 else rng.randrange(1 << 16)
    arg0 = SS * 16 + ((sp + 2) & 0xFFFF)
    return [f'mem {arg0:#x} {pointer.to_bytes(2, "little").hex()}',
            f'mem {SS * 16 + pointer + 6:#x} {offset.to_bytes(2, "little").hex()}',
            f'mem {SS * 16 + pointer + 8:#x} {segment.to_bytes(2, "little").hex()}']


def pilot_lines(routine, seed, sp):
    """T41: the data the pilot routines follow. `7B77` takes a far pointer to a record as its argument, reads a word of the record (an
    index) and a byte, and reaches a table through a far pointer in DS: with random memory every pointer lands in zeros, so the
    byte the routine tests at the end of its path is zero and one side of that jump is never taken. For about 6 cases in 10 the
    argument, the record, and the two tables are placed in the filled part of DS, the index small and the bytes zero or not."""
    if os.environ.get('GOAL2_HARNESS_PILOT', '1') != '1':
        return []
    rng = random.Random(seed * 3571 + 41)
    if routine == '0791:D5C1':
        # the table at DS:0A90 that the random index selects a byte of: distinct bytes, so a read one byte off shows
        return [f'mem {DS_LINEAR + 0xA90:#x} {bytes(rng.randrange(256) for _ in range(16)).hex()}'] if rng.random() < 0.5 else []
    if routine != '0791:7B77':
        return []
    if rng.random() >= 0.6:
        return []
    seg = DS_LINEAR >> 4
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    record, table, other = rng.randrange(0x4000, 0x6000), rng.randrange(0x6100, 0x7000), rng.randrange(0x7100, 0x8000)
    index = rng.randrange(0, 11)
    entry = table + 20 * index
    lines = [f'mem {SS * 16 + ((sp + 4) & 0xFFFF):#x} {word(record)}{word(seg)}',            # the far pointer argument, at BP + 6
             f'mem {DS_LINEAR + 0xA91B:#x} {word(table)}{word(seg)}',                        # the far pointer to the table of 20-byte entries
             f'mem {DS_LINEAR + 0xA917:#x} {word(other)}{word(seg)}',                        # the far pointer to the table of 191-byte entries
             f'mem {DS_LINEAR + record + 0xD:#x} {word(index)}',                             # the record's index
             f'mem {DS_LINEAR + record + 6:#x} {rng.choice([0, 1, 2, 0x80, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + entry:#x} {rng.choice([0, 1, 5, 0xBE, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + entry + 6:#x} {rng.choice([0, 0, 1, 3, rng.randrange(256)]):02x}',
             f'mem {DS_LINEAR + 0x668:#x} {rng.randrange(256):02x}{(rng.randrange(255) + 1):02x}',                  # the two bytes the side (al = 0 or 1) selects: not equal, so swapping the side shows
             f'mem {DS_LINEAR + 0x8321:#x} {word(rng.choice([4, 5, 5, 6, rng.randrange(1 << 16)]))}']                # the counter the routine compares with 5 (jae)
    return lines


def shape2_path(routine, seed):
    """T42: which path of the holder's decisions a seed is steered along, one choice for the data (`shape2_lines`) and for the answers
    (`shape2_script`) so that they agree. The first gate run found what coverage alone does not: every line, arc and outcome was reached, but
    a threshold mutant (`< -8` for `< -7`) differs only on the exact boundary product, the idiv divisor only on a non-zero table byte, and the
    deep branches were reached on seeds beyond the first 120 that the gate runs. So each path is chosen on its own share of the seeds, with
    the boundary values of its tests."""
    if os.environ.get('GOAL2_HARNESS_SHAPE2', '1') != '1' or routine not in SHAPE2:
        return 'generic'
    rng = random.Random(seed * 104729 + 4242)
    if routine == '0791:4E28':
        return rng.choice(['dispatch', 'dispatch', 'dispatch', 'dispatch', 'shot', 'shot', 'generic', 'generic'])
    return rng.choice(['far_back', 'far_back', 'choose', 'choose', 'template1', 'template1', 'template0', 'template0', 'point', 'point', 'point', 'keeper', 'keeper', 'keeper', 'generic', 'generic', 'generic'])


def shape2_script(routine, seed, generic):
    """T42: the answers of the scripted callee for the holder's decisions. The generic answers are mostly 0, 1, 2 and 5, so the decisions that
    test AL of a callee's answer (zero or not) at a deep call are reached on few cases. The answers of a steered seed (`shape2_path`) start
    with the ones that carry the routine along its path, then come from an alphabet where AL is zero half the time. Own random stream."""
    path = shape2_path(routine, seed)
    rng = random.Random(seed * 8191 + 42)
    alphabet = [0, 0, 0, 0x100, 0x100, 1, 0x101, 2, 5, 0xFF]
    zero, nonzero = (lambda: rng.choice([0, 0x100])), (lambda: rng.choice([1, 0x101, 2, 5]))
    prefix = None
    if path == 'dispatch':
        # 4E28 past the shot and the pass to the dispatch on the position: 261A any, 2BE5 twice (the answers 0 or -1, then 0 or 1: the product of the record's
        # byte 1 and the second is a boundary of the pass test), 261A not 1
        prefix = [rng.choice([0, 5]), rng.choice([0, 0xFF, 0xFE]), rng.choice([1, 1, 0]), rng.choice([0, 2, 3])]
    elif path == 'far_back':
        # 5049: 2C29 AL != 0, 474D any, 045D AL = 0 (the keeper does not hold the ball), 4354 any, 40BC AL = 0, 2F28 AL = 0 (not near the goal), 2BE5 = 1
        # (the record's byte 1 near -20 makes the product a boundary of the far-back test), then 06D0(4): AL = 0 calls 4E28, AL != 0 calls 3EF8
        prefix = [nonzero(), 0x55, zero(), 7, zero(), zero(), 1, rng.choice([0, 0x100, 1, 0x101])]
    elif path == 'choose':
        # not far back (the product is above the boundary), 26D7 either way, 06FA AL = 0, then the idiv of the table byte at +0xE and 06D0 with its quotient
        prefix = [nonzero(), 0x55, zero(), 7, zero(), zero(), 1, rng.choice([0, 0x100, 1, 0x101]), zero(), rng.choice([0, 0x100, 1])]
    elif path == 'template1':
        # near the goal (2F28 AL != 0) with the flag at DS:8303 set: 2EF0 answers either way (AL != 0: 3EDF; AL = 0: 06D0 either way, AL != 0 selects the
        # template 0x12 of 3EC5)
        prefix = [nonzero(), 0x55, zero(), 7, zero(), nonzero(), rng.choice([zero(), nonzero()]), rng.choice([zero(), nonzero()]), 0x55]
    elif path == 'template0':
        # near the goal with the flag clear: 500C either way (AL = 0: the record's table byte and 06D0 decide near_goal again), then 3EC5 with the template 0x11
        prefix = [nonzero(), 0x55, zero(), 7, zero(), nonzero(), rng.choice([zero(), nonzero()]), rng.choice([zero(), nonzero()]), 0x55]
    elif path == 'point':
        # 40BC AL != 0: the branch that reads the point word at DS:0646 for 2C86; 500C AL = 0 (no attempt yet), so the distance test (the record's byte 0 at
        # its boundary) decides whether 261A and the 2BE5 product follow
        prefix = [nonzero(), 0x55, zero(), 7, nonzero(), 0x55, zero(), 0x55, rng.choice([1, 2, 0xFF])]
    elif path == 'keeper':
        # 045D AL != 0: the keeper holds the ball; the record's bytes 1 and 8 near 0x1A decide which call follows (3BEE, or 2BE5 and the stores)
        prefix = [nonzero(), 0x55, nonzero(), 0x55, rng.choice([1, 2, 0xFF]), 0x55]
    elif path == 'shot':
        # 4E28: 261A = 0 and 2BE5 = 1 make the product (the record's byte 1, 26) above the floor, so the shot is considered: byte 0 at its boundary
        prefix = [0, 1]
    if prefix is None:
        return generic
    return (prefix + [rng.choice(alphabet) for _ in range(32)])[:40]


def shape2_lines(routine, seed, sp):
    """T42: the data the holder's decisions follow. Both routines are `ret 2` nested routines: the argument at SP + 2 is the parent's BP,
    the far pointer at [parent + 6] names the holder's record, and the record's bytes decide (0 and 1: the distance and side, 6: the
    position, 8: the other player, 0xD: the index of the pitch record, 0xE its signed high byte). With random memory the parent is
    a pointer into zeros and every case takes the same path. A steered seed (`shape2_path`) gets the chain placed in the filled part,
    with the bytes the branches of its path test, boundary values among them. The position the dispatch tests is the byte 6 of the
    pitch table's entry that `player_record` leaves in ES:DI (saved at [bp - 4]), and the idiv of `5049` divides its byte 0xE."""
    path = shape2_path(routine, seed)
    if path == 'generic':
        return []
    rng = random.Random(seed * 6700417 + 42)
    seg = DS_LINEAR >> 4
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    parent = rng.randrange(0x6000, 0x7000)
    record = rng.randrange(0x4000, 0x6000)
    byte = lambda *special: rng.choice(list(special) + [rng.randrange(256)])
    position = rng.choice([3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, rng.randrange(256)])
    byte1 = {'dispatch': byte(0xF8, 0xF7, 0xF9, 0x1A, 1, 0x7F), 'far_back': rng.choice([0xE6, 0xEC, 0xEC, 0xEC, 0xED]),
             'choose': byte(1, 2, 0x7F, 0x1A), 'template1': byte(1, 0x1A), 'template0': byte(1, 0x1A), 'point': byte(1, 0x1A, 0x7F),
             'keeper': rng.choice([0x1A, 0x1B, 0x19, 0x1B, 0x19, 0xE6]), 'shot': 0x1A}[path]
    byte0 = {'shot': rng.choice([3, 4, 0xFD, 0xFC, 2, 0xFE]), 'point': rng.choice([1, 2, 0xFE, 0xFF, 3])}.get(path, byte(0, 1, 2, 3, 0x80, 0xFF))
    byte8 = rng.choice([0x1A, 0x1B, 0x1A, 0x1B, 0xE6, 0x19]) if path == 'keeper' else byte(0x1A, 0x1A, 0, 1)
    fields = {0: byte0, 1: byte1, 6: byte(0, 1, 2), 8: byte8, 0xD: byte(0, 1, 2, 5, 9), 0xE: 0}
    flag = {'template1': 1, 'template0': 0}.get(path, rng.choice([0, 1]))
    lines = [f'mem {SS * 16 + ((sp + 2) & 0xFFFF):#x} {word(parent)}',                      # the argument: the parent's BP
             f'mem {SS * 16 + parent + 6:#x} {word(record)}{word(seg)}']                  # the far pointer at [parent + 6]
    for offset, value in fields.items():
        lines.append(f'mem {DS_LINEAR + record + offset:#x} {value:02x}')
    table = rng.randrange(0x6100, 0x7000)
    entry = table + 0x14 * fields[0xD]
    lines.append(f'mem {DS_LINEAR + 0xA91B:#x} {word(table)}{word(seg)}')
    lines.append(f'mem {DS_LINEAR + entry + 6:#x} {position:02x}')
    lines.append(f'mem {DS_LINEAR + entry:#x} {rng.randrange(256):02x}')
    lines.append(f'mem {DS_LINEAR + entry + 0xE:#x} {byte(2, 3, 0x7F, 0x80, 0xFD, 0xFF):02x}')   # the byte 5049 divides by 2 (signed)
    lines.append(f'mem {DS_LINEAR + 0x8303:#x} {flag:02x}')                                      # the flag 5049 tests and clears
    lines.append(f'mem {DS_LINEAR + 0x646:#x} {word(rng.randrange(1, 1 << 16))}')               # the point word 5049 passes to 2C86
    lines.append(f'mem {DS_LINEAR + 0x7E4:#x} {bytes(rng.choice([0, 1, 2, rng.randrange(256)]) for _ in range(4)).hex()}')   # the tables indexed by the side
    return lines


def pilot_script(routine, seed, generic):
    """T41: the answers of the scripted callee for the pilot routines, in the order of the routine's own guest calls. For about half the
    seeds the first calls are answered so that the routine goes on (the guard calls answer AL = 0, the compares go the way that
    continues, with a chance of the way that stops); the rest of the script, and the other seeds, are the generic one. Own random
    stream, so the generic part of every other case is unchanged."""
    if routine not in PILOT or os.environ.get('GOAL2_HARNESS_PILOT', '1') != '1':      # T43: GOAL2_HARNESS_PILOT=0 reproduces the cases without T41's steering
        return generic
    rng = random.Random(seed * 2750159 + 41)
    if rng.random() < 0.5:
        return generic
    nonzero = lambda: rng.choice([1, 2, 3, 0x7F, 0x80, 0xFF, 0x101, 0x1FF])
    signed = lambda v: v - 0x10000 if v & 0x8000 else v
    values = [0, 1, 5, 0x7FFF, 0x8000, 0xFFFF, rng.randrange(1 << 16)]
    s = []
    if routine == '0791:D5C1':
        s.append(rng.choice([0, 1, 2, 5, 9, rng.randrange(1 << 16)]))                       # 214B:06B1(10): the index
        s += [0 if rng.random() < 0.9 else nonzero() for _ in range(2)]                    # 0791:2956 twice: AL = 0 goes on
        s.append(rng.choice([0, 1, 0, 1, nonzero()]))                                       # 214B:06FA: the side, [bp - 1]
        first = rng.choice(values)                                                          # 0791:278A: the first result
        second = rng.choice([first - 1 if first else 0, 0, first // 2, first, first + 1 & 0xFFFF, rng.choice(values)])
        s += [first, second]                                                                # 0791:278A: jb wants second < first
        if rng.random() < 0.4:
            s += [0, rng.choice([0, nonzero()])]                                            # 0791:26D7 AL = 0, then 214B:06D0
        else:
            s.append(nonzero())                                                             # 0791:26D7 AL != 0
        q1 = rng.choice(values)
        q2 = rng.choice([v for v in values if signed(v) > signed(q1)] or [q1]) if rng.random() < 0.75 else rng.choice([q1, q1, rng.choice(values)])
        s += [rng.randrange(1 << 16), q1, rng.randrange(1 << 16), q2]                       # 1771:2FFB, 214B:06B1, 1771:2FFB, 214B:06B1: jle wants q2 > q1
    return (s + generic)[:32]


def idiom_probe_lines(routine, seed):
    """T40: the inputs of the two idiom probes at the edges the helpers have (a length of 0 and of 255, an index at or below 0, a
    negative count, a width or maximum with the sign bit, a negative long, a total over 255). Own random stream; later lines override."""
    rng = random.Random(seed * 104729 + 40)
    word = lambda: rng.choice([0, 1, 2, 3, 5, 9, 10, 0x7F, 0xFF, 0x100, 0x7FFF, 0x8000, 0x8001, 0xFFFE, 0xFFFF, rng.randrange(1 << 16), rng.randrange(1 << 16)])
    out = []
    if routine == '0791:FFF4':
        first = 0
        for off in (0xA000, 0xA100):
            n = rng.choice([0, 1, 2, 5, 40, 100, 127, 128, 200, 254, 255, rng.randrange(256)])
            first = first or n
            body = bytes([n]) + bytes(rng.choice([0x20, 0x30, 0x41, 0x7A, rng.randrange(256)]) for _ in range(n))
            out.append(f'mem {DS_LINEAR + off:#x} {body.hex()}')
        ax, bx, cx, dx = word(), word(), word(), word()
        if rng.random() < 0.4:
            ax = rng.choice([0, 1, first, first + 1, 0xFFFF, 0x8000])      # the index of Copy at 0, at the last character, one past, below 0
        if rng.random() < 0.3:
            bx = rng.choice([0, 1, first, 0xFF, 0x7FFF, 0x8000, 0xFFFF])    # the count of Copy and the maximum of Str
        if rng.random() < 0.4:
            dx = rng.choice([0x8000, 0xFFFF, 0xFFFE, 0x8001])               # a negative long
        for name, lo in (('eax', ax), ('ebx', bx), ('ecx', cx), ('edx', dx)):
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | lo & 0xFFFF:#x}')
    else:
        for name in ('eax', 'ebx', 'ecx'):
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | word():#x}')
    return out


def t34_lines(routine, seed, sp, far=True):
    """Extra case lines for the T34 routines (later lines override the generic ones): registers and stack words steered
    to the branches, a port variant where the routine has one. Own random stream, so the generic part is unchanged."""
    rng = random.Random(seed * 7919 + 13)
    out = []
    stack = SS * 16 + ((sp + 4) & 0xFFFF)   # the first argument word of a far entry (the offset wraps in SS, `args` reads on)
    pointer = lambda: rng.randrange(0x34A40, 0x37A00)
    if routine == '23E4:0294':
        def pick():
            return rng.choice([0, 1, 2, 0x7FFF, 0x8000, 0x8001, 0xFFFF, 0xFFFE, 0x0100, rng.randrange(1 << 16), rng.randrange(1 << 16)])
        zero = rng.random() < 0.08
        words = {'eax': pick(), 'edx': pick(), 'ebx': 0 if zero else pick(), 'ecx': 0 if zero else pick()}
        if rng.random() < 0.3:
            words['edx'] = rng.choice([0, 0xFFFF]) if rng.random() < 0.5 else words['edx']
        for name, lo in words.items():
            out.append(f'reg {name} {rng.randrange(1 << 16) << 16 | lo:#x}')
        out.append(f'reg eflags {rng.randrange(1 << 16) & 0x8D5 | 0x202 | (rng.randrange(2) << 10):#x}')
    elif routine in ('214B:1C86', '214B:1D6F'):
        byte = routine == '214B:1D6F'
        lin = pointer()
        seg, off = lin >> 4, lin & 0xF | (rng.randrange(0, 0x400) << 4 if rng.random() < 0.0 else 0)
        lo = rng.choice([0, 1, 5, 100, 0x7FFE, 0x8000, rng.randrange(1 << 16)]) & (0xFF if byte and rng.random() < 0.7 else 0xFFFF)
        hi = (lo + rng.choice([0, 1, 2, 9, 99, 0x7FFF, rng.randrange(1 << 16)])) & 0xFFFF
        lo2, hi2 = (lo & 0xFF, hi & 0xFF) if byte else (lo, hi)
        v = rng.choice([lo2, hi2, (lo2 + hi2) // 2, (lo2 - 1) & 0xFFFF, (hi2 + 1) & 0xFFFF, rng.randrange(1 << 16)])
        if rng.random() < 0.5:
            delta = rng.choice([1, 2, 3, 5, 0x7FFF, 0x8000, 0xFFFF, 0xFFFE, 0xFFFB, rng.randrange(1 << 16)])
        else:
            delta = ((hi2 - v) if rng.random() < 0.5 else (lo2 - v - rng.choice([0, 1, 2]))) & 0xFFFF
        words = [delta, hi, lo, off, seg]           # arg 0 is nearest the return address
        for k, w in enumerate(words):
            out.append(f'mem {stack + 2 * k:#x} {w.to_bytes(2, "little").hex()}')
        out.append(f'mem {lin:#x} {(v & 0xFFFF).to_bytes(2, "little").hex()}')
        if rng.random() < 0.5:
            out.append('variant wrap-high-inclusive')
    elif routine == '235C:0000':
        lin = pointer()
        # the popped words: SI, DX (sp), CX = offset and BX = segment of the register record (sp + 4, sp + 6)
        out.append(f'mem {SS * 16 + ((sp + 4) & 0xFFFF):#x} {(lin & 0xF).to_bytes(2, "little").hex()}')
        out.append(f'mem {SS * 16 + ((sp + 6) & 0xFFFF):#x} {(lin >> 4).to_bytes(2, "little").hex()}')
        out.append(f'fill 0 0x400 {seed * 2 + 5} full')       # the interrupt vector table the handler is read from
    return out


def wave1_lines(routine, seed, sp):
    """T36: extra case lines for the wave-1 routines, in a stream of their own (the generic part of every case is unchanged):
    pointers aimed at the filled data, small record indexes, counts that reach the branches of a copy, the flag the scripted
    callee leaves for a key-wait loop, a port variant. Later lines override earlier ones."""
    rng = random.Random(seed * 3571 + 17)
    far = WAVE1[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)          # the stack word `mem.arg(k)` reads
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    region = lambda: rng.randrange(0x34A40, 0x37800)

    def far_to(off, lin=None):                                     # a far pointer at DS:off to a linear address of the filled data
        lin = region() if lin is None else lin
        out.append(f'mem {ds(off):#x} {word(lin & 0xF)}{word(lin >> 4)}')
        return lin

    def pair(lin):                                                 # (segment, offset) of a linear address, the offset anywhere
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    if routine in ('23E4:025D', '23E4:08BF'):
        n = rng.choice([0, 1, 2, 7, 8, 9, 10, 16, 17, 33, 100, 255, 300])
        shift = rng.choice([0, 0, 1, 5, 16, 100, 255]) if routine == '23E4:08BF' else 0
        src = region()
        eff = src + shift                       # where the copy starts reading: 08BF adds `bh` (shift) to the source offset
        mode = rng.choice(['apart', 'forward', 'forward', 'backward', 'same', 'wrap'])
        if mode in ('forward', 'backward'):
            # PR #82 re-review F1: a copy that overlaps and is long enough for the block-read path (n > 8). Only a FORWARD overlap
            # (destination above the source) makes a block read differ from the CPU's byte at a time; backward and `same` do not.
            n = rng.choice([9, 10, 16, 17, 33, 100, 255, 300])
        dst = {'apart': eff + 0x800 + rng.randrange(0, 0x400), 'forward': eff + rng.randrange(1, 9), 'backward': eff - rng.randrange(1, 9),
               'same': eff, 'wrap': region()}[mode]
        sseg, soff = pair(src)
        dseg, doff = pair(dst)
        if mode == 'wrap':
            sseg, soff = (src >> 4) - 0xFFF, (src & 0xF) + 0xFFF0
            dseg, doff = (dst >> 4) - 0xFFF, (dst & 0xF) + 0xFFF0
        first_word = n if routine == '23E4:025D' else (shift << 8) | n
        vals = [first_word, doff, dseg, soff, sseg]
        for k, v in enumerate(vals):
            out.append(f'mem {arg(k):#x} {word(v)}')
    elif routine in ('214B:06D0', '0791:287C'):
        seed_at = far_to(0xA978)
        out.append(f'mem {seed_at:#x} {word(rng.randrange(1 << 16))}')
        if routine == '214B:06D0':
            out.append(f'mem {arg(0):#x} {word(rng.choice([0, 1, 2, 3, 100, 0xFFFF, rng.randrange(1 << 16)]))}')
    elif routine == '214B:09A7':
        zf = [rng.randrange(2) for _ in range(rng.choice([1, 2, 3, 4, 5, 6]))]
        if not any(zf[(n - 1) % len(zf)] == 0 for n in range(3, 60, 2)):
            zf[2 % len(zf)] = 0
        out.append('zf ' + ' '.join(map(str, zf)))
        out.append(f'fill {ds(0xA000):#x} 0x1000 {seed * 2 + 7} full')      # the key byte DS:A976 and its neighbour
    elif routine in ('214B:1560', '000E:05F6'):
        out.append(f'fill {ds(0xA000):#x} 0x1000 {seed * 2 + 7} full')
        if routine == '000E:05F6':
            for k in range(3):
                out.append(f'mem {arg(k):#x} {word(rng.choice([0, 0, 0x100, 0x200, 1, 0x7F, rng.randrange(1 << 16)]))}')
    elif routine == '0791:E2A0':
        out.append(f'mem {ds(0xC1B):#x} {word(rng.choice([0, 5, 10, 11, 12, 13, 20, rng.randrange(1 << 16)]))}')
    elif routine in ('1771:2FFB', '1771:2FAD', '1771:30D9'):
        base = far_to(0xA91B)
        n = rng.choice([0, 1, 2, 3, 11, 50, 100, rng.randrange(1 << 16)])
        out.append(f'mem {arg(0):#x} {word(n)}')
        if routine == '1771:30D9' and n <= 100:
            # the record's byte +1 is compared with 0x15: aim at the boundary, with the two bytes the difference is made of
            rec = base + n * 0x14
            out.append(f'mem {rec + 1:#x} {rng.choice([0x14, 0x15, 0x15, 0x16, rng.randrange(256)]):02x}')
            out.append(f'mem {rec + 3:#x} {rng.randrange(256):02x}{rng.randrange(256):02x}{rng.randrange(256):02x}')
        if routine == '1771:2FAD':
            out.append(f'fill {ds(0xE00):#x} 0x200 {seed * 2 + 9} full')
    elif routine == '1771:13D0':
        country = rng.choice([0, 1, 2, 5])
        base = far_to(0xA917) + country * 0xBF                     # the country record; its first 22 bytes are the squad words
        far_to(0xA91B)
        out.append(f'mem {arg(0):#x} {word(country)}')
        out.append(f'fill {base:#x} 0x16 {seed * 2 + 11} small')   # eleven small player indexes, so the records stay in the data
        out.append(rng.choice(['variant aggregate-divisor-ten', 'variant omit-1771-13d0', '#', '#', '#']))
    return out


def news1_lines(routine, seed, sp):
    """T46: extra case lines for the news routines, in a stream of their own (the generic part of every case is unchanged).
    `center_text` gets a text length, a width and `bump` (a string producer that grows the text). The others read the parent's frame
    (the pointer at [bp + 4]: the fixture, its side byte, a slot word, a country index) and the tables DS:A917 / A91B / A923 / A91F / 9B68 / 9B6C
    the generic fill leaves as random garbage (a pointer into it is out of range, or reads zeros): `news1_world` lays out small valid records,
    so a mutant that reads another word of a record changes a call argument. The scripted answers are small values (the draws 1 to 3,
    the 0 or 1 of 214B:06FA, the ratings of 1771:10E7)."""
    rng = random.Random(seed * 7919 + 46)
    out = []
    if routine == '000E:03C4':
        bp = (sp - 2) & 0xFFFF                                   # a near entry: `enter` pushes BP at sp - 2 and BP is that SP
        text0 = rng.choice([0, 1, 2, 5, 0x20, 0x4E, 0x4F, 0x50, 0x51, rng.randrange(256)])
        width = (text0 + rng.choice([0, 0, 1, 2, 3, 5, 9, 20, 0x50, 0x51, 0xFFFF - text0 if rng.random() < 0.05 else 4])) & 0xFFFF
        out.append(f'mem {SS * 16 + ((bp - 0x51) & 0xFFFF):#x} {text0:02x}')
        out.append(f'mem {SS * 16 + ((bp + 4) & 0xFFFF):#x} {width & 0xFF:02x}{width >> 8:02x}')
        out.append(f'bump {SS * 16 + ((bp - 0x51) & 0xFFFF):#x}')
        return out
    news1_world(routine, rng, sp, out)
    answers = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5, 0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]
    out.append('script ' + ' '.join(str(rng.choice(answers[:8] if rng.random() < 0.6 else answers)) for _ in range(32)))
    return out


def small_lines(routine, seed, sp):
    """T47: extra case lines for the small routines, in a stream of their own: the arguments the generic fill leaves random (far pointers, set
    elements, counts, keys) placed where the routine's branches are, with the values at their boundaries."""
    rng = random.Random(seed * 6571 + 47)
    far = SMALL[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    region = lambda: rng.randrange(0x34A40, 0x37800)

    def pair(lin):                                                  # (segment, offset) of a linear address, the offset anywhere
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):                                                 # arguments k (offset) and k + 1 (segment): a far pointer to a linear address
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def cell(lin, v, size=1):
        out.append(f'mem {lin:#x} ' + (f'{v & 0xFF:02x}' if size == 1 else word(v)))

    elements = [0, 1, 2, 3, 7, 8, 9, 15, 16, 17, 31, 32, 33, 0x20, 0x21, 0xFFFF, 0x100, rng.randrange(1 << 16)]
    if routine == '23E4:0900':                                       # src off, src seg, dst off, dst seg; the two 32-byte sets overlap sometimes
        src = pointer(0)
        gap = rng.choice([0, 2, 4, 30, 32, 40, -2, -4, -30, 0x400, 0x400])
        dst = src + gap
        seg, off = pair(dst)
        put(2, off)
        put(3, seg)
        if rng.random() < 0.3:
            out.append(f'fill {src:#x} 0x40 {seed * 2 + 3} {rng.choice(["small", "sparse"])}')
    elif routine == '23E4:0831':                                     # leading << 8 | length, source off, source seg, dest off, dest seg
        leading, length = rng.choice([0, 1, 5, 16, 31, 32, 33, 255]), rng.choice([0, 1, 5, 16, 31, 32, 33, 255])
        if rng.random() < 0.5:
            leading = rng.randrange(0, 33)
            length = rng.randrange(0, 33 - leading)
        put(0, leading << 8 | length)
        pointer_off = pointer(1)
        seg, off = pair(region())
        put(3, off)
        put(4, seg)
    elif routine in ('214B:0C79', '214B:0CA1', '214B:0CF4'):         # off, seg, k
        lin = pointer(0)
        put(2, rng.choice(elements))
        cell(lin, rng.choice([0, 0xFF, 0x55, 0xAA, rng.randrange(256)]))
    elif routine == '214B:0CCB':                                     # flag, off, seg, k
        put(0, rng.choice([0, 1, 0xFF, 0x100, 0x101, rng.randrange(1 << 16)]))
        lin = pointer(1)
        put(3, rng.choice(elements))
        cell(lin, rng.choice([0, 0xFF, 0x55, 0xAA, rng.randrange(256)]))
    elif routine == '214B:007B':                                     # count, b off, b seg, a off, a seg
        put(0, 0 if seed % 40 == 7 else rng.choice([1, 1, 2, 3, 7, 16, 33, 100, 255]))      # a count of 0 is 65,536: three cases in 120, not by chance
        b = pointer(1)
        a = b + rng.choice([0, 1, 2, 5, 0x400, -3, 0x400, 0x800])
        seg, off = pair(a)
        put(3, off)
        put(4, seg)
    elif routine == '23E4:075A':                                     # char, dest off, dest seg
        put(0, rng.choice([0, 0x41, 0x7F, 0x80, 0xFF, 0x141, rng.randrange(1 << 16)]))
        if rng.random() < 0.2:                                       # the offset at the end of its segment: the second byte wraps
            lin = region() | 0xF
            put(1, 0xFFFF)
            put(2, (lin >> 4) - 0xFFF)
        else:
            pointer(1)
    elif routine in ('214B:13F6', '214B:14AC'):                      # limit, off, seg; the key at DS:A976
        word_form = routine == '214B:14AC'
        key = rng.choice([0xAD, 0xAB, 0xB2, 0xB0, 0xAC, 0xB1, 0xAC, 0xB1, rng.randrange(256)])
        out.append(f'mem {ds(0xA976):#x} {key:02x}')
        limit = rng.choice([0, 1, 2, 3, 9, 0xFF, 0x100, 0x7FFF, 0xFFFF, rng.randrange(1 << 16)])
        put(0, limit)
        lin = pointer(1)
        mask = 0xFFFF if word_form else 0xFF
        if key == 0xAC:                                              # the decrement stops at 1: the cell at 0, 1, 2 and 3
            current = rng.choice([0, 1, 2, 2, 3, mask, rng.randrange(mask + 1)])
        elif key == 0xB1:                                            # the increment stops at the limit: the cell next to it
            current = rng.choice([(limit - 1) & mask, limit & mask, limit & mask, (limit + 1) & mask, 0, rng.randrange(mask + 1)])
        else:
            current = rng.choice([0, 1, 2, (limit - 1) & mask, limit & mask, (limit + 1) & mask, mask, rng.randrange(mask + 1)])
        cell(lin, current, 2 if word_form else 1)
        if word_form:
            out.append(f'mem {lin + 1:#x} {(current >> 8) & 0xFF:02x}')
    elif routine == '214B:158E':                                     # the parent frame, value one, value two
        parent = (sp + 0x20 + 2 * rng.randrange(0x80)) & 0xFFFF
        put(0, parent)
        put(1, rng.randrange(1 << 16))
        put(2, rng.randrange(1 << 16))
        stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
        for k in (10, 14):
            seg, off = pair(region())
            stack(parent + k, off)
            stack(parent + k + 2, seg)
    elif routine == '214B:2000':                                     # hi, lo, off, seg: signed, the cell at the edges
        lo = rng.choice([0, 1, 5, 0xFFFB, 0xFFFF, 0x8000, 0x7FFF, 0x7FFE, rng.randrange(1 << 16)])
        hi = (lo + rng.choice([-2, -1, 0, 1, 2, 10, 0x8000, rng.randrange(1 << 16)])) & 0xFFFF
        put(0, hi)
        put(1, lo)
        lin = pointer(2)
        cell(lin, rng.choice([lo - 1, lo, lo + 1, hi - 1, hi, hi + 1, 0, 0x8000, 0x7FFF, rng.randrange(1 << 16)]), 2)
    elif routine in ('0791:D016', '0791:D032'):                      # index (arg 1), far pointer (args 2 and 3); the bytes at +3 and +5
        put(1, rng.choice([0, 1, 2, 5, 20, 0x100, rng.randrange(1 << 16)]))
        lin = pointer(2)
        for k in (3, 5):
            cell(lin + k, rng.choice([0, 1, 0xFE, 0xFF, rng.randrange(256)]))
        for k in range(0, 0x40):
            if rng.random() < 0.1:
                cell(lin + k, rng.choice([0, 0xFE, 0xFF]))
    elif routine == '0791:3C20':                                     # side; DS:8326 set or clear; the statistic byte near 0xFF
        side = rng.choice([0, 1, 2, 3, 0x7F, 0x80, 0xFF, rng.randrange(1 << 16)])
        put(0, side)
        out.append(f'mem {ds(0x8326):#x} {rng.choice([0, 0, 0, 1, 2, 0xFF]):02x}')
        sb = side & 0xFF
        sb = sb - 256 if sb >= 128 else sb
        cell(ds((sb * 10 + 0x7B82) & 0xFFFF), rng.choice([0, 1, 0xFE, 0xFF, rng.randrange(256)]))
    elif routine == '0791:DDCB':                                     # the game record at DS:A923: team byte at +1, three words by team
        game = region()
        out.append(f'mem {ds(0xA923):#x} {word(game & 0xF)}{word(game >> 4)}')
        team = rng.choice([0, 1, 2, 5, 10, 40, 0x7F, 0x80, 0xFF, rng.randrange(256)])
        cell(game + 1, team)
        values = [0, 1, 2, 3, 0xFFFF, 0x8000, 0x7FFF, 0xFFFE, rng.randrange(1 << 16)]
        out.append(f'mem {ds((team * 2 + 0x6D18) & 0xFFFF):#x} {word(rng.choice(values))}')
        out.append(f'mem {game + ((team * 2) & 0xFFFF) + 0x5E:#x} {word(rng.choice(values))}')
        out.append(f'mem {game + ((team * 2) & 0xFFFF) + 0x52:#x} {word(rng.choice(values))}')
    elif routine == '214B:00DB':                                     # count (signed), the word whose low byte is stored, far pointer
        put(0, rng.choice([0, 1, 2, 3, 5, 17, 40, 0xFFFF, 0x8000, 0x7FFF if rng.random() < 0.02 else 4]))
        put(1, rng.choice([0, 0x41, 0xFF, 0x1234, rng.randrange(1 << 16)]))
        pointer(2)
    elif routine == '214B:1E09':                                     # count
        put(0, rng.choice([0, 0, 1, 2, 0x100, 0xFFFF, rng.randrange(1 << 16)]))
    elif routine == '214B:1E75':                                     # DS:A9FC, the speaker-disabled byte
        out.append(f'mem {ds(0xA9FC):#x} {rng.choice([0, 0, 1, 2, 0xFF, 0x80]):02x}')
    return out


def more_lines(routine, seed, sp):
    """T49: extra case lines for the second batch of short routines, in a stream of their own: the records the attributes-style routines follow (country, player, game and
    manager tables at DS:A917, A91B, A923, A91F), the parent frame of the nested ones, the arguments at the boundaries of each clamp and threshold, the
    flags (`zf`) and the small answers of the scripted callee."""
    rng = random.Random(seed * 10007 + 49)
    far = MORE[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    region = lambda: rng.randrange(0x34A40, 0x37800)
    edge = [0, 1, 2, 0x7F, 0x80, 0xFE, 0xFF, rng.randrange(256)]
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    GAME, COUNTRIES, PLAYERS, TABLE = 0x8800, 0x8900, 0x8C00, 0x9600

    def tables(country_words=True):                                # the far pointers and the small records the attributes-style routines follow
        for at, off in ((0xA923, GAME), (0xA917, COUNTRIES), (0xA91B, PLAYERS), (0xA91F, TABLE)):
            out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')
        for c in range(4):
            base = ds(COUNTRIES + c * 0xBF)
            if country_words:
                out.append(f'mem {base:#x} ' + ''.join(word(rng.randrange(60)) for _ in range(20)))
            byte(base + 0x2C, rng.choice([0, 1, 2, 3, 0xFF]))
        for p in range(60):
            base = ds(PLAYERS + p * 0x14)
            byte(base + 0xC, rng.choice([0, 1, 31, 32, 33, 0x7F, 0x80, 0xFF, rng.randrange(256)]))
            byte(base + 0xE, rng.choice([0, 1, 5]))
            byte(base + 0x10, rng.choice(edge))

    if routine == '0791:2929':
        put(0, rng.choice([0, 1, 3, 0xFF, 0x100, 0x1234, rng.randrange(1 << 16)]))
    elif routine == '0791:2E00':
        lo = rng.choice([0, 8, 9, 10, 0xF8, 0xF7, 0xF6, 0x80, 0x7F, rng.randrange(256)])
        hi = rng.choice([0, 0x26, 0x27, 0x28, 0xDA, 0xD9, 0xD8, 0x80, 0x7F, rng.randrange(256)])
        put(0, hi << 8 | lo)
    elif routine == '0791:2E82':
        lo = rng.choice([4, 5, 5, 6, 0xFC, 0xFB, 0xFB, 0xFA, 0, 0x80, 0x7F, rng.randrange(256)])
        hi = rng.choice([0x18, 0x19, 0x19, 0x1A, 0xE7, 0xE7, 0xE8, 0xE6, 0, 0x80, 0x7F, rng.randrange(256)])
        put(0, hi << 8 | lo)
    elif routine == '0791:A375':
        pointer(0)
    elif routine == '0791:500C':
        for d, b in enumerate((rng.choice([0, 1, 5, 10, 40]), rng.choice([0, 1, 5, 10, 40]))):
            byte(ds(0x668 + d), b)
            byte(ds(0x80FA + (b + 1) * 0x16), rng.choice([0xD, 0xD, 0xC, 0xE, 0, 0xFF]))
    elif routine == '1771:76B1':
        out.append(f'mem {ds(0xA923):#x} {word(ds(GAME) & 0xF)}{word(ds(GAME) >> 4)}')
        byte(ds(GAME + 0x3C), rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xFF]))
    elif routine == '214B:003C':                                  # count, destination off, seg, source off, seg: overlapping ranges in one segment
        put(0, rng.choice([0, 1, 2, 3, 4, 5, 7, 8, 9, 16, 17, 33, 100]) if rng.random() > 0.03 else 0)
        seg, off = pair(region())
        gap = rng.choice([0, 1, 2, 3, -1, -2, -3, 5, -5, 100, -100, 0x400])
        put(1, off)
        put(2, seg)
        put(3, (off + gap) & 0xFFFF)
        put(4, seg)
    elif routine == '1771:11E1':
        put(0, rng.choice([0, 1, 5, 20, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0x9B47):#x} ' + ''.join(word(rng.choice([0, 1, 3, 4, 5, 255, 256, 257, 1000, 0x7FFF, 0x8000, 0xFFFF, 0xFFFC])) + '0000' for _ in range(4)))
    elif routine == '0791:B364':                                  # delta (arg 0), player index (arg 1): the sum aimed at the clamps 1 and 32
        tables()
        p = rng.randrange(60)
        put(1, p)
        if rng.random() < 0.6:
            b = rng.choice([0, 1, 5, 31, 32, 0x7F, 0x80, 0xFF])
            byte(ds(PLAYERS + p * 0x14 + 0xC), b)
            put(0, rng.choice([0, 1, 2, 3, 30, 31, 32, 33, 34]) - (b - 256 if b >= 128 else b))
        else:
            put(0, rng.choice([0, 1, 2, 0xFFFF, 0xFFFE, 31, 32, 33, 40, 0xFFD8, 0x8000, 0x7FFF, rng.randrange(1 << 16)]))
    elif routine == '0791:B6CC':                                  # delta (arg 0), index (arg 1): the manager table at DS:A91F, byte +2 of 3-byte records
        tables()
        for k in range(20):
            byte(ds(TABLE + 3 * k + 2), rng.choice([0, 1, 126, 127, 128, 129, 0x7F, 0x80, 0xFF, rng.randrange(256)]))
        k = rng.randrange(20)
        put(1, k)
        if rng.random() < 0.6:                                    # the sum aimed at the clamps -127 and 127
            b = rng.choice([0, 1, 100, 126, 127, 0x80, 0x81, 0xFF])
            byte(ds(TABLE + 3 * k + 2), b)
            put(0, rng.choice([-129, -128, -127, -126, 125, 126, 127, 128, 129]) - (b - 256 if b >= 128 else b))
        else:
            put(0, rng.choice([0, 1, 2, 0xFFFF, 0xFFFE, 126, 127, 128, 0xFF80, 0xFF81, 0x7F00, rng.randrange(1 << 16)]))
    elif routine == '1771:580B':                                  # kind (arg 0), the destination pointer (args 1 and 2)
        put(0, rng.choice([0, 1, 2, 3, 5, 6, 7, 8, 0x65, 0x66, 0x67, 0xC8, 0xC9, 0xCA, 0xCB, 0xFC, 0xFD, 0xFE, 0xFF, 0x1234, rng.randrange(1 << 16)]))
        pointer(1)
    elif routine == '0791:04C9':                                  # parent frame (arg 0), column (arg 1), selector (arg 2); the table at DS:0644, the words at DS:06C2
        parent = (sp + 0x20 + 2 * rng.randrange(0x80)) & 0xFFFF
        put(0, parent)
        put(1, rng.randrange(1 << 16))
        put(2, rng.randrange(1 << 16))
        seg, off = pair(region())
        stack(parent - 10, off)
        stack(parent - 8, seg)
        stack(parent + 4, rng.randrange(1 << 16))
        out.append(f'mem {ds(0x644):#x} ' + ''.join(f'{rng.choice([0, 0, 1, 7]):02x}' for _ in range(80)))
        out.append(f'mem {ds(0x6C2):#x} ' + ''.join(word(rng.randrange(80)) for _ in range(8)))
    elif routine == '0791:CC2E':                                  # the count (arg 0)
        put(0, 0xFFFF if rng.random() < 0.01 else rng.choice([0, 1, 2, 3, 5, 8, 20]))
    elif routine == '1771:3A82':                                  # country (arg 0), player (arg 1): a word of the squad or not
        tables()
        country = rng.randrange(4)
        put(0, country)
        put(1, rng.choice([rng.randrange(60), rng.randrange(60), 0xFFFF]))
    elif routine == '1771:5A03':                                  # the fixture pointer (args 0 and 1), its kind byte, ZF after 08DF
        lin = pointer(0)
        byte(lin + 2, rng.choice(edge))
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(2)))
    elif routine == '1771:33CD':
        tables()
        put(0, rng.randrange(60))
    elif routine == '1771:0E24':
        tables()
        put(0, rng.randrange(4))
        out.append(f'mem {ds(0x6905):#x} ' + ''.join(f'{rng.choice(edge):02x}' for _ in range(8)))      # the colour table: below the generic fill, so zero unless set
    elif routine == '1771:2E20':                                  # position (arg 0), player (arg 1); DS:699A
        tables()
        put(0, rng.choice([0, 1, 5, 10, 11, 0xFF, rng.randrange(1 << 16)]))
        put(1, rng.randrange(60))
        out.append(f'mem {ds(0x699A):#x} ' + ''.join(f'{rng.choice(edge):02x}' for _ in range(16)))
        out.append('script ' + ' '.join(str(rng.choice([0, 0, 0, 0x100, 1])) for _ in range(8)))          # AL zero most of the time: the table path
    elif routine == '1771:2E93':                                  # n (arg 0), the destination pointer (args 1 and 2); the tables at DS:9B70 and 9B6C
        put(0, rng.choice([0, 1, 2, 5, 11, 0x100 | rng.randrange(60), rng.randrange(60)]))
        pointer(1)
        for at in (0x9B70, 0x9B6C):
            lin = region()
            out.append(f'mem {ds(at):#x} {word(lin & 0xF)}{word(lin >> 4)}')
    elif routine == '0791:2218':                                  # the parent frame (arg 0): side byte at -1, i at -5, j at -3; DS:9B34
        parent = (sp + 0x20 + 2 * rng.randrange(0x80)) & 0xFFFF
        put(0, parent)
        byte(SS * 16 + ((parent - 1) & 0xFFFF), rng.choice([0, 1, 0, 1, 2, 0xFF]))
        stack(parent - 5, rng.choice([0, 1, 2, 5, 20, 21]))
        stack(parent - 3, rng.choice([0, 1, 2, 5, 20, 21]))
        out.append(f'mem {ds(0x9B34):#x} ' + ''.join(word(rng.randrange(4)) for _ in range(4)))
        out.append(f'mem {ds(0xA917):#x} {word(ds(COUNTRIES) & 0xF)}{word(ds(COUNTRIES) >> 4)}')
    elif routine == '0791:8C67':                                  # the side byte (arg 1, a word whose low byte is read); DS:0668 + side
        put(1, rng.choice([0, 1, 0xFF, 0x80, 0x7F, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0x668):#x} ' + ''.join(f'{rng.choice([0, 1, 5, 10, 0xFF]):02x}' for _ in range(2)))
    elif routine == '0791:9955':                                  # DS:9A3E, the quick-result byte
        byte(ds(0x9A3E), rng.choice([0, 0, 0, 1, 2]))
    if routine != '1771:2E20':                                    # that one set its own script above
        answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(16)]
        out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def next_lines(routine, seed, sp):
    """T50: extra case lines for the display, menu and short stage routines, in a stream of their own: the screen pointer, the player, country, game, manager and
    fixture records the routines follow (DS:A96A, A91B, A917, A923, A91F, A92B), their arguments at the boundaries of each test, the parent frame of the nested
    ones, the flags (`zf`) and the small scripted answers of the guest. 1771:4CF7 gets a pool of 500 records of its own, laid where the player word of the scan lands."""
    rng = random.Random(seed * 10631 + 50)
    far = NEXT[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37800)
    edge = [0, 1, 2, 0x7F, 0x80, 0xFE, 0xFF, rng.randrange(256)]
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    GAME, COUNTRIES, PLAYERS, TABLE, FIXTURES = 0x8800, 0x8900, 0x8C00, 0x9600, 0x9E00

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def link(at, off):                                              # the far pointer at DS:at, to DS:off
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def records(count, size, base, fields):                         # `count` records of random bytes, `fields` {offset: [values]} laid over them
        data = bytearray(rng.randrange(256) for _ in range(count * size))
        for i in range(count):
            for off, values in fields.items():
                data[i * size + off] = rng.choice(values)
        blob(ds(base), data)

    def words_at(base, count, values):                              # `count` words of DS:base
        blob(ds(base), b''.join((rng.choice(values) & 0xFFFF).to_bytes(2, 'little') for _ in range(count)))

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine in ('214B:0625', '214B:0643'):                       # the screen buffer at DS:A96A, away from the data
        seg, off = pair(region())
        out.append(f'mem {ds(0xA96A):#x} {word(off)}{word(seg)}')
    elif routine == '1771:3827':                                    # column (arg 0), row (arg 1), player (arg 2); the performance word at +0x12 at each bucket's edge
        perf = [0x7FFF, 0x7FFF, 0, 4, 5, 54, 55, 104, 105, 154, 155, 204, 205, 254, 255, 354, 355, 454, 455, 5000, 5001, 15055, 15056, 0x8000, 0xFFFF, 0xFFC9, 0xFFCA]
        link(0xA91B, PLAYERS)
        records(60, 0x14, PLAYERS, {0: [0, 1, 2, 3], 0x10: edge})
        at_bounds = [0x7FFF, 0x7FFF, 5, 55, 105, 155, 205, 255, 355, 455, 5000]          # the words a bound of the table is exact for (value = word - 55 = the bound)
        chosen = rng.randrange(60)
        for p in range(60):
            kind = rng.random() if p == chosen else 1
            value = rng.choice(at_bounds) if kind < 0.55 else rng.choice(perf) if kind < 0.7 else rng.choice(perf + [rng.randrange(1 << 16)])
            blob(ds(PLAYERS + p * 0x14 + 0x12), value.to_bytes(2, 'little'))
        out.append(f'mem {ds(0xC1F):#x} {rng.choice([0, 1, 1, 2]):02x}')
        put(0, rng.choice([0, 1, 40, 79, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 12, 24, 0x100, rng.randrange(1 << 16)]))
        put(2, chosen)
        script = [rng.choice([12, 12, 11, 13, 0, 5, 0x10C, 20]), rng.choice([0, 0x100, 1, 0x101]), rng.choice([0, 1, 5, 0x100])] + answers[:6]
    elif routine in ('1771:2EE5', '1771:0F58', '1771:0FB1'):         # column (arg 0), row (arg 1), the word (arg 2): a player, or a country (0 for none)
        put(0, rng.choice([0, 1, 40, 79, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 12, 24, 0x100, rng.randrange(1 << 16)]))
        if routine == '1771:2EE5':
            link(0xA91B, PLAYERS)
            records(60, 0x14, PLAYERS, {})
            put(2, rng.randrange(60))
        else:
            put(2, rng.choice([0, 0, 1, 2, 5, 0x100, rng.randrange(1 << 16)]))
            out.append(f'mem {ds(0xA964):#x} {rng.choice([0, 1, 2, 3, 0x7F, 0x80, 0xFF, rng.randrange(256)]):02x}')
            blob(ds(0xCF0), bytes(rng.randrange(256) for _ in range(0x120)))      # the colour table at DS:0D7A, below the generic fill
            out.append(f'mem {ds(0x9B68):#x} {word(rng.randrange(1 << 16))}{word(region() >> 4)}')
    elif routine == '1771:3B3F':                                    # the parent frame (arg 0), its player word at +4; the player's position byte +6 at 1 or 2, the country's byte +0x2D
        parent = (sp + 0x20 + 2 * rng.randrange(0x80)) & 0xFFFF
        put(0, parent)
        stack(parent + 4, rng.choice([rng.randrange(60)] * 3 + [0, 0xFFFF]))
        link(0xA91B, PLAYERS)
        link(0xA917, COUNTRIES)
        records(60, 0x14, PLAYERS, {0: [0, 1, 2, 3], 6: [0, 1, 2, 2, 3, 5, 0xFF]})
        records(4, 0xBF, COUNTRIES, {})
    elif routine == '214B:1EF1':                                    # factor (arg 0), note (arg 1), octave (arg 2); DS:A9FC (sound off), DS:7966 (a word), DS:7968 (a byte)
        put(0, rng.choice([0, 1, 2, 5, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 5, 10, 11, 12, 13, 23, 24, 25, 36, 100, 100, 0xFFF0]) if rng.random() > 0.03 else rng.randrange(1 << 16))
        put(2, rng.choice([0, 1, 2, 3, 4, 14, 15, 16, 0xFFFF]))
        out.append(f'mem {ds(0xA9FC):#x} {rng.choice([0, 0, 0, 1, 2]):02x}')
        out.append(f'mem {ds(0x7966):#x} {word(rng.choice([0, 1, 2, 5, 0x100, rng.randrange(1 << 16)]))}')
        out.append(f'mem {ds(0x7968):#x} {rng.choice([0, 1, 5, 12, 0xFF, rng.randrange(256)]):02x}')
    elif routine == '214B:0566':                                    # the text pointer (args 0 and 1); the key at DS:A976; the answer of 19B2 (the seventh call) is the key
        pointer(0)
        seg, off = pair(region())
        out.append(f'mem {ds(0xA96A):#x} {word(off)}{word(seg)}')
        out.append(f'mem {ds(0xA976):#x} {rng.choice([0x59, 0x79, 0x4E, 0, 0xFF, rng.randrange(256)]):02x}')
        script = list(answers)
        script[6] = rng.choice([0x59, 0x59, 0x79, 0x4E, 0, 0x159, 0x100, 0x58, 0x5A])
    elif routine == '1771:4859':                                    # row/column bytes (args 0 and 1), the player word (arg 2); DS:9B70 / 9B6C (the tables the name goes to), the buffer bytes at BP-13 to BP-11
        word_ = rng.choice([0, 0, 1, 2, 5, 11, rng.randrange(60)])
        put(0, rng.choice([0, 1, 40, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 12, 0x100, rng.randrange(1 << 16)]))
        put(2, word_)
        for at in (0x9B70, 0x9B6C):
            lin = region()
            out.append(f'mem {ds(at):#x} {word(lin & 0xF)}{word(lin >> 4)}')
        bp = (sp - 2) & 0xFFFF
        byte(SS * 16 + ((bp - 13) & 0xFFFF), rng.choice([0, 1, 0x41, 0x20, rng.randrange(256)]))
        byte(SS * 16 + ((bp - 12) & 0xFFFF), rng.choice([0, 0x41, 0x61, 0x7A, rng.randrange(256)]))
        byte(SS * 16 + ((bp - 11) & 0xFFFF), rng.choice([0x20, 0x20, 0x41, 0, rng.randrange(256)]))
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(8)))
    elif routine == '0791:4D3F':                                    # the player record's pointer (args 0 and 1): the position byte +6 (a keeper or not), the word at +0, the timer at +0x10
        lin = pointer(0)
        byte(lin + 6, rng.choice([0, 1, 2, 5, 0xFF, 0x100 & 0xFF, rng.randrange(256)]))
        out.append(f'mem {lin:#x} {word(rng.randrange(1 << 16))}')
        byte(lin + 0x10, rng.choice(edge))
        byte(lin + 0x12, rng.choice(edge))
        script = [rng.choice([0, 1, 0x100, 0x101, 5, 0xFF, 0xFFFF, 0x7FFF]) for _ in range(8)]
    elif routine == '0791:1F3C':                                    # the side (arg 0, its low byte signed); the country words at DS:9B34 + 2 side; the squad words of the countries
        put(0, rng.choice([0, 1, 0, 1, 0x100, 0x101, 0xFF, 0x80, 0x7F, 2, 3]))
        link(0xA917, COUNTRIES)
        words_at(0x9A30, 0x110, [0, 1, 2, 3])
        records(4, 0xBF, COUNTRIES, {})
        script = list(answers)
        if rng.random() < 0.1:                                      # every player unavailable: BP-6 is read unset
            script = [rng.choice([1, 2, 0x101, 0xFF]) for _ in range(40)]
        elif rng.random() < 0.5:                                    # the available ones: scores to compare
            script = [rng.choice([0, 0, 0x100, 0x200, 5, 0x7FFF, 0x8000, 0xFFFF, 1, 0x1234, rng.randrange(1 << 16)]) if i % 3 else rng.choice([0, 0, 0, 1, 0x100])
                      for i in range(40)]
    elif routine == '1771:4CF7':                                    # the pool: DS:A91B points so that word 0xA00 lands at DS:7000; the draws (answers 0 and 1)
        pool = ds(0x7000)
        out.append(f'mem {ds(0xA91B):#x} {word(0)}{word((pool - 0xC800) >> 4)}')
        scenario = rng.choice(['random', 'random', 'top', 'circle'])      # `top`: the scan runs up to the wrap at 0xBF4; `circle`: it comes back to the draw and the second scan runs to the wrap
        density = rng.choice([1.0, 1.0, 0.99, 0.95, 0.8, 0.5, 0.0]) if scenario == 'random' else 1.0
        data = bytearray(0x1F8 * 0x14)
        for i in range(0x1F8):
            data[i * 0x14] = rng.randrange(1, 256) if rng.random() < density else 0
        first_draw = rng.choice([1, 1, 0x100, 0x1F1, 0x1F2, 0x1F3, rng.randrange(1, 0x1F4), rng.randrange(1, 0x1F4)])
        second_draw = rng.choice([0, 1, 0xA00, 0xBF2, 0xBF3, 0xBF4, rng.randrange(0xA00, 0xBF4), rng.randrange(0xA00, 0xBF4), rng.randrange(0xBF4)])
        if scenario == 'top':
            first_draw = rng.choice([0x1F0, 0x1F1, 0x1F2, 0x1F3])
            for i in range(0x1EC, 0x1F5):
                data[i * 0x14] = rng.randrange(1, 256)
            stop = rng.choice([0x1F4, 0x1F4, 0x1F5, 0x1F5, 0x1F5, None])      # where the scan stops: at the wrap word 0xBF4 itself, or (late wrap of the variant) one above it
            if stop is not None:
                data[stop * 0x14] = 0
        elif scenario == 'circle':
            second_draw = rng.choice([0xBF2, 0xBF3, 0xBF3, 0xBF4])
            if rng.random() < 0.8:
                data[0x1F5 * 0x14] = 0                                # the scan that wraps at 0xBF5 instead of 0xBF4 stops here
        else:
            if rng.random() < 0.3:
                data[rng.randrange(0x1F8) * 0x14] = 0
            if rng.random() < 0.5:                                  # a zero where a scan that wraps late or early would stop: the records at the top and the first ones after the wrap
                data[rng.choice([0x1F3, 0x1F4, 0x1F4, 0x1F5, 0x1F5, 0x1F6, 1, 1, 2]) * 0x14] = 0
        blob(pool, data)
        low = bytearray(0x40 * 0x14)                                # words 1 to 0x40, for the wrap of the second scan
        for i in range(0x40):
            low[i * 0x14] = rng.randrange(1, 256) if rng.random() < 0.7 else 0
        blob((pool - 0xC800) + 0x14, low)
        script = [first_draw, second_draw] + answers[:8]
    elif routine == '0791:A6E4':                                    # the fixture pointer (args 0 and 1), its second country at +6; DS:A923 (the game record: +0x40, the words at +0x2C), DS:A917
        lin = pointer(0)
        out.append(f'mem {lin + 6:#x} {word(rng.randrange(4))}')
        link(0xA923, 0x8000)
        link(0xA917, COUNTRIES)
        records(1, 0x300, 0x8000, {0x40: [0, 0, 1, 2, 0xFF]})
        records(4, 0xBF, COUNTRIES, {0x2C: [0, 1, 2, 3, 5, 6, 0xFF, 0x80]})
        script = [rng.choice([0, 1, 0x100, 0x101, 5, 0xFF, 0x7F00]) for _ in range(8)]
    elif routine == '1771:5E99':                                    # the group byte (arg 0); the manager count at the first byte of the game record
        put(0, rng.choice([0, 1, 2, 0x7F, 0xFF, 0x100, rng.randrange(1 << 16)]))
        link(0xA923, GAME)
        data = bytearray(rng.randrange(256) for _ in range(0x120))
        data[0] = rng.choice([0, 1, 2, 5, 20, 20, 0xFF, rng.randrange(256)])
        blob(ds(GAME), data)
    elif routine == '1771:114B':                                    # the country (arg 0); 129 countries' rank bytes (+0x2B) and continents (+0x2C), few values so that ties and matches occur
        put(0, rng.choice([0, 1, 2, 64, 127, 128, 129, rng.randrange(1, 129), rng.randrange(1, 129), rng.randrange(1 << 16)]))
        records(129, 0xBF, COUNTRIES, {0x2B: [0, 1, 2, 3, 4, 5, 7, 255], 0x2C: [0, 0, 1, 1, 2, 0xFF] if rng.random() < 0.5 else [0, 1]})
        link(0xA923, GAME)                                           # after the records: they run on to DS:E83F, over the pointers
        link(0xA917, COUNTRIES)
    elif routine == '1771:5FD1':                                    # (arg 0 unused), a byte (arg 1), the award index (arg 2), the points (arg 3), the country (arg 4); the awards at DS:10FD
        put(0, rng.randrange(1 << 16))
        put(1, rng.choice([0, 1, 2, 3, 0xFF, 0x80, 0x7F, 0x100, rng.randrange(1 << 16)]))
        put(2, rng.choice([0, 1, 2, 3, 10, 0x20, rng.randrange(0x30), rng.randrange(1 << 16)]) if rng.random() > 0.1 else rng.randrange(0x30))
        put(3, rng.choice([0, 1, 2, 0xFFFF, 0x7FFF, 0x8000, 100, rng.randrange(1 << 16)]))
        put(4, rng.choice([0, 1, 2, 3, 3]))
        link(0xA917, COUNTRIES)
        blob(ds(0x10F0), bytes(rng.randrange(256) for _ in range(0x80)))
        records(4, 0xBF, COUNTRIES, {0x32: [0, 1, 0xFE, 0xFF], 0x32 + 4: [0xFF, 0]})
    elif routine == '1771:6FEB':                                    # the game record (the manager count at +0, the last fixture's index at +0x28), the managers' countries, the fixtures' countries
        link(0xA923, GAME)
        link(0xA917, COUNTRIES)
        link(0xA91F, TABLE)
        link(0xA92B, FIXTURES)
        data = bytearray(rng.randrange(256) for _ in range(0x60))
        data[0] = rng.choice([0, 1, 2, 3, 6, 10, 0xFF if rng.random() < 0.05 else 4])
        data[0x28:0x2A] = rng.choice([0, 1, 2, 3, 5, 0xFFFF]).to_bytes(2, 'little')
        blob(ds(GAME), data)
        blob(ds(TABLE + 0x180), b''.join(bytes([rng.choice([0, 1, 2, 3]), rng.randrange(256), rng.randrange(256)]) for _ in range(0x100)))
        blob(ds(FIXTURES), b''.join(rng.choice([0, 1, 2, 3]).to_bytes(2, 'little') for _ in range(0x40)))
        records(4, 0xBF, COUNTRIES, {0x2C: [0, 0, 1]})
    elif routine == '0791:B27F':                                    # the player (arg 0)
        link(0xA91B, PLAYERS)
        records(60, 0x14, PLAYERS, {})
        put(0, rng.randrange(60))
        script = [rng.choice([0, 0x100, 1, 0x101, 5, 0xFF, 0x7F00]) for _ in range(12)]
    elif routine == '1771:5A8F':                                    # the fixture pointer (args 0 and 1), a country (arg 2)
        pointer(0)
        put(2, rng.randrange(4))
        script = [rng.choice([0, 0x100, 1, 0x101, 5, 0xFF, 0x7F00]) for _ in range(4)]
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def tiny_lines(routine, seed, sp):
    """T51: extra case lines for the tiny leaves and the short display, menu and library routines, in a stream of their own. The lessons of T50 are in it from the start:
    the pointers are laid after the arrays that could cover them, every loop and wrap has its scenarios (the count of 1F87, the notes of 04F5, the strings of 072F, the keys of
    the menu counters), and no input asks the original for a loop it does not end."""
    rng = random.Random(seed * 10889 + 51)
    far = TINY[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37000)
    edge = [0, 1, 2, 0x7F, 0x80, 0xFE, 0xFF, rng.randrange(256)]
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    GAME, COUNTRIES, PLAYERS = 0x8800, 0x8900, 0x8C00

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def far_at(at, lin):                                              # the far pointer at DS:at, to the linear address lin (a paragraph and an offset)
        out.append(f'mem {ds(at):#x} {word(lin & 0xF)}{word(lin >> 4)}')

    def records(count, size, base, fields):
        data = bytearray(rng.randrange(256) for _ in range(count * size))
        for i in range(count):
            for off, values in fields.items():
                data[i * size + off] = rng.choice(values)
        blob(ds(base), data)

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine == '1771:0B77':                                      # the country (arg 0); the byte +0x2E at 0x80, one either side
        records(4, 0xBF, COUNTRIES, {0x2E: [0, 0x7F, 0x80, 0x80, 0x81, 0xFF, 0x40]})
        link(0xA917, COUNTRIES)
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(1 << 16)]))
    elif routine == '214B:1E5A':
        out.append(f'mem {ds(0xA9FC):#x} {rng.choice([0, 0, 1, 2, 0xFF]):02x}')
    elif routine == '1771:59D8':                                    # the game record's byte +0x3C; ZF after 23E4:08DF
        data = bytearray(rng.randrange(256) for _ in range(0x60))
        data[0x3C] = rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xFF])
        blob(ds(GAME), data)
        link(0xA923, GAME)
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(2)))
    elif routine == '0791:D44C':                                    # the fixture pointer (args 0 and 1), its second country +6; the host country 0791:A6E4 answers it or not
        lin = pointer(0)
        w6 = rng.choice([0, 1, 2, 3, 0x100, 0xFFFF, rng.randrange(1 << 16)])
        out.append(f'mem {lin + 6:#x} {word(w6)}')
        script = [w6 if rng.random() < 0.5 else (w6 + rng.choice([1, 2, 0x100])) & 0xFFFF] + answers[:4]
    elif routine == '23E4:19B2':                                    # the character (arg 0, its low byte), a to z and either side of it
        put(0, rng.choice([0x60, 0x61, 0x62, 0x79, 0x7A, 0x7B, 0x41, 0x5A, 0x20, 0, 0xFF, rng.randrange(256)]) | (rng.choice([0, 0, 1, 0x7F, 0xFF]) << 8))
    elif routine == '1771:0947':                                    # the manager (arg 0), the result pointer (args 1 and 2); the tables at DS:9B78 / 9B7A and 9B74 / 9B76
        put(0, rng.choice([0, 1, 2, 5, 20, rng.randrange(1 << 16)]))
        pointer(1)
        far_at(0x9B78, region())
        far_at(0x9B74, region())
    elif routine == '214B:0000':                                    # value (arg 0), count (arg 1), the destination (args 2 and 3): the range inside the generic fill
        put(0, rng.choice([0, 1, 0xFFFF, 0x7FFF, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 2, 3, 7, 16, 40, 100, 300, rng.randrange(0x200)]))
        seg, off = pair(region())
        put(2, off)
        put(3, seg)
    elif routine == '0791:869F':                                    # the record's pointer (args 0 and 1), its byte +6
        lin = pointer(0)
        byte(lin + 6, rng.choice(edge))
    elif routine == '000E:04F5':                                    # the wait (arg 0), the byte for DS:7968 (arg 1); the 16 notes at DS:0002 (two bytes each); AL of 214B:0723 (the key test) mostly 0
        put(0, rng.choice([0, 1, 5, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        blob(ds(0x2), bytes(rng.randrange(256) for _ in range(0x22)))
        script = [rng.choice([0, 1, 0x100, 5]) for _ in range(52)]
        for i in range(16):
            script[1 + 3 * i] = rng.choice([0, 0x100, 0x200])
        if rng.random() < 0.35:                                     # a key press at a note: the loop ends there
            script[1 + 3 * rng.randrange(16)] = rng.choice([1, 0x101, 5, 0xFF])
    elif routine == '1771:2F37':                                    # column (arg 0), row (arg 1), the player (arg 2); the tables at DS:699A and DS:69A8 by the position byte +6
        put(0, rng.choice([0, 1, 40, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 12, 0x100, rng.randrange(1 << 16)]))
        word_ = rng.choice([0, 1, 1, rng.randrange(60), rng.randrange(60)])
        put(2, word_)
        records(60, 0x14, PLAYERS, {6: [0, 1, 2, 5, 7, 0xB, 0xC, 0xFF]})
        link(0xA91B, PLAYERS)
        blob(ds(0x6990), bytes(rng.randrange(256) for _ in range(0x40)))
    elif routine == '214B:04F8':                                    # the text pointer (args 0 and 1); DS:7922 and DS:7924
        pointer(0)
        out.append(f'mem {ds(0x7922):#x} {rng.choice([0, 1, 5, 0xFF]):02x}{rng.choice([0, 1, 7, 0xFF]):02x}')
    elif routine == '214B:1F87':                                    # the scale (arg 0); DS:A9FF and DS:AA01; the count is the answer of 23E4:0279 (the third call)
        put(0, rng.choice([0, 1, 5, 0x100, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0xA9FF):#x} {word(rng.randrange(1 << 16))}{word(rng.randrange(1 << 16))}')
        count = rng.choice([0, 0, 1, 1, 2, 3, 4, 7, 12])
        script = [rng.choice(small), rng.choice(small), count] + answers[:6]
    elif routine == '0791:9079':                                    # the record's pointer (args 0 and 1); DS:0644 (a word and its low byte), DS:9A3E; the two cell tables at DS:7C1E and DS:7C16
        pointer(0)
        out.append(f'mem {ds(0x644):#x} {word(rng.choice([0, 1, 2, 5, 0x7F, 0x80, 0xFF, 0x1234, rng.randrange(1 << 16)]))}')
        out.append(f'mem {ds(0x9A3E):#x} {rng.choice([0, 0, 0, 0, 0, 0, 0, 1, 2]):02x}')
        far_at(0x7C1E, region())
        far_at(0x7C16, region())
    elif routine == '23E4:11E4':                                    # DX:AX the value, ES:DI (ES is DS) the destination; the digits and the minus
        value = rng.choice([0, 1, -1, 9, 10, 99, 100, 12345, -12345, 2147483647, -2147483648, 65535, 65536, -65536, rng.randrange(-(1 << 31), 1 << 31)]) & 0xFFFFFFFF
        out.append(f'reg eax {value & 0xFFFF:#x}')
        out.append(f'reg edx {value >> 16:#x}')
        out.append(f'reg edi {rng.randrange(0x7100, 0x9000):#x}')
    elif routine == '0791:58E1':                                    # the record's pointer (args 0 and 1): +6 the position, +0x10 the countdown, +0x12 the state, +0 the word; DS:8302, DS:8300; AL of 0791:045D (a keeper)
        lin = pointer(0)
        byte(lin + 6, rng.choice(edge))
        byte(lin + 0x10, rng.choice([0, 1, 2, 3, 0xFF, 0x80]))
        byte(lin + 0x12, rng.choice(edge))
        out.append(f'mem {lin:#x} {word(rng.randrange(1 << 16))}')
        out.append(f'mem {ds(0x8302):#x} {rng.choice([0, 1, 1, 2]):02x}')
        out.append(f'mem {ds(0x8300):#x} {word(rng.choice([0, 0, 0, 1, 0x100]))}')
        script = [rng.choice([0, 1, 0x100, 0x101, 5]) for _ in range(4)]
    elif routine == '0791:2A6D':                                    # the slot DS:830C; the 22 pitch records of 0x16 bytes at DS:80E8: the byte +6 at the bound 0xB and 0xC
        out.append(f'mem {ds(0x830C):#x} {rng.choice([0, 0, 1, 5, 0xB, 0xC, 0xD, 0x15, 0x16, 0xFF]):02x}')
        records(23, 0x16, 0x80E8, {6: [0, 1, 0xA, 0xB, 0xB, 0xC, 0xC, 0xD, 0x14, 0xFF]})
    elif routine in ('214B:1452', '214B:1507'):                     # the bound (arg 0), the counter's pointer (args 1 and 2); the key DS:A976 (up, down or other)
        lin = pointer(1)
        bound = rng.choice([0, 1, 2, 3, 5, 9, 0xFF, 0x100, 0x1FF])
        put(0, bound)
        value = rng.choice([0, 1, 2, max(0, bound - 1), bound, bound + 1, 0xFF, 0x100])
        out.append(f'mem {lin:#x} {word(value)}')
        out.append(f'mem {ds(0xA976):#x} {rng.choice([0xAC, 0xAC, 0xB1, 0xB1, 0x00, 0x0D, 0xAD, 0xB0, rng.randrange(256)]):02x}')
    elif routine == '1771:10E7':                                    # the country (arg 0); the bytes +0x2A, +0x2B and +0x2C at the edges of their sums
        records(4, 0xBF, COUNTRIES, {0x2A: [0, 1, 32, 33, 34, 0x80, 0xFF], 0x2B: [0, 1, 128, 129, 130, 0xFF], 0x2C: [0, 1, 4, 5, 6, 0xFF]})
        link(0xA917, COUNTRIES)
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(1 << 16)]))
    elif routine == '0791:2648':                                    # the game record's words +0x26 and +0x38; the seed pointer DS:A978 and its target; DS:9B36
        data = bytearray(rng.randrange(256) for _ in range(0x60))
        data[0x26:0x28] = rng.choice([0, 1, 2, 0x100, 0x7FFF, 0xFFFF, rng.randrange(1 << 16)]).to_bytes(2, 'little')
        data[0x38:0x3A] = rng.choice([0, 1, 0xFFFF, 0x7FFF, 94, rng.randrange(1 << 16)]).to_bytes(2, 'little')
        blob(ds(GAME), data)
        link(0xA923, GAME)
        far_at(0xA978, region())
        out.append(f'mem {ds(0x9B36):#x} {word(rng.choice([0, 1, 2, 3, rng.randrange(1 << 16)]))}')
        script = [rng.choice([0, 1, 2, 5, 0x10, 0x100, 0xFFFF, 0x7FFF]) for _ in range(40)]
    elif routine == '23E4:072F':                                    # two Pascal strings: lengths, a common prefix, then a difference or the end
        la, lb = rng.choice([0, 1, 2, 3, 5, 10]), rng.choice([0, 1, 2, 3, 5, 10])
        common = rng.choice([0, 0, 1, 2, 3, 5, 10, 255])
        text = bytes(rng.randrange(256) for _ in range(256))
        a = bytes([la]) + text[:la]
        b = bytes([lb]) + bytes(text[i] if i < common else (text[i] ^ rng.choice([1, 0x80, 0xFF, 0x20])) for i in range(lb))
        alin, blin = region(), region()
        blob(alin, a)
        blob(blin, b)
        aseg, aoff = pair(alin)
        bseg, boff = pair(blin)
        put(0, boff)
        put(1, bseg)
        put(2, aoff)
        put(3, aseg)
    elif routine == '0791:1073':                                    # DS:A964 (the fixed colours); the countries at DS:9B34 and 9B36; three bytes each at DS:9D80, few values so that the colours meet
        out.append(f'mem {ds(0xA964):#x} {rng.choice([0, 0, 0, 1, 2]):02x}')
        out.append(f'mem {ds(0x9B34):#x} {word(rng.randrange(4))}{word(rng.randrange(4))}')
        blob(ds(0x9D80), bytes(rng.choice([1, 2, 3, 4]) for _ in range(12)))
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def mid_lines(routine, seed, sp):
    """T52: extra case lines for the fourteen routines of 25 to 50 lines, in a stream of their own. The lessons of T50 and T51 are in it: every pointer is laid after the arrays
    that could cover it, every loop and wrap has its scenarios (the walk of 55FC to its end and its early exits, the search of 6B65 hitting slot 1, 11 and none, the equal
    sums of BD03), and no input asks the original for a loop it does not end."""
    rng = random.Random(seed * 11213 + 52)
    far = MID[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37000)
    edge = [0, 1, 2, 0x7F, 0x80, 0xFE, 0xFF, rng.randrange(256)]
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    GAME, COUNTRIES, PLAYERS, TABLE, LISTS, FIXTURES = 0x8800, 0x8900, 0x8C00, 0x9600, 0x9000, 0x9E00
    perf = [0, 55, 5055, 5056, 15055, 15056, 0xFFFF, 0x8000, 0x7FFF, 5000, 5001]

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def far_at(at, lin):
        out.append(f'mem {ds(at):#x} {word(lin & 0xF)}{word(lin >> 4)}')

    def records(count, size, base, fields):
        data = bytearray(rng.randrange(256) for _ in range(count * size))
        for i in range(count):
            for off, values in fields.items():
                data[i * size + off] = rng.choice(values)
        blob(ds(base), data)

    def words_at(base, count, values):
        blob(ds(base), b''.join((rng.choice(values) & 0xFFFF).to_bytes(2, 'little') for _ in range(count)))

    def squads(zero=False):                                         # four countries, twenty squad words each: players 0 to 59, a few zero; returns the words
        data, matrix = bytearray(), []
        for _ in range(4):
            row = [0 if zero and rng.random() < 0.2 else rng.randrange(60) for _ in range(20)]
            matrix.append(row)
            data += b''.join(v.to_bytes(2, 'little') for v in row)
            data += bytes(rng.randrange(256) for _ in range(0xBF - 40))
        blob(ds(COUNTRIES), data)
        return matrix

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine == '0791:0441':                                      # the game record's byte +0x3F; the word argument
        records(1, 0x60, GAME, {0x3F: [0, 0, 1, 2, 0xFF]})
        link(0xA923, GAME)
        put(0, rng.choice([0, 1, 5, rng.randrange(1 << 16)]))
    elif routine == '1771:32EB':                                    # the player (arg 0); the bytes +1 (a skill), +2 (the lower bound), +3: +1 at the bound, 3 above it and either side
        data = bytearray(60 * 0x14)
        for p in range(60):
            lo = rng.randrange(0, 40)
            data[p * 0x14 + 2] = lo
            data[p * 0x14 + 1] = max(0, min(255, lo + rng.choice([-3, -2, -1, 0, 1, 2, 3, 3, 4, 4, 5, 6, 10, 20])))
            data[p * 0x14 + 3] = rng.choice([0, 1, 5, 20, 100, 255])
            for k in range(4, 20):
                data[p * 0x14 + k] = rng.randrange(256)
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        put(0, rng.randrange(60))
    elif routine == '0791:4DA9':                                    # the record's pointer (args 0 and 1), its word +0xD; the ball holder's slot DS:830B and its record's word at DS:80F5 + 0x16 slot
        lin = pointer(0)
        out.append(f'mem {lin + 0xD:#x} {word(rng.randrange(60))}')
        out.append(f'mem {ds(0x830B):#x} {rng.choice([0, 1, 5, 11, 22, 0xFF]):02x}')
        blob(ds(0x80F5), bytes(rng.randrange(256) for _ in range(0x16 * 24)))
        script = [rng.choice([0, 1, 2, 5, 9, 0x11, 0x12, 0x100, 0x101]) for _ in range(5)] + [rng.choice([0, 1, 2, 5, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(5)]
        if rng.random() < 0.4:                                      # the two draws equal: not greater (their positions in the script depend on the path: AL of the first test non-zero skips 26D7)
            equal = rng.choice([0, 3, 5, 0x7FFF, 0x8000])
            if script[1] & 0xFF:
                script[3] = script[5] = equal
            else:
                script[4] = script[6] = equal
    elif routine == '1771:1289':                                    # the side byte (arg 0); the country words at DS:9B34 + 2 side; the squads, players and the group table at DS:0D7C
        put(0, rng.choice([0, 1, 0, 1, 0xFF, 0x80, 0x7F, rng.randrange(1 << 16)]))
        words_at(0x9B30, 16, [0, 1, 2, 3])
        squads(zero=False)
        blob(ds(0xD7C), bytes(rng.choice([0, 1, 2, 3, 3, 4, 5, 6, 7]) for _ in range(256)))
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            data[p * 0x14 + 6] = rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13])
            data[p * 0x14 + 18:p * 0x14 + 20] = rng.choice(perf + [rng.randrange(1 << 16)]).to_bytes(2, 'little')
        blob(ds(PLAYERS), data)
        link(0xA917, COUNTRIES)
        link(0xA91B, PLAYERS)
    elif routine == '0791:6B65':                                    # the role (arg 0), the side (arg 1, its low byte signed): the pick at DS:9976 + 10 side + 2 role is the squad word k (1 to 11) or none
        side, role = rng.choice([0, 0, 1, 1, 0xFF, 0x80]), rng.randrange(5)
        s_ = side - 256 if side >= 128 else side
        put(0, role)
        put(1, side | rng.choice([0, 0x100, 0x3300]))
        words_at(0x9B30, 16, [0, 1, 2, 3])
        matrix = squads(zero=False)
        link(0xA917, COUNTRIES)
        k = rng.choice([1, 2, 5, 11, 11, 12, rng.randrange(1, 13)])
        index = 2 + s_
        if 0 <= index < 16:
            country = int.from_bytes(bytes.fromhex([l for l in out if l.startswith(f'mem {ds(0x9B30):#x}')][-1].split()[2])[2 * index:2 * index + 2], 'little')
            pick = matrix[country][k - 1] if k <= 11 else 0xFFFF
            out.append(f'mem {ds(0x9976 + 10 * s_ + 2 * role):#x} {word(pick)}')
    elif routine == '1771:55FC':                                    # the game record (+1 the manager, +0x26 the date, +0x47 sacked), the manager's country, the 0x24 fixtures of each country's list and their states
        data = bytearray(rng.randrange(256) for _ in range(0x60))
        data[1] = rng.randrange(0, 12)
        for m_ in range(16):                                        # the sacked byte of manager m is at +0x47 + m
            data[0x47 + m_] = rng.choice([0, 0, 0, 1])
        date = rng.choice([0, 1, 3, 8, 15])
        data[0x26:0x28] = date.to_bytes(2, 'little')
        blob(ds(GAME), data)
        blob(ds(TABLE), b''.join(bytes([rng.randrange(4), rng.randrange(256), rng.randrange(256)]) for _ in range(0x180)))
        walk = rng.choice(['full', 'full', 'early', 'early', 'random'])
        lists = bytearray()
        for c in range(4):
            for i in range(0x24):
                n = rng.randrange(date, date + 4) if walk == 'full' else rng.randrange(0, 18)
                lists += n.to_bytes(2, 'little')
            lists += bytes(0x48 - 0x48)
        blob(ds(LISTS), lists)
        states = bytearray(rng.choice([0xFE, 0xFF]) if walk == 'full' else rng.choice([0xFC, 0xFD, 0xFE, 0xFF, 0, 0x7F, 0x80]) for _ in range(0x100))
        blob(ds(FIXTURES), states)
        link(0xA923, GAME)
        link(0xA91F, TABLE)
        link(0xA92F, LISTS)
        link(0xA92B, FIXTURES)
        out.append(f'mem {ds(0x9B43):#x} {word(rng.randrange(1 << 16))}')
    elif routine == '1771:56FF':                                    # the game record's byte +0x40 (copy or filter); the country of each of the 128 positions at DS:9BFD; the continents (+0x2C) of four countries
        records(1, 0x60, GAME, {0x40: [0, 0, 1, 1, 2]})
        blob(ds(0x9BFE), bytes(rng.randrange(4) for _ in range(128)))
        records(4, 0xBF, COUNTRIES, {0x2C: [0, 1, 1, 2, 2, 3, 4, 4, 5]})
        link(0xA923, GAME)
        link(0xA917, COUNTRIES)
    elif routine == '000E:544D':                                    # the parent frame (arg 0): the flag at -0xC, the retiree's index at -9, the club at +4; the name tables at DS:9B6C (11 bytes each) and DS:9B68 (16); the draw
        parent = (sp + 0x40 + 2 * rng.randrange(0x60)) & 0xFFFF
        put(0, parent)
        byte(SS * 16 + ((parent - 0xC) & 0xFFFF), rng.choice([0, 1, 1, 1, 1, 0xFF]))
        stack(parent - 9, rng.choice([0, 1, 5, 40, rng.randrange(1 << 16)]))
        stack(parent + 4, rng.choice([0, 1, 5, 40, rng.randrange(1 << 16)]))
        far_at(0x9B6C, region())
        far_at(0x9B68, region())
        script = [rng.choice([1, 1, 1, 2, 2, 3, 3, 4, 0, 0x103]) for _ in range(6)]
    elif routine == '0791:BD03':                                    # the two countries (args 0 and 1): their squads; the strengths answered: constant, pairwise equal but the last, or free
        put(0, rng.randrange(4))
        put(1, rng.randrange(4))
        squads(zero=False)
        link(0xA917, COUNTRIES)
        mode = rng.choice(['free', 'constant', 'pairs'])
        if mode == 'constant':
            script = [rng.choice([0, 1, 0x1000, 0xFFFF, 0x8000])] * 22
        elif mode == 'pairs':
            strengths = [rng.choice([0, 1, 5, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(11)]
            script = []
            for i, v in enumerate(strengths):
                script += [v, v if i < 10 else (v + rng.choice([0, 1, 0xFFFF])) & 0xFFFF]
        else:
            script = [rng.choice([0, 1, 2, 5, 0x100, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(22)]
    elif routine == '0791:CB7D':                                    # the country of each side at DS:9B34; squads with zero words; the players' bytes +0xC, +0xD, +0xE
        out.append(f'mem {ds(0x9B34):#x} ' + word(rng.randrange(4)) + word(rng.randrange(4)))
        squads(zero=True)
        link(0xA917, COUNTRIES)
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            data[p * 0x14 + 0xE] = rng.choice([0, 1, 5, 0x7F, 0x80, 0xFF, 0x40])
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
    elif routine == '214B:009C':                                    # the source text (args 0 and 1) of the length at the clip 0x50 and either side, the destination (args 2 and 3)
        length = rng.choice([0, 1, 5, 0x4F, 0x50, 0x51, 0x60, 0xFF])
        text = bytes(rng.choice(b'abcxyz`{@[AZ09 ') for _ in range(length))
        slin, dlin = region(), region() + 0x200
        blob(slin, bytes([length]) + text)
        sseg, soff = pair(slin)
        dseg, doff = pair(dlin)
        put(0, soff)
        put(1, sseg)
        put(2, doff)
        put(3, dseg)
    elif routine == '0791:419C':                                    # the sides' bases DS:0668 and 0669; the pitch records (+0xD the player) and the players' positions; the posts table at DS:079E; the direction bytes at DS:7920
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 11]):02x}{rng.choice([0, 11, 11]):02x}')
        data = bytearray(rng.randrange(256) for _ in range(0x16 * 24))
        for slot in range(24):
            data[slot * 0x16 + 0xD:slot * 0x16 + 0xF] = rng.randrange(60).to_bytes(2, 'little')
        blob(ds(0x80E8), data)
        pdata = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            pdata[p * 0x14 + 6] = rng.randrange(4)
        blob(ds(PLAYERS), pdata)
        link(0xA91B, PLAYERS)
        words_at(0x79E, 4, [0x0002, 0x0003, 0x00FE, 0x0020, 0x01E0, 0x0004, 0x00FC, 0x0005, 0x00FB])
        out.append(f'mem {ds(0x7920):#x} {rng.choice([1, 0xFF]):02x}{rng.choice([1, 0xFF]):02x}')
    elif routine == '1771:3431':                                    # the player (arg 0); his position +6 and byte +5; the answers of the hardness (AL below 4 or not) and the set test (ZF) per call
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            data[p * 0x14 + 6] = rng.choice([0, 1, 2, 2, 2, 3])
            data[p * 0x14 + 5] = rng.choice([5, 0xD, 0xE, 0xE, 0xF])
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        put(0, rng.randrange(60))
        script = [rng.choice([0, 3, 4, 5, 0x100, 0x103, 0xFF]), rng.choice(small), rng.choice(small), rng.choice(small), rng.choice(small), rng.choice(small)]
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(6)))
    elif routine == '23E4:0676':                                    # count (arg 0), index (arg 1), the source text (args 2 and 3), the destination (args 4 and 5)
        length = rng.choice([0, 1, 5, 20, 255])
        text = bytes(rng.randrange(256) for _ in range(length))
        slin, dlin = region(), region() + 0x200
        blob(slin, bytes([length]) + text)
        sseg, soff = pair(slin)
        dseg, doff = pair(dlin)
        put(0, rng.choice([0, 1, 3, length, length + 1, 0x7FFF, 0x8000, 0xFFFF]))
        put(1, rng.choice([0, 1, 2, length, length + 1, 0x8000, 0xFFFF, 0xFFFE]))
        put(2, soff)
        put(3, sseg)
        put(4, doff)
        put(5, dseg)
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def geo_lines(routine, seed, sp):
    """T53: extra case lines for the invoke-chained geometry routines and the smallest of the rest, in a stream of their own: the pitch records at DS:80E8 (+6 the slot at the
    bounds 0xB and 0xC, +1 a signed height, +0x12 the state), the slots DS:830B and 830C, the squads and players, the parent frames of the nested news routines, and scripts whose
    positions follow the path of each (the answers of 0791:2956, the draw and the tour test of 000E:5E6C). Pointers are laid after the arrays that could cover them."""
    rng = random.Random(seed * 11587 + 53)
    far = GEO[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37000)
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    COUNTRIES, PLAYERS, FIXTURES = 0x8900, 0x8C00, 0x9E00

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def far_at(at, lin):
        out.append(f'mem {ds(at):#x} {word(lin & 0xF)}{word(lin >> 4)}')

    def squads(zero=False):
        data = bytearray()
        for _ in range(4):
            data += b''.join((0 if zero and rng.random() < 0.2 else rng.randrange(60)).to_bytes(2, 'little') for _ in range(20))
            data += bytes(rng.randrange(256) for _ in range(0xBF - 40))
        blob(ds(COUNTRIES), data)

    def players(fields=None):
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            for off, values in (fields or {}).items():
                data[p * 0x14 + off] = rng.choice(values)
        blob(ds(PLAYERS), data)

    def pitch(slots=(0, 1, 0xA, 0xB, 0xB, 0xC, 0xC, 0xD, 0x14, 0x16, 0xFF), heights=(0, 1, 5, 0xFB, 3, 0xFD, 0x7F, 0x80, 0xFF, 0x81), states=(0, 1, 2, 3)):
        data = bytearray(rng.randrange(256) for _ in range(0x16 * 24))
        for slot in range(24):
            data[slot * 0x16 + 6] = rng.choice(slots)
            data[slot * 0x16 + 1] = rng.choice(heights)
            data[slot * 0x16 + 0x12] = rng.choice(states)
        blob(ds(0x80E8), data)

    def frame_link():                                               # a parent frame above the routine's own
        return (sp + 0x40 + 2 * rng.randrange(0x60)) & 0xFFFF

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine == '1771:7E4A':                                      # the player word (arg 0): 0 is none; the players' byte +1 (the age)
        players({1: [0, 1, 5, 0x7F, 0xFE, 0xFF]})
        link(0xA91B, PLAYERS)
        put(0, rng.choice([0, 0, rng.randrange(60), rng.randrange(60), rng.randrange(60)]))
    elif routine == '0791:DAF8':                                    # the country (arg 0); the next fixture DS:9B43; the fixtures table at DS:A92B; the answers of 55FC and 5A38
        put(0, rng.randrange(4))
        out.append(f'mem {ds(0x9B43):#x} {word(rng.choice([0, 1, 5, 17, 0x7FF, rng.randrange(1 << 16)]))}')
        link(0xA92B, FIXTURES)
        script = [rng.choice([0, 1, 0x100, 0x101, 5, 0x80, 0xFF]), rng.choice([0, 1, 0x100, 0x101, 5, 0x80, 0xFF])] + answers[:4]     # AL 0x80 and above sets SF in the test of AL
    elif routine == '000E:070B':                                    # the heading text's pointer (args 0 and 1), the row (arg 2)
        pointer(0)
        put(2, rng.choice([0, 1, 5, 0xFFF8, rng.randrange(1 << 16)]))
    elif routine == '1771:34E7':                                    # the country (arg 0): squads with empty slots, the players
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        squads(zero=True)
        players({0xF: [0, 1, 0xFF, 0x10]})
        link(0xA917, COUNTRIES)
        link(0xA91B, PLAYERS)
    elif routine == '0791:BBFF':                                    # the tactics byte (arg 0), the country (arg 1): squads with empty slots
        put(0, rng.choice([0, 1, 5, 0xFF, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.randrange(4))
        squads(zero=True)
        link(0xA917, COUNTRIES)
    elif routine == '0791:2B28':                                    # the record's pointer (args 0 and 1), the code (arg 2): the record's slot byte +6 at the bounds
        lin = pointer(0)
        byte(lin + 6, rng.choice([0, 1, 5, 0xA, 0xB, 0xB, 0xC, 0xC, 0xD, 0x16, 0xFF]))
        put(2, rng.choice([0, 1, 7, 0x100, 0x1FF, rng.randrange(1 << 16)]))
    elif routine == '0791:29B3':                                    # the ball slot DS:830B (the side flag), the sides' bases DS:0668, the heights +1 of the pitch records (equal in size, opposite in sign)
        out.append(f'mem {ds(0x830B):#x} {rng.choice([0, 1, 5, 0xA, 0xB, 0xC, 0xD, 0x16, 0xFF]):02x}')
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 11]):02x}{rng.choice([0, 11, 11]):02x}')
        pitch()
    elif routine == '0791:28B2':                                    # the state (arg 0); the pitch records' state +0x12 (all equal to it in a quarter of the cases); the ball and second slots; the answers of 2956
        state = rng.choice([0, 1, 2, 3, 0x100, 0x1FF])
        put(0, state)
        mode = rng.choice(['all', 'most', 'free', 'free'])
        pitch(states=(state & 0xFF,) if mode == 'all' else (0, 1, 2, 3))
        if mode == 'most':
            slot = rng.randrange(1, 23)
            data = bytes([(state + 1) & 0xFF])
            out.append(f'mem {ds(0x80E8 + slot * 0x16 + 0x12):#x} {data.hex()}')
        out.append(f'mem {ds(0x830B):#x} {rng.choice([0, 1, 5, 0x16, 0xFF]):02x}{rng.choice([0, 1, 5, 0x16, 0xFF]):02x}')
        script = [rng.choice([0, 1, 0x100, 0x101, 5]) if mode != 'all' else rng.choice([0, 1]) for _ in range(30)]
    elif routine in ('0791:2AD4', '0791:2AA3'):                     # the code (arg 0); the slots DS:830B and 830C at the bounds; the records' slot bytes +6
        put(0, rng.choice([0, 1, 7, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0x830B):#x} {rng.choice([0, 1, 5, 0xA, 0xB, 0xC, 0xD, 0x16]):02x}{rng.choice([0, 1, 0xA, 0xB, 0xC, 0xD, 0x15, 0x16]):02x}')
        pitch()
    elif routine == '000E:5E6C':                                    # the frame link (arg 0): +6 the country, -0x21 the stage's kind; the country's byte +0x2E; the club names DS:9B68; the draw and the tour test
        parent = frame_link()
        put(0, parent)
        stack(parent + 6, rng.randrange(4))
        stack(parent - 0x21, rng.choice([0, 16, 17, 24, 25, 32, 33, 0x100, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(COUNTRIES):#x} ' + ''.join(f'{rng.randrange(256):02x}' for _ in range(4 * 0xBF)))
        link(0xA917, COUNTRIES)
        link(0xA923, 0x8800)
        far_at(0x9B68, region())
        choice = rng.choice([1, 2, 3, 3, 0, 4])
        tour = rng.choice([0, 0x100, 1, 0x101])                     # AL of 000E:5DAF: zero adds the second part
        script = [rng.choice(small) for _ in range(12)]
        script[2] = choice
        script[7 if choice in (1, 2, 3) else 6] = tour
    elif routine == '1771:5D02':                                    # the frame link (arg 0): +6 the kind; the country (arg 1); the country's byte +0x3B; the game record's word +0x28; the lists at DS:A92F
        parent = frame_link()
        put(0, parent)
        put(1, rng.randrange(4))
        stack(parent + 6, rng.choice([0, 1, 2, 3, 5, 0x105, 0xFF]))
        data = bytearray(rng.randrange(256) for _ in range(4 * 0xBF))
        for c in range(4):
            data[c * 0xBF + 0x3B] = rng.choice([0, 1, 2, 3, 4, 5, 6])
        blob(ds(COUNTRIES), data)
        out.append(f'mem {ds(0x8800):#x} ' + ''.join(f'{rng.randrange(256):02x}' for _ in range(0x60)))
        link(0xA917, COUNTRIES)
        link(0xA923, 0x8800)
        link(0xA92F, 0x9000)
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def ord_lines(routine, seed, sp):
    """T54: extra case lines for `computer_order` and the eleven routines of 10 to 50 lines, in a stream of their own: the parent frames of the nested ones (the side byte and the
    order array of 9ED3, the far pointer to the record of 5A33, the country of AC67), the countries, squads, players, fixtures and game record they read, the pitch records for the
    chained callees, and scripts of answers (the keys of 278A for the sort, the draws, the strengths). Pointers are laid after the arrays that could cover them."""
    rng = random.Random(seed * 12011 + 54)
    far = ORD[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37000)
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    COUNTRIES, PLAYERS, FIXTURES, GAMEREC, LISTS = 0x8900, 0x8C00, 0x9E00, 0x8800, 0x9000

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def squads(values=60, zero=False):
        data = bytearray()
        for _ in range(4):
            data += b''.join((0 if zero and rng.random() < 0.2 else rng.randrange(values)).to_bytes(2, 'little') for _ in range(20))
            data += bytes(rng.randrange(256) for _ in range(0xBF - 40))
        return data

    def players(fields=None):
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            for off, values in (fields or {}).items():
                data[p * 0x14 + off] = rng.choice(values)
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)

    def pitch():
        data = bytearray(rng.randrange(256) for _ in range(0x16 * 24))
        for slot in range(24):
            data[slot * 0x16 + 6] = rng.choice([0, 1, 0xA, 0xB, 0xB, 0xC, 0xC, 0xD, 0x14, 0x16, 0xFF])
            data[slot * 0x16 + 1] = rng.choice([0, 1, 5, 0xFB, 3, 0xFD, 0x7F, 0x80, 0xFF, 0x81])
            data[slot * 0x16 + 0x12] = rng.choice([0, 1, 2, 3])
        blob(ds(0x80E8), data)

    def frame_link(low=0x40):                                       # a parent frame above the routine's own
        return (sp + low + 2 * rng.randrange(0x60)) & 0xFFFF

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine == '0791:9ED3':                                      # the parent's frame (arg 0): the side byte at -31, the order array at 12 * side - 26; DS:668 + side; the keys of 278A
        parent = frame_link(0x800)
        put(0, parent)
        byte(SS * 16 + parent - 31, rng.choice([0, 0, 1, 1, 2, 0xFF, 0xFE, 0x80]))
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 1, 11, 0xF8, rng.randrange(256)]):02x}{rng.choice([0, 11, 12, 0xF5, rng.randrange(256)]):02x}{rng.choice([0, 22, rng.randrange(256)]):02x}')
        keys = [0, 1, 2, 3, 0x7FFF, 0x8000, 0xFFFF] if rng.random() < 0.3 else [0, 1, 2, 3]
        script = [rng.choice(keys) for _ in range(260)]
    elif routine == '1771:7FB1':                                    # the player word (arg 1); the return word 0x8073 in half of the cases; the players' array
        put(1, rng.choice([0, 1, 5, 17, 59, 60, 0x100, rng.randrange(1 << 16)]))
        stack(sp, rng.choice([0x8073, 0x8073, rng.randrange(1 << 16)]))
        players()
    elif routine == '1771:4D8A':                                    # the country (arg 0): the squads
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(4), 0x100]))
        blob(ds(COUNTRIES), squads(0x10000 if rng.random() < 0.2 else 60, zero=True))
        link(0xA917, COUNTRIES)
    elif routine == '0791:7FCF':                                    # the side (arg 0) and the keeper (arg 1), as bytes
        put(0, rng.choice([0, 1, 2, 0xFF, 0x80, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 1, 2, 0xFF, 0x80, 0x100, 0x101, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0x77C):#x} ' + ''.join(f'{rng.randrange(256):02x}' for _ in range(0x120)))      # the waits DS:87C + 2 * keeper (the keeper as a signed byte)
    elif routine == '0791:C50C':                                    # the two player words (args 0 and 1): the players' array
        put(0, rng.choice([0, 1, 5, 59, 0x100, rng.randrange(60)]))
        put(1, rng.choice([0, 1, 5, 59, 0x100, rng.randrange(60)]))
        players({6: [0, 1, 5, 0xA, 0xFF]})
    elif routine in ('0791:5A33', '0791:593B'):                     # the parent's frame (arg 0): the far pointer to the record at +6, a byte at -2; the template (arg 1); the flags DS:8324 to 8327
        parent = frame_link()
        put(0, parent)
        put(1, rng.choice([0, 1, 0x1B, 0x1B, 0x1B, 0x100, rng.randrange(1 << 16)]))
        lin = region()
        seg, off = pair(lin)
        stack(parent + 6, off)
        stack(parent + 8, seg)
        byte(lin + 6, rng.choice([0, 1, 5, 0xA, 0xB, 0xB, 0xC, 0xC, 0xD, 0x16, 0xFF]))
        byte(SS * 16 + parent - 2, rng.choice([0, 1, 5, 0xA, 0xB, 0xC, 0x16, 0xFF]))
        out.append(f'mem {ds(0x8324):#x} {rng.choice([0, 0, 1, 2, 0x80, 0xFF]):02x}')
        out.append(f'mem {ds(0x8326):#x} {rng.choice([0, 0, 0, 1, 5]):02x}{rng.choice([0, 1, 5, 5, 6]):02x}')
        out.append(f'mem {ds(0x82FC):#x} ' + ''.join(word(rng.choice([0, 1, 4, 5, 7, 0x7FFF, 0x8000, 0xFFFF, rng.randrange(1 << 16)])) for _ in range(3)))
        out.append(f'mem {ds(0x7FC):#x} ' + ''.join(f'{rng.choice([0, 0, 1, 2, rng.randrange(256)]):02x}' for _ in range(256 if rng.random() < 0.3 else 8)))
        pitch()
        if routine == '0791:593B':                                  # 06D0 must answer non-zero to go on, then 06FA either way
            script = [rng.choice([1, 1, 0x101, 5, 0xFF, 0]), rng.choice([0, 1, 0x100, 0x101])] + answers[:8]
    elif routine == '0791:DB38':                                    # the country (arg 0): the lists at DS:A92F (36 fixture words a country), the fixtures table at DS:A92B (8 bytes each, byte +0 marked 0xFE or 0xFF)
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        marked = rng.random() < 0.25
        lists = bytearray()
        for _ in range(4):
            lists += b''.join((rng.randrange(1, 41) if marked else rng.choice([0, rng.randrange(1, 41), rng.randrange(1, 41), 41])).to_bytes(2, 'little') for _ in range(36))      # a marked table is searched down to index 0 only through words 1 to 40
        blob(ds(LISTS), lists)
        fixtures = bytearray(rng.randrange(256) for _ in range(8 * 48))
        for n in range(48):
            fixtures[n * 8] = rng.choice([0xFE, 0xFF] if marked else [0xFE, 0xFF, 0xFD, 0, 5, 0x7F, 0xFE])
        blob(ds(FIXTURES), fixtures)
        link(0xA92F, LISTS)
        link(0xA92B, FIXTURES)
        script = [rng.choice([0, 1, 0x100, 0x101, 5, 0x80, 0xFF]) for _ in range(2)] + answers[:4]
    elif routine == '1771:5D94':                                    # the group, the kind, A and B (args 0 to 3); the game record and its count +0x28; the fixtures at DS:A92B; the countries' bytes +0x2E and +0x3B; the lists
        put(0, rng.choice([0, 1, 5, 0xFF, 0x105]))
        put(1, rng.choice([0, 1, 2, 3, 5, 0x105, 0xFF]))
        put(2, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        put(3, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        data = bytearray(rng.randrange(256) for _ in range(4 * 0xBF))
        for c in range(4):
            data[c * 0xBF + 0x2E] = rng.choice([0, 0x7F, 0x80, 0x81, 0xFF, 0x80, rng.randrange(256)])
            data[c * 0xBF + 0x3B] = rng.choice([0, 1, 2, 3, 4, 5, 6])
        blob(ds(COUNTRIES), data)
        game = bytearray(rng.randrange(256) for _ in range(0x60))
        game[0x28:0x2A] = rng.choice([0, 1, 5, 17, 40, 0x7FF, rng.randrange(1 << 16)]).to_bytes(2, 'little')
        blob(ds(GAMEREC), game)
        blob(ds(FIXTURES), bytes(rng.randrange(256) for _ in range(8 * 48)))
        blob(ds(LISTS), bytes(rng.randrange(256) for _ in range(0x60)))
        link(0xA917, COUNTRIES)
        link(0xA923, GAMEREC)
        link(0xA92B, FIXTURES)
        link(0xA92F, LISTS)
    elif routine == '0791:798D':                                    # the pitch record's far pointer (args 0 and 1): the player word at +0xD, the slot byte +6; the game record's byte +0x3F; the counters; the players
        lin = pointer(0)
        byte(lin + 6, rng.choice([0, 1, 5, 0xA, 0xB, 0xC, 0xD, 0x16, 0xFF]))
        blob(lin + 0xD, rng.choice([0, 1, 5, 59, 0x100, rng.randrange(60)]).to_bytes(2, 'little'))
        game = bytearray(rng.randrange(256) for _ in range(0x60))
        game[0x3F] = rng.choice([0, 1, 5, 0x7F, 0x80, 0xFF, rng.randrange(256)])
        blob(ds(GAMEREC), game)
        link(0xA923, GAMEREC)
        out.append(f'mem {ds(0x8321):#x} {word(rng.choice([0, 1, 4, 4, 5, 5, 6, 0xFFFF]))}')
        out.append(f'mem {ds(0x7B85):#x} ' + ''.join(f'{rng.choice([0, 1, 0xFF, 0xFE, rng.randrange(256)]):02x}' for _ in range(20)))
        out.append(f'mem {ds(0x830B):#x} {rng.choice([0, 1, 5, 0xA, 0xB, 0xC, 0xD, 0x16]):02x}{rng.choice([0, 1, 0xA, 0xB, 0xC, 0xD, 0x15, 0x16]):02x}')
        players({0: [0, 1, 2, 0x80, 0xFF]})
        pitch()
    elif routine == '0791:AC67':                                    # the parent's frame (arg 0): the country word at +6; the bench slot k (arg 1); the squads; the players' byte +7; the bench table DS:99A2
        parent = frame_link()
        put(0, parent)
        put(1, rng.choice([1, 2, 5, 11, 12, 19, 20, 0, 21, rng.randrange(1, 21)]))
        stack(parent + 6, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        blob(ds(COUNTRIES), squads(60, zero=True))
        link(0xA917, COUNTRIES)
        players({7: [0, 1, 2, 3, 4, 5, 11, 12, rng.randrange(256)]})
        out.append(f'mem {ds(0x99A2):#x} ' + ''.join(f'{rng.choice([0, 0, 1, 2, 5, 11, 20, 21, rng.randrange(256)]):02x}' for _ in range(0x20)))
        strength = rng.choice([0, 1, 2, 3])
        script = [rng.choice([0, 0, 0, 1, 0x100, 0x101]), strength, strength if rng.random() < 0.4 else rng.choice([0, 1, 2, 3])] + answers[:8]      # the two strengths equal in two cases of five
    elif routine == '0791:CAB0':                                    # the sides' countries DS:9B34; the squads; the players' bytes +0x10 and the performance word +0x12; the answers of 0C57 for the reserves
        out.append(f'mem {ds(0x9B34):#x} {word(rng.choice([0, 1, 2, 3]))}{word(rng.choice([0, 1, 2, 3]))}')
        blob(ds(COUNTRIES), squads(60, zero=True))
        link(0xA917, COUNTRIES)
        perf = [0x7FFF, 0, 1, 2, 2, 3, 100, 100, 4999, 5000, 5001, 0x7FFE, 0x8000, 0xFFFF, 10000, 15000, 5001]
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            data[p * 0x14 + 0x12:p * 0x14 + 0x14] = rng.choice(perf + [rng.randrange(1 << 16)]).to_bytes(2, 'little')
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        script = [rng.choice([0, 1, 0x100, 0x101]) for _ in range(30)]
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def tak_lines(routine, seed, sp):
    """T55: extra case lines for the first subtree of the takers family, in a stream of their own: the Pascal strings and far pointers of `Pos` and `Str`, the stack bytes the
    message line and the big digits read where the guest callee would have left them, the squads, players, fixtures and tables the others read, and scripts whose positions follow
    the path of each (the answers of the questions of 0B7C, the keys of 1FDD). Pointers are laid after the arrays that could cover them."""
    rng = random.Random(seed * 12503 + 55)
    far = TAK[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    region = lambda: rng.randrange(0x34A40, 0x37000)
    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5]
    COUNTRIES, PLAYERS, FIXTURES, GAMEREC, LISTS = 0x8900, 0x8C00, 0x9E00, 0x8800, 0x9000

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def place(k, lin):                                               # a far pointer to `lin` in the arguments k (offset) and k + 1 (segment)
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def pascal(text):
        return bytes([len(text)]) + bytes(text)

    def players(fields=None):
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            for off, values in (fields or {}).items():
                data[p * 0x14 + off] = rng.choice(values)
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        return data

    def squads(values=60, zero=True):
        data = bytearray()
        for _ in range(4):
            data += b''.join((0 if zero and rng.random() < 0.2 else rng.randrange(values)).to_bytes(2, 'little') for _ in range(20))
            data += bytes(rng.randrange(256) for _ in range(0xBF - 40))
        return data

    answers = [rng.choice(small if rng.random() < 0.6 else small + [0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]) for _ in range(40)]
    script = None
    if routine == '23E4:06E3':                                      # the string s (args 0, 1) and the substring (args 2, 3), Pascal strings over a small alphabet
        alphabet = rng.choice([b'ab', b'abc', b'abcd'])
        text = bytes(rng.choice(alphabet) for _ in range(rng.choice([0, 1, 2, 5, 12, 40, rng.randrange(60)])))
        mode = rng.choice(['inside', 'inside', 'edge', 'free', 'long', 'empty'])
        if mode == 'inside' and len(text) > 1:
            i = rng.randrange(len(text))
            sub = text[i:i + rng.choice([1, 2, 3, 5])]
        elif mode == 'edge' and text:
            sub = text[-rng.choice([1, 2, 3]):] if rng.random() < 0.5 else text[:rng.choice([1, 2, 3])]
        elif mode == 'long':
            sub = bytes(rng.choice(alphabet) for _ in range(len(text) + rng.choice([1, 2, 5])))
        elif mode == 'empty':
            sub = b''
        else:
            sub = bytes(rng.choice(alphabet) for _ in range(rng.choice([0, 1, 1, 2, 3, 5])))
        lin = region()
        blob(lin, pascal(text))
        blob(lin + 0x100, pascal(sub))
        place(0, lin)
        place(2, lin + 0x100)
    elif routine == '214B:09DA':                                    # the value (args 0, 1: low and high word), the destination string (args 2, 3)
        value = rng.choice([0, 1, 9, 10, 99, 12345, 99999, 0x7FFFFFFF, 0xFFFFFFFF, 0xFFFFFFF6, 0x80000000, 0x80000001, rng.randrange(1 << 32), rng.randrange(1 << 20)])
        put(0, value & 0xFFFF)
        put(1, value >> 16)
        place(2, region())
    elif routine == '214B:0350':                                    # the screen (args 0, 1), the text (args 2, 3), the row (arg 4); the stack bytes the copy leaves; DS:7922, 7923
        lin = region()
        place(0, lin)
        blob(lin, bytes(rng.randrange(256) for _ in range(8)))
        text = bytes(rng.choice(b'ab c?') for _ in range(rng.choice([0, 1, 5, 20, 40, rng.randrange(1, 81)])))
        tin = lin + 0x100
        blob(tin, pascal(text))
        place(2, tin)
        put(4, rng.choice([0, 1, 5, 23, 24, 0x100, 0x1FF, rng.randrange(1 << 16)]))
        byte(SS * 16 + ((sp - 0x52) & 0xFFFF), rng.choice([32, 32, 0x41, 0]))      # the line's first character (BP - 0x50) is tested against 32
        byte(SS * 16 + ((sp - 0x53) & 0xFFFF), rng.choice([0, 1, 5, 40, 79, 80, 81, 0xFF]))      # the line's length byte (BP - 0x51)
        out.append(f'mem {ds(0x7922):#x} {rng.randrange(256):02x}{rng.randrange(256):02x}')
        script = [rng.choice(small) for _ in range(40)]
    elif routine == '0791:0B7C':                                    # the question's text (args 0, 1); the key DS:A976; the answers of 0723 and 19B2 (the 9th and 11th calls)
        lin = region()
        blob(lin, pascal(bytes(rng.choice(b'abc xyz') for _ in range(rng.randrange(60)))))
        place(0, lin)
        out.append(f'mem {ds(0xA976):#x} {rng.choice([0x59, 0x79, 0x4E, 0, rng.randrange(256)]):02x}')
        script = [rng.choice(small) for _ in range(14)]
        script[8] = rng.choice([0, 0x100, 1, 0x101, 5])
        script[10] = rng.choice([0x59, 0x59, 0x159, 0x58, 0x79, 0, 0x100])
    elif routine == '0791:054C':                                    # the two numbers (args 0 and 1); DS:A96A; the stack bytes at BP - 6 the copy leaves (the length, then digits)
        put(0, rng.choice([0, 1, 5, 0xFF, 0x100, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 9, 10, 99, 12345, 0xFFFF, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0xA96A):#x} ' + ''.join(f'{rng.randrange(256):02x}' for _ in range(4)))
        base = (sp - 2 - 6) & 0xFFFF
        blob(SS * 16 + base, bytes([rng.choice([0, 1, 2, 2, 3, 5]), *[rng.choice(b'0123456789') for _ in range(5)]]))
    elif routine == '0791:0712':                                    # the pointer (args 0, 1); the scores DS:9B3D and 9B3C
        place(0, region())
        out.append(f'mem {ds(0x9B3C):#x} {rng.choice([0, 1, 9, 10, 99, 0xFF, rng.randrange(256)]):02x}{rng.choice([0, 1, 9, 10, 99, 0xFF, rng.randrange(256)]):02x}')
    elif routine == '1771:5E3A':                                    # P, group, kind, X, Y (args 0 to 4); the countries' words +0x2F
        p = rng.choice([0, 1, 2, 3, 5])
        put(0, p)
        put(1, rng.choice([0, 1, 5, 0xFF, 0x105]))
        put(2, rng.choice([0, 1, 1, 2, 3, 0x101]))
        put(3, p if rng.random() < 0.5 else rng.choice([0, 1, 2, 3, 5]))
        put(4, rng.choice([0, 1, 2, 3, 5]))
        blob(ds(COUNTRIES), bytes(rng.randrange(256) for _ in range(6 * 0xBF)))
        link(0xA917, COUNTRIES)
        blob(ds(GAMEREC), bytes(rng.randrange(256) for _ in range(0x60)))
        link(0xA923, GAMEREC)
        blob(ds(FIXTURES), bytes(rng.randrange(256) for _ in range(8 * 48)))
        link(0xA92B, FIXTURES)
        blob(ds(LISTS), bytes(rng.randrange(256) for _ in range(0x60)))
        link(0xA92F, LISTS)
    elif routine == '0791:DBFA':                                    # the country (arg 0); the game record at DS:A923 (byte +1 an index, the byte at +index+0x13 a flag); the lists and fixtures DB38 reads
        put(0, rng.choice([0, 1, 2, 3, 3, rng.randrange(4)]))
        game = bytearray(rng.randrange(256) for _ in range(0x120))
        index = rng.choice([0, 1, 2, 5, 0x20])
        game[1] = index
        game[index + 0x13] = rng.choice([0, 0, 1, 0xFF])
        blob(ds(GAMEREC), game)
        link(0xA923, GAMEREC)
        lists = bytearray()
        for _ in range(4):
            lists += b''.join(rng.choice([0, rng.randrange(1, 41), rng.randrange(1, 41), 41]).to_bytes(2, 'little') for _ in range(36))
        blob(ds(LISTS), lists)
        fixtures = bytearray(rng.randrange(256) for _ in range(8 * 48))
        for n in range(48):
            fixtures[n * 8] = rng.choice([0xFE, 0xFF, 0xFD, 0, 5, 0x7F, 0xFE])
        blob(ds(FIXTURES), fixtures)
        link(0xA92F, LISTS)
        link(0xA92B, FIXTURES)
        out.append(f'mem {ds(0x9B43):#x} {word(rng.choice([0, 1, 5, 17, rng.randrange(1 << 16)]))}')
        script = [rng.choice([0, 1, 0x100, 0x101, 5, 0x80]) for _ in range(10)]
    elif routine == '0791:A920':                                    # the player word (arg 0); his country byte +0; the squad's eleven words with his word among them; DS:9B36, DS:668
        w = rng.choice([0, 1, 5, 17, 59, rng.randrange(60)])
        put(0, w)
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        country = rng.randrange(4)
        for p in range(60):
            data[p * 0x14] = rng.randrange(4)
        if w < 60:
            data[w * 0x14] = country
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        squad = bytearray(squads(60))
        for _ in range(rng.choice([0, 1, 1, 2, 3])):
            k = rng.randrange(11)
            squad[country * 0xBF + 2 * k:country * 0xBF + 2 * k + 2] = w.to_bytes(2, 'little')
        blob(ds(COUNTRIES), squad)
        link(0xA917, COUNTRIES)
        out.append(f'mem {ds(0x9B36):#x} {word(country if rng.random() < 0.5 else rng.randrange(4))}')
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 11]):02x}{rng.choice([0, 11, 11]):02x}')
    elif routine == '0791:1FDD':                                    # the slot, the element and the side (args 0 to 2); DS:764 and 765 (the first candidate); DS:668; the pitch records' player words +0xD
        put(0, rng.choice([0, 1, 2, 3, 4, 5, 5, 0x105]))
        put(1, rng.choice([0, 1, 4, 5, 0x100]))
        put(2, rng.choice([0, 1, 0xFF, 2, 0x80, 0x101]))
        out.append(f'mem {ds(0x764):#x} {rng.choice([0, 1, 3, 6, 8, 9, 10, 10, 11]):02x}{rng.choice([0, 1, 3, 6, 8, 9, 10, 11]):02x}')
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 11]):02x}{rng.choice([0, 11, 11]):02x}')
        data = bytearray(rng.randrange(256) for _ in range(0x16 * 24))
        for slot in range(24):
            data[slot * 0x16 + 0xD:slot * 0x16 + 0xF] = rng.choice([0, 1, 5, 17, rng.randrange(1, 60)]).to_bytes(2, 'little')
        blob(ds(0x80E8), data)
        out.append(f'mem {ds(0x9976):#x} ' + ''.join(f'{rng.choice([0, 0, rng.randrange(256)]):02x}' for _ in range(0x30)))
        script = [rng.choice([0, 0, 0, 1, 0x100, 0x101]) for _ in range(40)]
        for k in range(1, 40, 5):
            script[k] = rng.choice([0, 1, 2, 3, 5, 0x20])      # a slot, a key
    elif routine == '1771:3BD3':                                    # the player word (arg 0); players' bytes +0, +6, +0xF, +0x10; the squads; DS:C1E, DS:9B36, the marks DS:9A3E, DS:AAB2; the answers
        put(0, rng.choice([0, 1, 5, 17, 59, rng.randrange(60)]))
        players({0: [0, 1, 2, 3], 6: [0, 1, 5, 0xFF], 0xF: [0, 1, 2, 3, 0x10, 0xFF], 0x10: [0, 1, 2, 3, 0x80]})
        blob(ds(COUNTRIES), squads(60))
        link(0xA917, COUNTRIES)
        out.append(f'mem {ds(0xC1E):#x} {rng.choice([0, 1, 1, 5]):02x}')
        out.append(f'mem {ds(0x9B36):#x} {word(rng.choice([0, 1, 2, 3]))}')
        out.append(f'mem {ds(0x9A3E):#x} ' + ''.join(word(rng.choice([0, 0, rng.randrange(1, 60)])) for _ in range(48)))
        out.append(f'mem {ds(0xAAB2):#x} {rng.randrange(256):02x}')
        script = [rng.choice(small + [11, 1, 4]) for _ in range(40)]
    out.append('script ' + ' '.join(str(a) for a in (script if script is not None else answers)))
    return out


def card_lines(routine, seed, sp):
    """T56: extra case lines for the player card and the order screen, in a stream of their own: the player's record fields and the label tables of 42BC, the parent's order
    frame, squads, pitch records and keys of 9B93, and scripts whose positions follow the path of each (the answers of the set tests on the card, and the fit-player counts that
    end the order screen's loop). Pointers are laid after the arrays that could cover them."""
    rng = random.Random(seed * 12911 + 56)
    far = CARD[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    COUNTRIES, PLAYERS = 0x8900, 0x8C00

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def players():
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            base = p * 0x14
            data[base] = rng.choice([0, 1, 2, 3])
            data[base + 6] = rng.choice([0, 1, 2, 5])
            data[base + 7] = rng.choice([0, 1, 2, 5])
            data[base + 12] = rng.choice([0, 1, 16, 31, 32, 33, 0x40, 0x7F, 0x80, 0xFF])
            data[base + 14] = rng.choice([0, 1, 5, 0x1F, 0x20, 0xFF])
            data[base + 16] = rng.choice([0, 1, 2, 3, 0x10, 0x80, 0xFF])
        blob(ds(PLAYERS), data)
        link(0xA91B, PLAYERS)
        return data

    if routine == '1771:42BC':
        w = rng.choice([0, 1, 5, 17, 33, 59, rng.randrange(60), rng.randrange(60)])
        put(0, w)
        data = players()
        out.append(f'mem {ds(0x7880):#x} ' + ''.join(f'{rng.choice([0, 1, 2, 3, 5, 9, 15]):02x}' for _ in range(0xB0)))      # the label tables DS:78A3, 78C4, 78D5, 78F6, 7917
        out.append(f'mem {ds(0xC1E):#x} {rng.choice([0, 1, 5]):02x}')
        script = [rng.choice([0, 1, 2, 3, 5, 11, 12, 13, 0x100, 0x101, 0xFF, 0x8000]) for _ in range(64)]
        mode = rng.choice(['free', 'free', 'none', 'none', 'eight', 'injured', 'first', 'second', 'third'])
        if w and mode != 'free':
            rec = data[w * 0x14: w * 0x14 + 0x14] if w < 60 else None
            if rec is not None:
                rec14 = 0 if mode == 'injured' else rng.choice([1, 5, 0x1F, 0x20, 0xFF])
                byte(ds(PLAYERS) + w * 0x14 + 14, rec14)
                first_line = rng.choice([1, 0x100])                              # 3041's answer: the nation or the club line
                script[14] = first_line
                base = 16 if first_line & 0xFF else 17
                bar = 1 if ((rec[12] ^ 0x80) - 0x80) < 32 else 0
                eight = base + 10 + bar + (1 if rec14 else 0) + 1 + 6 + 3
                for k in range(eight - 3, eight):                                # the three trait tests: none set
                    script[k] = rng.choice([0, 0x100])
                script[eight] = 1 if mode == 'eight' else rng.choice([0, 0x100])
                status = eight + 1
                for k in range(3):
                    script[status + k] = rng.choice([0, 0x100])
                if mode in ('first', 'second', 'third'):
                    script[status + ('first', 'second', 'third').index(mode)] = rng.choice([1, 0x101])
                script[status + 3] = rng.choice([0, 1, 5, 11, 12, 13, 0x100])  # 3A82: in the eleven or not
                script[status + 4] = rng.choice([1, 5, 11, 12, 13, 0x100])
    else:                                                            # 0791:9B93
        parent = (sp + 0x80 + 2 * rng.randrange(0x60)) & 0xFFFF
        put(0, parent)
        side = rng.choice([0, 1])
        byte(SS * 16 + parent - 31, side)
        data = bytearray()
        for _ in range(4):
            data += b''.join((0 if rng.random() < 0.1 else rng.randrange(1, 60)).to_bytes(2, 'little') for _ in range(20))
            data += bytes(rng.randrange(256) for _ in range(0xBF - 40))
        blob(ds(COUNTRIES), data)
        link(0xA917, COUNTRIES)
        out.append(f'mem {ds(0x9B34):#x} {word(rng.choice([0, 1, 2, 3]))}{word(rng.choice([0, 1, 2, 3]))}')
        players()
        pitch = bytearray(rng.randrange(256) for _ in range(0x16 * 24))
        for slot in range(24):
            pitch[slot * 0x16 + 0xD:slot * 0x16 + 0xF] = rng.randrange(60).to_bytes(2, 'little')
        blob(ds(0x80E8), pitch)
        link(0x7C16, 0xC000)
        link(0x7C22, 0xC800)
        out.append(f'mem {ds(0x668):#x} {rng.choice([0, 0, 11]):02x}{rng.choice([0, 11, 11]):02x}')
        out.append(f'mem {ds(0x7920):#x} {rng.choice([0, 1, 0xFF, 0x80]):02x}{rng.choice([0, 1, 0xFF, 2]):02x}')
        key = rng.choice([13, 13, 27, 27, 0, 0xB1, 0xB1, 5])
        out.append(f'mem {ds(0xA976):#x} {key:02x}')
        none = rng.random() < 0.08
        script = [rng.choice([0, 0, 0, 1, 2, 3, 5, 0x8000, 0xFFFF, 0x100, 0x101]) for _ in range(61)]
        for k in range(1, 12):                                       # the eleven availability tests after the screen copy
            script[k] = rng.choice([1, 0x101]) if none else rng.choice([0, 0, 0, 0x100, 1])
        fit = 11 - sum(1 for k in range(1, 12) if script[k] & 0xFF)
        start = fit + (rng.choice([0, 1, 1, 2]) if key == 27 else 0)       # the count byte that ends the loop: equal at once, or after one or two undo keys
        order = bytes([start if not none else 0] + [rng.randrange(23) for _ in range(11)])
        blob(SS * 16 + ((parent + 12 * side - 26) & 0xFFFF), order)
    out.append('script ' + ' '.join(str(a) for a in script))
    return out


def mix_lines(routine, seed, sp):
    """T48: extra case lines for the short routines, in a stream of their own: the records `news1_world` lays out for the ones that follow the parent frame, the
    arguments (far pointers, words at their boundaries) for the others, the flags of the scripted callee (`zf`) and small scripted answers for the draws."""
    rng = random.Random(seed * 9067 + 48)
    far = MIX[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    region = lambda: rng.randrange(0x34A40, 0x37800)
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def pointer(k):
        lin = region()
        seg, off = pair(lin)
        put(k, off)
        put(k + 1, seg)
        return lin

    small = [0, 1, 2, 3, 0x100, 0x101, 0xFF, 5, 0x7FFF, 0x8000, 0xFFFE, 0xFFFF, 12]
    edge = [0, 1, 2, 0x7F, 0x80, 0xFE, 0xFF, rng.randrange(256)]
    if routine in ('0791:DE27', '0791:DE51', '0791:0481', '1771:3291', '1771:5A38', '1771:7F40', '0791:0C0B'):
        parent = news1_world(routine, rng, sp, out)
    if routine == '0791:0C0B':                                       # the game record at DS:A923: the byte +0x3F at 0, 1, 2, 4, 5, 6
        game = ds(0x8800)
        byte(game + 0x3F, rng.choice([0, 1, 2, 3, 4, 5, 6, 0xFF]))
    elif routine == '0791:0481':                                     # the parent's far pointer at -10 (offset) and -8 (segment), a column word, a glyph word at +4
        lin = region()
        seg, off = pair(lin)
        stack(parent - 10, off)
        stack(parent - 8, seg)
        stack(parent + 4, rng.choice([0, 1, 0x10, 0xFF, rng.randrange(1 << 16)]))
        put(1, rng.choice([0, 1, 40, 79, 80, 0xFFFF, rng.randrange(1 << 16)]))
    elif routine == '0791:DE27':                                     # the parent's word at -5 (1 or not); DS:0C1B
        stack(parent - 5, rng.choice([1, 1, 0, 2, 0x100, 0xFFFF]))
        out.append(f'mem {ds(0xC1B):#x} {word(rng.choice(small))}')
    elif routine == '0791:DE51':                                     # index (arg 1), mode (arg 2: 1 or not), the parent's word at +6 (a country), DS:A927 a far table
        put(1, rng.choice([0, 1, 2, 5, 20, rng.randrange(1 << 16)]))
        put(2, rng.choice([1, 1, 0, 2, 0xFFFF]))
        stack(parent + 6, rng.randrange(4))
        seg, off = pair(region())
        out.append(f'mem {ds(0xA927):#x} {word(off)}{word(seg)}')
    elif routine == '1771:3291':                                     # player index (arg 0), the byte +7 of the record, DS:0E80 / 0E81
        put(0, rng.randrange(60))
        out.append(f'mem {ds(0xE80):#x} {rng.choice([0, 1, 5, 200]):02x}{rng.choice([0, 1, 5, 200]):02x}')
        for p in range(60):
            byte(ds(0x8C00 + p * 0x14 + 7), rng.choice([0, 0, 1, 2]))
    elif routine == '1771:5A38':                                     # fixture pointer (args 0 and 1), a country index (arg 2), the fixture's byte +2, +6, the continents at +0x2C
        lin = pointer(0)
        byte(lin + 2, rng.choice([0, 1, 1, 2, 0xFF]))
        out.append(f'mem {lin + 6:#x} {word(rng.randrange(4))}')
        put(2, rng.randrange(4))
        for c in range(4):
            byte(ds(0x8900 + c * 0xBF + 0x2C), rng.choice([0, 1, 1, 2, 3]))
    elif routine == '1771:7F40':                                     # player index (arg 0), the record's +1, +2, +7, +8, the table at DS:110E and 110F
        put(0, rng.randrange(60))
        limit = rng.choice([0, 1, 20, 35, 40, 0x7F, 0xFF])
        out.append(f'mem {ds(0x110E):#x} {limit:02x}{rng.choice([limit, limit + 1, 30, 0]) & 0xFF:02x}')
        for p in range(60):
            base = ds(0x8C00 + p * 0x14)
            age = rng.choice([limit - 1, limit, limit + 1, limit + 2, 0, 0xFF, rng.randrange(256)])
            byte(base + 1, age)
            byte(base + 2, rng.choice([age - 6, age - 5, age - 4, 0, 0xFF, rng.randrange(256)]))
            byte(base + 7, rng.choice([0, 0, 1]))
            out.append(f'mem {base + 8:#x} {word(rng.choice([0, 0, 1, 0x100]))}')
    elif routine == '0791:2DCA':                                     # the position word: the bytes at the edges of 8 and 0x25 (signed)
        low = rng.choice([0, 7, 8, 9, 0xF8, 0xF7, 0xF9, 0x80, 0x7F, rng.randrange(256)])
        high = rng.choice([0, 0x24, 0x25, 0x26, 0xDB, 0xDA, 0xDC, 0x80, 0x7F, rng.randrange(256)])
        put(0, high << 8 | low)
    elif routine == '0791:2CC5':                                     # off, seg: the words at +0 and +7 equal or not
        lin = pointer(0)
        value = rng.randrange(1 << 16)
        out.append(f'mem {lin:#x} {word(value)}')
        out.append(f'mem {lin + 7:#x} {word(value if rng.random() < 0.5 else rng.choice([value + 1, value ^ 0x8000, 0, rng.randrange(1 << 16)]))}')
    elif routine == '1771:4925':                                     # the far pointer (args 0 and 1) to a byte that is raised and lowered
        lin = pointer(0)
        byte(lin, rng.choice([0, 1, 0xFE, 0xFF, rng.randrange(256)]))
    elif routine == '214B:1765':                                     # the source pointer (args 0 and 1) and the flag byte (arg 2)
        pointer(0)
        put(2, rng.choice([0, 1, 2, 0xFF, 0x100, 0x101, rng.randrange(1 << 16)]))
    elif routine == '0791:A699':                                     # DS:0C1F chooses the source
        out.append(f'mem {ds(0xC1F):#x} {rng.choice([0, 0, 1, 2, 0xFF]):02x}')
        pointer(0)
    elif routine == '0791:B15F':                                     # the record's byte +2 (the kind), ZF after 08DF, DS:9B3C and 9B3D
        lin = pointer(0)
        byte(lin + 2, rng.choice(edge))
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(2)))
        a = rng.choice(edge)
        out.append(f'mem {ds(0x9B3C):#x} {a:02x}{rng.choice([a, a, a ^ 1, rng.randrange(256)]) & 0xFF:02x}')
    elif routine == '1771:3AE2':                                     # the flag (arg 1), DS:0C1E
        put(1, rng.choice([0, 1, 0x100, 0xFF, 0x101, rng.randrange(1 << 16)]))
        out.append(f'mem {ds(0xC1E):#x} {rng.choice([0, 1, 1, 2]):02x}')
    elif routine == '1771:5C60':                                     # the far record (args 0 and 1): two signed bytes
        lin = pointer(0)
        byte(lin, rng.choice(edge))
        byte(lin + 1, rng.choice(edge))
    elif routine == '0791:006C':                                     # row (arg 1), the far record (args 2 and 3): two words, their sum zero, one, wrapping; DS:832E / 832F
        put(1, rng.choice([0, 1, 5, 24, rng.randrange(1 << 16)]))
        lin = pointer(2)
        a, b = rng.choice([(0, 0), (1, 0), (0, 1), (5, 7), (0x8000, 0x8000), (0xFFFF, 1), (100, 300), (rng.randrange(1 << 16), rng.randrange(1 << 16))])
        out.append(f'mem {lin:#x} {word(b)}{word(a)}')
        out.append(f'mem {ds(0x832E):#x} {rng.choice(edge):02x}{rng.choice(edge):02x}')
    elif routine == '0791:A3B6':                                     # the far pointer (args 0 and 1)
        pointer(0)
    elif routine == '1771:56E4':
        put(0, rng.choice([0, 1, 2, 7, 0x7FF, 0x800, 0xFFFF, rng.randrange(1 << 16)]))
    elif routine == '1771:0000':                                     # DS:0C38 the count and the table behind it
        out.append(f'mem {ds(0xC38):#x} {rng.choice([0, 1, 2, 5, 0xFF]):02x}' + ''.join(f'{rng.choice([0, 1, 2, 9, 0xFF]):02x}' for _ in range(8)))
    # the scripted callee: small answers (the draws 3 and the index of 214B:06B1), the flags for a membership test
    answers = [rng.choice(small[:8]) for _ in range(16)]
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def news1_world(routine, rng, sp, out):
    """The records the news routines follow, small and valid, at DS offsets 0x8800 to 0x9800 (the generic fill's data region, above the
    restart routines' steered bytes); the parent frame on the stack above SP."""
    ds = lambda off: DS_LINEAR + off
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    GAME, COUNTRIES, PLAYERS, NAMES1, NAMES2, TABLE, FIXTURES = 0x8800, 0x8900, 0x8C00, 0x9200, 0x9500, 0x9600, 0x9700
    pointer = lambda at, off: out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')
    for at, off in ((0xA923, GAME), (0xA917, COUNTRIES), (0xA91B, PLAYERS), (0x9B6C, NAMES1), (0x9B68, NAMES2), (0xA91F, TABLE)):
        pointer(at, off)
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    out.append(f'mem {ds(GAME + 0x38):#x} {word(rng.choice([0, 1, 2, 2, 3, 0x100, 0xFFFF]))}')
    for k in range(1, 6):                                                    # the game table byte of a team (0x80 + k - 1), +1
        byte(ds(GAME + k), rng.choice([0, 0, 0, 1, 2]))
    for c in range(4):                                                       # the country records: twenty squad words, the team byte, +2, the flag at +0xBE
        base = ds(COUNTRIES + c * 0xBF)
        out.append(f'mem {base:#x} ' + ''.join(word(rng.randrange(60)) for _ in range(20)))
        byte(base + 0x2E, rng.choice([0x80, 0x81, 0x82, 0x83, 0x80, 0x81, 0x7F, 0xFF, rng.randrange(256)]))
        byte(base + 2, rng.choice([0, 1, 0x7F, 0x80, 0xFF]))
        byte(base + 0xBE, rng.choice([0, 0, 0, 1, 0xFF]))
    for p in range(60):                                                      # the player records: byte +0x10 is the bit-test argument
        byte(ds(PLAYERS + p * 0x14 + 0x10), rng.choice([0, 1, 2, 3, 7, 8, 0x7F, 0x80, 0xFF, rng.randrange(256)]))
    for k in range(0, 0x40):                                                 # the table at DS:A91F (three bytes a team)
        byte(ds(TABLE + k), rng.choice([0, 1, 2, 0x7F, 0x80, 0xFF]))
    for k in range(4):                                                       # the fixtures: country words at +4 and +6, the byte +2
        base = ds(FIXTURES + k * 0x10)
        out.append(f'mem {base + 4:#x} {word(rng.randrange(4))}{word(rng.randrange(4))}')
        byte(base + 2, rng.choice([0, 1, 1, 2, 0xFF]))
    for k in range(0x7B7E, 0x7B90):                                          # the tallies by side (10 bytes a side)
        byte(ds(k), rng.choice([0, 1, 2, 3, 5, 9, 10, 11, 0x7F, 0x80, 0xFF]))
    stack = lambda off, v: out.append(f'mem {SS * 16 + (off & 0xFFFF):#x} {word(v)}')
    fixture = ds(FIXTURES + rng.randrange(4) * 0x10)
    parent = (sp + 0x10 + 2 * rng.randrange(0x100)) & 0xFFFF
    stack(sp + 2, parent)                                                    # [bp + 4]
    byte(SS * 16 + ((parent - 1) & 0xFFFF), rng.choice([0, 1, 0, 1, 2, 0xFF, 0x80]))   # the side
    stack(parent - 6, rng.randrange(1, 21))                                  # the slot word
    stack(parent + 4, fixture & 0xF)
    stack(parent + 6, fixture >> 4)
    stack(parent + 8, rng.randrange(4))                                      # the country index
    if routine == '000E:4865':                                               # the chain of three frames: parent -> [parent + 4] -> [that + 4], then the side byte
        second = (parent + 0x40) & 0xFFFF
        third = (parent + 0x80) & 0xFFFF
        stack(parent + 4, second)
        stack(second + 4, third)
        side = rng.choice([0, 1, 0, 1, 2, 0xFF])
        byte(SS * 16 + ((third - 1) & 0xFFFF), side)
        for off, limit in ((0x7B84, 10), (0x7B86, 1), (0x7B85, 2)):         # the boundary of each limit, for the side the chain names
            byte(ds(((side if side < 128 else side - 256) * 10 + off) & 0xFFFF), rng.choice([limit - 1, limit, limit, limit + 1, 0, 0xFF, 0x80]))
    return parent


def shoot_lines(routine, seed, sp):
    """T57: extra case lines for the restart set-up and the shoot-out, in a stream of their own: the record, the player's limit and the zone bytes of 2F28, the ball
    slot and the sides' bases of 2A15, the restart kind and ball point of 6BF1, the parent frame and order of A006, the far pointers of A841 and the goal counts of
    A10A; scripts whose positions follow each path. A006's and A10A's loops end only when the callee changes memory: the `bump` directive, or a `stop`."""
    rng = random.Random(seed * 13063 + 57)
    far = SHOOT[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100, 0xFFF])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def players():
        data = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        for p in range(60):
            data[p * 0x14 + 6] = rng.choice([0, 1, 2, 5, 10, 0x10, 0x11, 0x30, 0x74, 0xFF])
        blob(ds(0x8C00), data)
        link(0xA91B, 0x8C00)
        return data

    answers = [rng.choice([0, 0, 1, 1, 2, 5, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(32)]
    if routine == '0791:2F28':
        data = players()
        who = rng.randrange(60)
        lin = rng.choice([ds(0x80E8 + 0x16 * rng.randrange(23)), rng.randrange(0x34A40, 0x37000)])
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
        threshold = data[who * 0x14 + 6] + 0xC
        ay = rng.choice([threshold - 1, threshold, threshold + 1, 0x1B, 0x1C, 0x1D, 0x1E, 0x7F, 0x80, rng.randrange(129)]) & 0xFF
        limits = [rng.choice([0, 1, 10, 20, 0x30, 0x7F, 0x80, 0xFF]) for _ in range(2)]
        ax = rng.choice([limits[0], limits[1], limits[0] + 1, limits[1] + 1, limits[1] - 1, 0, 0x80, rng.randrange(129)]) & 0xFF
        record = bytearray(rng.randrange(256) for _ in range(0x16))
        record[0] = rng.choice([ax, -ax & 0xFF])
        record[1] = rng.choice([ay, -ay & 0xFF])
        record[6] = rng.choice([1, 2, 11, 12, 13, 22])
        record[0xD:0xF] = who.to_bytes(2, 'little')
        blob(lin, record)
        blob(ds(0x776), limits)
        byte(ds(0x8319), rng.choice([0, 0, 1, 1, 0xFF, 2]))
        out.append(f'mem {ds(0x831B):#x} {word(rng.choice([0, 1, 0x100, 0x8000, 0xFFFF]))}')
        blob(ds(0x7920), [rng.choice([1, 0xFF, 1, 0xFF, 0, 2]), rng.choice([1, 0xFF, 1, 0xFF, 0, 2])])
    elif routine == '0791:2A15':
        slot = rng.choice([0, 1, 2, 9, 10, 11, 11, 12, 13, 20, 21, 22, 22, 23, rng.randrange(256)])
        byte(ds(0x830B), slot)
        blob(ds(0x668), rng.choice([[0, 11], [0, 11], [0, 11], [11, 0], [rng.randrange(256), rng.randrange(256)]]))
        n = rng.choice([0, 1, 1, 2, 3, 5, 12, 26])
        answers = [rng.choice([1, 2, 0xFF, 0x80, 0x101]) for _ in range(n)] + [rng.choice([0, 0x100, 0xFF00])] + answers[n + 1:]
    elif routine == '0791:6BF1':
        kind = rng.choice([0, 1, 5, 6, 7, 7, 7, 8, 8, 8, 9, 9, 9, 0xA, 0xA, 0xA, 0xB, 0xB, 0xC, 0xFF, rng.randrange(256)])
        slot = rng.choice([1, 2, 11, 12, 13, 22, 0, rng.randrange(23), rng.randrange(256)])
        put(0, rng.choice([0, 0x100, 0xAB00]) | kind)
        put(1, rng.choice([0, 0x100, 0xCD00]) | slot)
        blob(ds(0x82F6), [rng.choice([0, 1, 0x20, 0x7F, 0x80, 0xFF, rng.randrange(256)]), rng.choice([0, 1, 0x20, 0x7F, 0x80, 0xFF, rng.randrange(256)])])
        blob(ds(0x7920), [rng.choice([1, 0xFF, 2, 0, 0x80]), rng.choice([1, 0xFF, 2, 0, 0x7F])])
        out.append(f'mem {ds(0x80E8 + 0x16 * slot):#x} {word(rng.randrange(1 << 16))}')
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(6)))
        answers = [rng.choice([0, 1, 2, 5, 12, 0x7F, 0x80, 0xF0, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF, rng.randrange(1 << 16)]) for _ in range(32)]
    elif routine == '0791:A006':
        parent = (sp + 0x80 + 2 * rng.randrange(0x60)) & 0xFFFF
        put(0, parent)
        side = rng.choice([0, 0, 1, 1, 1, 0xFF, 2])
        byte(SS * 16 + ((parent - 31) & 0xFFFF), side)
        blob(SS * 16 + ((parent - 30) & 0xFFFF), [rng.choice([1, 2, 5, 11, rng.randrange(1, 12), 0, 12]) for _ in range(2)])
        blob(SS * 16 + ((parent - 26) & 0xFFFF), [rng.randrange(23) for _ in range(24)])
        out.append(f'mem {ds(0x831D):#x} {word(rng.choice([0, 1, 5, 0x100, 0xFFFF, rng.randrange(1 << 16)]))}')
        blob(ds(0x832E), [rng.randrange(256), rng.randrange(256)])
        out.append(f'mem {ds(0x8300):#x} {word(rng.choice([0] * 14 + [1, 0x100]))}')
        unfit = rng.choice([0, 0, 1, 2, 4])                             # the kickers found unavailable before one is fit (the 2956 answers, at odd positions from 3)
        answers = [rng.randrange(1 << 16) for _ in range(32)]
        for k in range(14):
            answers[3 + 2 * k] = rng.choice([1, 0x101, 0xFF]) if k < unfit else rng.choice([0, 0x100])
        if rng.random() < 0.6:
            out.append(f'bump {ds(0x8324):#x}')
        else:
            out.append(f'stop {rng.choice([1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 20, 40])}')
    elif routine == '0791:A841':
        blob(ds(0x832E), [rng.randrange(256), rng.randrange(256)])
        blob(ds(0x8CC), [rng.randrange(256), rng.randrange(256)])
        out.append(f'mem {ds(0x9B34):#x} {word(rng.choice([0, 1, 2, 3, 0x1000, rng.randrange(1 << 16)]))}{word(rng.choice([0, 1, 2, 3, 0xFFFF, rng.randrange(1 << 16)]))}')
        link(0x7C2A, 0x8800)
        byte(ds(0x8802), rng.choice([0, 1, 2, 3, 0x80, 0xFF]))
        for at in (0x9B68, 0xA96E, 0x7C1E):
            out.append(f'mem {ds(at):#x} {word(rng.randrange(1 << 16))}{word(rng.randrange(0x3000, 0x3800))}')
        for k in (0, 1):                                                 # the colour and column by side differ, the two templates' pointers too
            byte(ds(0x8CC + k), rng.choice([1, 20 + k, 40 * k, 0xFF - k]))
    else:                                                                # 0791:A10A
        link(0xA923, 0x8800)
        byte(ds(0x883F), rng.choice([0, 1, 2, 5, 0xFF, rng.randrange(256)]))
        managed = rng.choice([0, 0, 1, 0xFF])
        byte(ds(0x80FD), managed)
        out.append(f'mem {ds(0x9B34):#x} {word(rng.choice([0, 1, 2, 3]))}{word(rng.choice([0, 1, 2, 3, 0x9000]))}')
        byte(ds(0x831A), rng.choice([0, 0, 1, 1, 1, 2]))
        out.append(f'mem {ds(0x831D):#x} {word(rng.choice([0, 7, 0xFFFF]))}')
        byte(ds(0x9A3F), rng.randrange(256))
        for at in (0x7C1E, 0x7C16):
            out.append(f'mem {ds(at):#x} {word(rng.randrange(1 << 16))}{word(rng.randrange(0x3000, 0x3800))}')
        other = rng.choice([30, 40, 0x90])
        if rng.random() < 0.65:                                          # one side scores after every call: start behind by the calls made before the first kick
            before = 10 + (1 if managed else 0)
            grown = other - before + rng.choice([-9, -6, -5, -5, -5, -4, -3, -2, -1, 0, 0, 1, 2, 4, 5, 6, 8])
            which = rng.choice([0, 1])
            blob(ds(0x9B3C), [grown, other] if which == 0 else [other, grown])
            out.append(f'bump {ds(0x9B3C + which):#x}')
        else:                                                            # no score changes: level or one apart, through the kicks into sudden death, cut by a stop
            blob(ds(0x9B3C), [other, other] if rng.random() < 0.7 else [other + rng.choice([-1, 1]), other])
            out.append(f'stop {rng.choice([10, 11, 12, 13, 14, 16, 20, 21, 22, 23, 26, 30, 36, 44])}')
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def unpack_lines(routine, seed, sp):
    """T58: extra case lines for the screen unpackers, in a stream of their own: a made-up packed screen (header word, rows, columns, then cells, attribute
    changes and runs that fill each row exactly, so the decoder ends), the pointers to it and to the buffer, and the row of 05F0. A run that passed the end
    of its row would make the decoder wrap its segment, so none does; the source segment is filled with random bytes behind the stream, so that a decoder
    that reads past the stream (a mutant of the gate) comes round to its row's end and stops instead of reading zeroes for ever."""
    rng = random.Random(seed * 13591 + 58)
    first = (sp + 4) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def shape():
        rows = rng.choice([1, 1, 2, 2, 3, 5, 9])
        cols = rng.choice([1, 2, 3, 7, 10, 40, 80, 80, 128, 255])
        if rng.random() < 0.06:
            rows, cols = rng.choice([(0, 0), (1, 0), (3, 0), (255, 0)])      # no column: no byte read, no cell written; 0 rows count down from 0xFFFF
        return rows, cols

    def stream(rows, cols):
        data = bytearray()
        attribute = lambda: rng.choice([0, 1, 7, 0x1F, 0x70, 0xFE, 0xFF, rng.randrange(256)])
        for _ in range(rows if cols else 0):
            left = cols
            while left:
                k = rng.random()
                if k < 0.15:
                    data += bytes([0xFF, attribute()])              # an attribute change, then a character follows
                    continue
                if k < 0.45:
                    n = rng.choice([0, 1, 2, left, left, rng.randrange(left + 1)])
                    n = min(n, left, 255)
                    data += bytes([0, n])
                    left -= n
                else:
                    data.append(rng.choice([1, 0x20, 0x41, 0x80, 0xFE, rng.randrange(1, 255)]))
                    left -= 1
        return bytes(data)

    def pointer_to(off):
        """A far pointer (offset, segment) into a free 64 KiB window from 0x40000; `off` steers where the writes start, near the top of the segment too."""
        return off & 0xFFFF, rng.choice([0x4000, 0x4000, 0x4001, 0x4100])

    def start():
        return rng.choice([0, 2, 0x140, 0x1000, 0xF000, 0xFF00, 0xFFF0, 0xFFFE, rng.randrange(0x10000) & ~1])

    def header():
        return rng.choice([1, 2, 81, 161, 0, rng.randrange(1, 2001), 0x8000])

    def behind(lin):                                                  # the whole segment from `lin`, before the stream is laid in it
        out.append(f'fill {lin:#x} 0x10000 {rng.randrange(1, 1 << 30)} full')

    def record(lin, rows, cols):
        blob(lin, header().to_bytes(2, 'little') + bytes([rows, cols]) + stream(rows, cols))

    if routine in ('214B:0147', '214B:0329'):
        rows, cols = shape()
        if rng.random() < 0.12:                                       # a source near the top of its segment: SI wraps
            sseg, soff = 0x7800, rng.choice([0xFFF9, 0xFFFB, 0xFFFD, 0xFF00])
            behind(sseg * 16)
            data = header().to_bytes(2, 'little') + bytes([rows, cols]) + stream(rows, cols)
            over = 0x10000 - soff
            blob(sseg * 16 + soff, data[:over])
            if len(data) > over:
                blob(sseg * 16, data[over:])
        else:
            lin = rng.randrange(0x60000, 0x68000)
            j = rng.choice([0, 0, 1, 7, 0x100])
            sseg, soff = (lin >> 4) - j, (lin & 0xF) + 16 * j
            behind(sseg * 16)
            record(lin, rows, cols)
        doff, dseg = pointer_to(start())
        if routine == '214B:0147':
            for k, v in enumerate((soff, sseg, doff, dseg)):
                put(k, v)
        else:
            cell = rng.randrange(0x58000, 0x5F000)
            j = rng.choice([0, 0, 1, 9])
            vseg, voff = (cell >> 4) - j, (cell & 0xF) + 16 * j
            out.append(f'mem {cell:#x} {word(doff)}{word(dseg)}')
            for k, v in enumerate((voff, vseg, soff, sseg)):
                put(k, v)
    else:
        doff, dseg = pointer_to(start())
        out.append(f'mem {ds(0xA96E):#x} {word(doff)}{word(dseg)}')
        rows, cols = shape()
        behind(ds(0))                                                 # the pointer above and the stream below are laid over it
        if routine == '214B:05DB':
            record(ds(0x796A), rows, cols)
        else:
            put(0, rng.choice([1, 2, 6, 6, 25, 26, 0, 0x400, 0x667, 0x8000, 0xFFFF]))
            blob(ds(0x79A6), bytes([rows, cols]) + stream(rows, cols))      # the header word at DS:79A4 is the routine's own
    return out


def prompt_lines(routine, seed, sp):
    """T59: extra case lines for the captain and taker prompt, in a stream of their own: the side and kind, the squads with the current choice in or out of the
    eleven, the screen pointers, answers that take each test both ways, and pokes: the key the key routine leaves in DS:A976, and the cursor the list routine
    leaves in the frame's word at BP - 5."""
    rng = random.Random(seed * 14321 + 59)
    first = (sp + 2) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    kind = rng.choice([1, 1, 1, 0, 2, 2, 3, 4])
    side = rng.choice([0, 0, 1, 1, 1, 0xFF])
    put(0, rng.choice([0, 0x100, 0xAB00]) | kind)
    put(1, rng.choice([0, 0x100, 0xCD00]) | side)
    signed = side - 256 if side & 0x80 else side
    countries = [rng.randrange(4), rng.randrange(4)]
    squads = [[rng.randrange(1, 60) for _ in range(20)] for _ in range(4)]
    data = bytearray()
    for squad in squads:
        data += b''.join(v.to_bytes(2, 'little') for v in squad) + bytes(rng.randrange(256) for _ in range(0xBF - 40))
    blob(ds(0x8900), data)
    link(0xA917, 0x8900)
    out.append(f'mem {ds(0x9B34):#x} {word(countries[0])}{word(countries[1])}')
    where = rng.choice(['first', 'last', 'middle', 'middle', 'twice', 'absent', 'bench', 'zero'])
    squad = squads[countries[signed] if signed in (0, 1) else 0]
    at = {'first': 0, 'last': 10, 'middle': rng.randrange(1, 10), 'twice': rng.randrange(0, 5), 'bench': rng.randrange(11, 20)}.get(where)
    current = squad[at] if at is not None else (0 if where == 'zero' else rng.randrange(60, 200))
    if where == 'twice':
        lin = ds(0x8900) + (countries[signed] if signed in (0, 1) else 0) * 0xBF + 2 * rng.randrange(6, 11)
        blob(lin, current.to_bytes(2, 'little'))
    slot = (0x9976 + 10 * signed + 2 * kind) & 0xFFFF
    out.append(f'mem {ds(slot):#x} {word(current)}')
    blob(ds(0x764), [rng.randrange(256) for _ in range(8)])
    for at_ in (0xA96A, 0xA972, 0xA96E):
        out.append(f'mem {ds(at_):#x} {word(rng.randrange(1 << 16))}{word(rng.randrange(0x3000, 0x3800))}')
    keys = lambda: [rng.choice([13, 13, 27, 32, 32, 32, 0, 0x43, 0x63, 5, 0xB1]) for _ in range(rng.choice([1, 2, 3, 5, 7]))]
    out.append(f'poke 0791:CEDE {ds(0xA976):#x} ' + ' '.join(str(k) for k in keys()))
    out.append(f'poke 0791:CEED {ds(0xA976):#x} ' + ' '.join(str(k) for k in keys()))
    bp = (sp - 2) & 0xFFFF
    out.append(f'poke 0791:CFE9 {SS * 16 + ((bp - 5) & 0xFFFF):#x} ' + ' '.join(str(rng.choice([1, 2, 11, rng.randrange(1, 12)])) for _ in range(3)))
    answers = [rng.choice([0, 0, 0, 1, 1, 0x43, 0x43, 11, 12, 0x100, 0x101, 0xFF00, 0xFFFF]) for _ in range(64)]
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def stop_lines(routine, seed, sp):
    """T60: extra case lines for the dead-ball and stoppage routines, in a stream of their own: the arguments, the tables and records each reads, pointers to
    buffers above the data segment, scripts whose positions follow each path, and for the walk-off the kit's key answers and the flag that ends its loop."""
    rng = random.Random(seed * 14951 + 60)
    far = STOP[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    signed = lambda: rng.choice([0, 1, 2, 0x20, 0x7F, 0x80, 0xFF, rng.randrange(256)])
    high = lambda: rng.choice([0, 0x100, 0xAB00])

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def squads():
        data = bytearray()
        for _ in range(4):
            data += b''.join(rng.randrange(60).to_bytes(2, 'little') for _ in range(20)) + bytes(rng.randrange(256) for _ in range(0xBF - 40))
        blob(ds(0x8900), data)
        link(0xA917, 0x8900)
        out.append(f'mem {ds(0x9B34):#x} {word(rng.randrange(4))}{word(rng.randrange(4))}')

    def game(at=0x8800):
        link(0xA923, at)
        byte(ds(at + 0x3F), rng.choice([0, 0, 1, 1, 2, 5, 0xFF]))

    answers = [rng.choice([0, 0, 1, 1, 2, 5, 11, 12, 13, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(64)]
    if routine == '0791:6D4E':
        put(0, high() | rng.randrange(256))
        put(1, rng.choice([0, 1, 2, 3, 4, 0x100, 0x102]))
        put(2, high() | rng.choice([0, 0, 1, 1, 0xFF]))
        squads()
        blob(ds(0x764), [rng.randrange(256) for _ in range(8)])
        blob(ds(0x668), [rng.choice([0, 1, 11]), rng.choice([11, 12, 0xFF])])
        blob(ds(0x8311), [rng.randrange(23), rng.randrange(23)])
        answers[2 if rng.random() < 0.5 else 1] = answers[2]
    elif routine == '0791:6755':
        blob(ds(0x82F6), [rng.choice([0, 0, 1, 0x80, rng.randrange(256)]), signed()])
        blob(ds(0x7920), [rng.choice([1, 0xFF, 1, 2, 0]), rng.choice([1, 0xFF, 1, 2, 0])])
        byte(ds(0x830E), rng.choice([0, 0, 1, 12, 0xFF]))
        answers[1] = rng.choice([0, 1, 0x100, 0xFF00, 0x101, 0xFF])
    elif routine == '0791:82EB':
        byte(ds(0x830E), rng.choice([0, 1, 10, 11, 12, 13, 22, rng.randrange(256)]))
        out.append(f'mem {ds(0x8317):#x} {word(rng.randrange(1 << 16))}')
        blob(ds(0x7920), [rng.choice([1, 0xFF, 2, 0]), rng.choice([1, 0xFF, 2, 0])])
        answers[1] = rng.choice([0, 1, 0x7F, 0x80, 0xFF, 0x100, 0x180])
        if rng.random() < 0.3:                                       # the line's call rewrites DS:830E: what is read after it is DS:830C, not this
            out.append(f'poke 0791:82FF {ds(0x830E):#x} {rng.randrange(256)}')
    elif routine == '0791:7E60':
        put(0, high() | rng.choice([0, 1, 1, 0xFF]))
        game()
        blob(ds(0x830B), [rng.randrange(23), rng.randrange(23)])
    elif routine == '0791:9119':
        lin = rng.randrange(0x34A40, 0x36000)
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
        put(2, high() | rng.choice([0, 0, 0, 1, 0xFF]))
        row, col = rng.randrange(25), rng.randrange(80)
        ball = rng.choice([0, 1, 2, 0x10, 0x7F, 0x80, 0xFF, 0xE0, rng.randrange(256)])
        blob(ds(0x82F6), [signed(), ball])
        blob(ds(0x7920), [0xFF, 1] if rng.random() < 0.8 else [rng.randrange(256), rng.randrange(256)])
        drawn = rng.choice([0, 1, 3, 4, 7, 8, 0x1E, 0x1F, 0x20, 0x7F, 0x80, 0xFB, 0xFC, 0xFF, col, col, rng.randrange(256)])
        near = lambda v: rng.choice([v, v, v + 1, v - 1, rng.randrange(256)]) & 0xFF
        s = drawn - 256 if drawn & 0x80 else drawn
        ahead = (abs(s) // 4 * (1 if s >= 0 else -1) + 1) & 0xFF
        record = [row, col if rng.random() < 0.7 else near(drawn), near(ahead), near(drawn), rng.randrange(256), rng.randrange(256), near(row), near(col)]
        if rng.random() < 0.25:
            record[0] = ahead                                       # already on the line: no step in x
        blob(lin, record)
        for at, base in ((0x7C16, 0x40000), (0x7C1E, 0x44000)):
            out.append(f'mem {ds(at):#x} {word(rng.choice([0, 2, 0x100, 0xFF00]))}{word(base >> 4)}')
        out.append(f'fill {0x44000:#x} 0x2000 {rng.randrange(1, 1 << 30)} full')
        answers[1] = drawn | rng.choice([0, 0x100])                  # 0D1C / 0D56: the target line
        answers[0] = rng.choice([1, 2])                              # 06B1(2)
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(7)))
    elif routine == '0791:7881':
        slot = rng.choice([1, 2, 11, 12, 22, 0, rng.randrange(23)])
        put(0, slot)
        goal = rng.randrange(1 << 16)
        there = rng.random() < 0.15
        out.append(f'mem {ds(0x640):#x} {word(goal)}{word(rng.randrange(1 << 16))}')
        out.append(f'mem {ds(0x80E8 + 0x16 * slot):#x} {word(goal if there else goal ^ rng.choice([1, 0x100, 0x8000]))}')
        byte(ds(0x8325), rng.randrange(256))
        byte(ds(0x9B41), rng.randrange(256))
        byte(ds(0x9A3E), rng.choice([0, 0, 0, 0, 1, 0xFF]))
        game()
        out.append('polls ' + ' '.join(str(rng.choice([0, 0, 0, 1])) for _ in range(rng.choice([3, 5, 9]))))
        out.append('kitkeys ' + ' '.join(str(rng.choice([13, 27, 32, 0x41, 0xB1])) for _ in range(3)))
        answers = [rng.choice([0, 0x100, 1, 1, 2, 0xFF]) for _ in range(61)]
        if rng.random() < 0.3:                                       # the quick flag set during the pictures: the loop ends without the arrival test
            out.append(f'poke 0791:7940 {ds(0x9A3E):#x} ' + ' '.join(['0'] * rng.choice([5, 20, 21, 30]) + [str(rng.choice([1, 1, 2, 0xFF]))] * 40))
    elif routine == '0791:7A43':
        side = rng.choice([0, 0, 1, 1, 0xFF])
        put(0, high() | side)
        squads()
        s = side - 256 if side & 0x80 else side
        for k, v in enumerate((rng.choice([0, 1, 2, 3, 0x80, rng.randrange(256)]), rng.choice([0, 0, 1, 2, 3]))):
            byte(ds((0x7B86 + 10 * s + k) & 0xFFFF), v)
        unavailable = rng.choice([0, 7, 8, 9, 10, 20, rng.randrange(21)])      # 20 - unavailable are available: the bound is 11
        bad = [rng.choice([1, 0x101, 0xFF]) for _ in range(unavailable)] + [rng.choice([0, 0x100]) for _ in range(20 - unavailable)]
        rng.shuffle(bad)
        answers[1:21] = bad
        answers[0] = rng.choice([0, 0, 1, 0x100, 0xFF])
    else:                                                            # 0791:7CC5
        lin = rng.randrange(0x34A40, 0x36000)
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
        put(2, high() | rng.choice([0, 1, 1, 0xFF]))
        put(3, rng.choice([0, 1, 5, 0xFFFF, 0xFFF0, 0x7F, 0x100, 0x7FFF, 0x8000, rng.randrange(1 << 16)]))
        who = rng.randrange(60)
        out.append(f'mem {lin + 0xD:#x} {word(who)}')
        byte(lin + 6, rng.choice([1, 2, 11, 12, 13, 22]))
        players = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        players[who * 0x14 + 0xC] = rng.choice([0, 1, 0x1F, 0x20, 0x21, 0x7F, 0x80, 0xFF, rng.randrange(256)])
        blob(ds(0x8C00), players)
        link(0xA91B, 0x8C00)
        out.append(f'poke 0791:7D03 {SS * 16 + ((sp + 2 + 0xC - 2) & 0xFFFF):#x} ' + ' '.join(str(rng.choice([1, 0x20, 0x21, 0x80, 0xFF, rng.randrange(256)])) for _ in range(2)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def kick_lines(routine, seed, sp):
    """T61: extra case lines for the shooting and passing routines, in a stream of their own: the player's record and the ball, the offsets from the ball that
    take each arm of the launch's direction, the event tables, the candidates of a cross, the divisor table of the long kick (never zero), the flags of
    the set tests and the scripted answers."""
    rng = random.Random(seed * 15331 + 61)
    far = KICK[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    high = lambda: rng.choice([0, 0x100, 0xAB00])

    def link(at, off):
        out.append(f'mem {ds(at):#x} {word(ds(off) & 0xF)}{word(ds(off) >> 4)}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    ball = [rng.choice([0, 1, 10, 0x20, 0x7F, 0x80, 0xF0, 0xFF, rng.randrange(256)]) for _ in range(2)]

    def record(slot_byte=None):
        """The player's record, pointed to by the first two argument words."""
        lin = rng.choice([ds(0x80E8 + 0x16 * rng.randrange(23)), rng.randrange(0x34A40, 0x36000)])
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[0] = rng.choice([0, 1, 0x20, 0x7F, 0x80, 0xE0, 0xFF])
        data[1] = rng.choice([0, 1, 0x20, 0x7F, 0x80, 0xE0, 0xFF])
        data[6] = rng.choice([1, 2, 11, 12, 13, 22]) if slot_byte is None else slot_byte
        data[0x11] = rng.choice([0, 1, 2, 5, 0x80, 0xFF])
        blob(lin, data)
        return data

    blob(ds(0x82F6), ball)
    blob(ds(0x7920), [0xFF, 1] if rng.random() < 0.8 else [rng.randrange(256), rng.randrange(256)])
    answers = [rng.choice([0, 0, 1, 1, 2, 5, 12, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(64)]
    zf = [rng.randrange(2) for _ in range(rng.choice([3, 4, 5, 7]))]
    if routine == '0791:34C1':
        data = record()
        dx = rng.choice([0, 0, 1, -1, 2, -2, 3, 5, -5, 9, 10, 20, -20, 21, 40, -64, 127, -128])
        dy = rng.choice([0, 0, 1, -1, 2, -2, 3, 5, -5, abs(dx) // 2, -(abs(dx) // 2), abs(dx) // 2 - 1, dx, -dx, 20, -20, 127, -128])
        put(2, high() * 0 | rng.choice([0, 1, 2, 3, 4, 5, 6, 6, 6, 6, 7, 8, 8, 9, 10, 12, 0x106]))
        put(3, ((ball[1] + dy) & 0xFF) << 8 | ((ball[0] + dx) & 0xFF))
        blob(ds(0x779), [rng.randrange(8) for _ in range(16)])
        byte(ds(0x830C), rng.choice([0, data[6], data[6], 5, rng.randrange(23)]))
        byte(ds(0x8323), rng.choice([0, 0, 0, 1]))
        out.append(f'mem {ds(0x8300):#x} {word(rng.choice([0, 1, 2, 20, 0x100]))}')
        answers = [rng.choice([0, 0, 1, 1, 2, 4, 5, 13, 20, 21, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0xFFFF]) for _ in range(64)]
        if rng.random() < 0.4:                                         # the miscue: neither set holds the event, the test and the keeper answer no
            put(2, rng.choice([0, 1, 2, 3, 4, 5, 9, 10, 12]))
            zf = [1]
            byte(ds(0x830C), (data[6] + rng.choice([1, 3])) & 0xFF)
            byte(ds(0x8323), rng.choice([0, 0, 0, 0, 1, 2, 0xFF]))
            answers = [rng.choice([0, 0, 0, 0x100, 0x100, 1, 2, 5]) for _ in range(64)]
            if rng.random() < 0.5:                                     # mostly sideways with height: the velocity up is one step, and dropped
                dx = rng.choice([5, -5, 9, 20, -20, 40])
                dy = rng.choice([1, -1]) * rng.randrange(abs(dx) // 2, abs(dx))
                put(3, ((ball[1] + dy) & 0xFF) << 8 | ((ball[0] + dx) & 0xFF))
                blob(ds(0x7920), [0xFF, 1])
            if rng.random() < 0.2:                                     # a direction of 0: the straight miscue's "y positive or not" is of a zero
                blob(ds(0x7920), [rng.choice([0, 0xFF]), rng.choice([0, 1])])
    elif routine == '0791:3B15':
        record()
        blob(ds(0x78A), [rng.randrange(256), rng.randrange(256)])
    elif routine == '0791:3B9E':
        record()
        slot = rng.choice([0, 1, 2, 11, 12, 22, rng.randrange(23)])
        put(2, high() | slot)
        out.append(f'mem {ds(0x80E8 + 0x16 * slot):#x} {word(rng.randrange(1 << 16))}')
        blob(ds(0x78C), [rng.randrange(256), rng.randrange(256)])
    elif routine == '0791:3C3F':
        data = record()
        put(2, rng.choice([1, 1, 2, 2, 3, 4, 4, 5, 0x102]))
        put(3, high() | rng.randrange(256))
        byte(ds(0x8324), rng.choice([0, 0, 0, 1, 0xFF]))
        byte(ds(0x8326), rng.choice([0, 0, 1, 0xFF]))
        blob(ds(0x78E), [rng.randrange(256), rng.randrange(256)])
        out.append(f'mem {ds(0x646):#x} {word(rng.randrange(1 << 16))}')
        for side in range(2):
            byte(ds(0x7B81 + 10 * side), rng.choice([0, 1, 0x7F, 0xFF]))
        for k in (0, 1, 2, 3, 4, 5, 6, 7):                             # a test passes in some cases at each of the three tries
            answers[k] = rng.choice([0, 0, 0x100, 1, 2])
    elif routine == '0791:3D38':
        skip = rng.choice([0, 2, 3, 5, 9, 10, 11, 13, 14, 22])
        put(0, skip)
        out_at = rng.randrange(0x36800, 0x37000)
        seg, off = pair(out_at)
        put(1, off)
        put(2, seg)
        bases = rng.choice([[0, 11], [0, 11], [11, 0], [0, 0], [0, 9]])      # [0, 9] with two answers: the range is the one slot 11
        blob(ds(0x668), bases)
        for slot in range(24):
            data = bytearray(rng.randrange(256) for _ in range(0x16))
            data[6] = slot if rng.random() < 0.8 else rng.choice([skip, skip, rng.randrange(23)])
            data[0xD:0xF] = rng.randrange(60).to_bytes(2, 'little')
            blob(ds(0x80E8 + 0x16 * slot), data)
        players = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        blob(ds(0x8C00), players)
        j = rng.choice([1, 7, 0x100])                                     # an offset word that is not 0
        out.append(f'mem {ds(0xA91B):#x} {word((ds(0x8C00) & 0xF) + 16 * j)}{word((ds(0x8C00) >> 4) - j)}')
        zf = [rng.randrange(2) for _ in range(rng.choice([5, 7, 11, 13]))]
        answers = [rng.choice([0, 0, 0, 1, 0x100, 0x101, 0xFF]) for _ in range(61)]
        answers[0] = answers[1] = rng.choice([0, 1])                   # the two 2996 answers: which side
        if rng.random() < 0.15:
            answers[1] = answers[0] ^ 1                                # the two answers differ: the first and last of the range cross over
        if bases == [0, 9]:
            answers[0], answers[1] = 0, 1
    elif routine == '0791:3DF6':
        record()
        blob(ds(0x794), [rng.randrange(256) for _ in range(3)])                # the commentary by whether another player was set
        answers = [rng.choice([0, 1, 2, 3, 4, 5, 7, 8, 0x7F, 0x80, 0xFF, 0x100, 0x7FFF, 0x8000, 0xFFFC, 0xFFFD, 0xFFFF, rng.randrange(1 << 16)]) for _ in range(64)]
        if rng.random() < 0.4:                                         # 3D38 found a point: written to the local at BP - 2
            local = (sp - 2 - 2) & 0xFFFF
            v = rng.choice([1, 0x100, rng.randrange(1, 1 << 16)])
            out.append(f'poke 0791:3E13 {SS * 16 + local:#x} {v & 0xFF}')
            out.append(f'poke 0791:3E13 {SS * 16 + ((local + 1) & 0xFFFF):#x} {v >> 8}')
    elif routine in ('0791:3EC5', '0791:3EDF'):
        record()
        put(2, rng.randrange(1 << 16))
    else:                                                              # 0791:3EF8
        record()
        put(2, rng.choice([9, 9, 9, 8, 1, 0x109, 10]))
        blob(ds(0x796), [rng.randrange(8), rng.randrange(8), rng.choice([1, 2, 3, 5, 0x40, 0xFF]), rng.choice([1, 2, 4, 7, 0x80]),
                         rng.randrange(256), rng.randrange(256), rng.randrange(256), rng.randrange(256)])
        answers = [rng.choice([0, 1, 2, 7, 20, 0x7F, 0x80, 0xFF, 0x100, 0x3FF, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(64)]
    out.append('zf ' + ' '.join(map(str, zf)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def pass_lines(routine, seed, sp):
    """T62: extra case lines for the passing, clearance and deflection routines, in a stream of their own: the 23 pitch records and the player's own, the
    ball, the direction table, the caller's frames of the three nested routines, the flags they test and the scripted answers."""
    rng = random.Random(seed * 15401 + 62)
    far = PASS[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    near = [0, 1, 2, 3, 5, 0x10, 0x20, 0x40, 0x7F, 0x80, 0xE0, 0xF0, 0xFE, 0xFF]
    ball = [rng.choice(near + [rng.randrange(256)]) for _ in range(2)]
    holder = rng.randrange(23)
    special = rng.random() < 0.3                                        # DS:80FA, the special-pass byte of slot 0

    def pitch():
        """The 23 pitch records: points near one another, the fields the pass routines read."""
        players = []
        for slot in range(23):
            data = bytearray(rng.randrange(256) for _ in range(0x16))
            data[0] = rng.choice(near + [rng.randrange(256)])
            data[1] = rng.choice(near + [rng.randrange(256)])
            data[6] = slot if rng.random() < 0.85 else rng.randrange(23)
            data[0x12] = 13 if rng.random() < 0.15 else rng.choice([0, 1, 5, 12, 14])
            data[0x0D:0x0F] = rng.randrange(60).to_bytes(2, 'little')
            players.append(data)
        players[0][0x12] = 1 if special else 0
        for slot, data in enumerate(players):
            blob(ds(0x80E8 + 0x16 * slot), data)

    def record(at=0, slot=None):
        """A player's record, pointed to by the argument words `at` and `at` + 1."""
        lin = rng.choice([ds(0x80E8 + 0x16 * rng.randrange(23)), rng.randrange(0x34A40, 0x36000)])
        seg, off = pair(lin)
        put(at, off)
        put(at + 1, seg)
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[0] = rng.choice(near)
        data[1] = rng.choice(near)
        data[6] = rng.choice([0, 1, 2, 5, 11, 12, 13, 22]) if slot is None else slot
        blob(lin, data)
        return data

    def frames(levels):
        """The frames above a nested routine: [bp + 4] and on leads `levels` up to the frame holding the player's far pointer at +6."""
        top = rng.randrange(0x9000, 0x9400) & ~1
        chain = [top + 0x40 * k for k in range(levels)]
        put(0, chain[0])
        for a, b in zip(chain, chain[1:]):
            words(SS * 16 + ((a + 4) & 0xFFFF), b)
        lin = rng.choice([ds(0x80E8 + 0x16 * rng.randrange(23)), rng.randrange(0x34A40, 0x36000)])
        seg, off = pair(lin)
        words(SS * 16 + ((chain[-1] + 6) & 0xFFFF), off)
        words(SS * 16 + ((chain[-1] + 8) & 0xFFFF), seg)
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[0] = rng.choice(near)
        data[1] = rng.choice(near)
        data[6] = holder if rng.random() < 0.3 else rng.choice([0, 1, 2, 11, 12, 22])
        blob(lin, data)
        return chain

    blob(ds(0x82F6), ball)
    pitch()
    blob(ds(0x7920), [0xFF, 1] if rng.random() < 0.8 else [rng.randrange(256), rng.randrange(256)])
    byte(ds(0x830B), holder)
    byte(ds(0x830E), rng.choice([0, 0, 0, 0, 1, 5, 0xFF]))
    answers = [rng.choice([0, 0, 0, 1, 1, 2, 3, 5, 12, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(64)]
    zf = [rng.randrange(2) for _ in range(rng.choice([3, 4, 5, 7]))]

    if routine == '0791:3111':
        record(slot=rng.choice([0, 1, 2, 5, 9, 11, 12, 14, 22]))
        blob(ds(0x778), [rng.choice([0, 0, 1, 5, 10, 40]), rng.choice([0, 3, 20, 60, 0xFF])])
        low = rng.choice([1, 2, 3, 5, 12])
        high = low + rng.choice([0, 1, 3, 6, 9, 10])
        answers = [rng.choice([0, 0, 0, 0x100, 1, 2]) for _ in range(61)]
        answers[0] = rng.choice([0, 0, 1])                              # 26D7: the long mode outright
        answers[1] = rng.choice([0, 1, 1])                              # 2C54
        k = 2
        if not answers[0] & 0xFF and answers[1] & 0xFF:
            answers[k] = rng.choice([0, 1])                             # 045D
            k += 1
        answers[k] = rng.choice([0, 1, 5, 30, 60, 200])                 # 261A: the distance drawn
        answers[k + 1], answers[k + 2] = (low, high) if rng.random() < 0.9 else (high, low)         # 30EA(2), 30EA(11)
    elif routine in ('0791:3323', '0791:3BEE', '0791:408E'):
        record()
    elif routine == '0791:384C':
        data = record()
        slot = rng.choice([data[6], data[6], data[6], data[6], rng.randrange(23), 0])
        put(2, rng.choice([0, 0, 0, 0x100]) | slot)
        if rng.random() < 0.6:                                          # the slot's point is copied to BP - 2: its y is the jitter tested against 25
            byte(ds(0x80E9 + 0x16 * slot), rng.choice([0, 1, 10, -10, 24, 25, -24, -25, 26, 0x7F, 0x80]))
        for s in range(23):                                             # the skill index of the slot the ball goes to
            words(ds(0x80E8 + 0x16 * s + 0x0D), rng.randrange(60))
        players = bytearray(rng.randrange(256) for _ in range(60 * 0x14))
        blob(ds(0x8C00), players)
        j = rng.choice([1, 7, 0x100])
        out.append(f'mem {ds(0xA91B):#x} {word((ds(0x8C00) & 0xF) + 16 * j)}{word((ds(0x8C00) >> 4) - j)}')
        words(ds(0x8313), rng.randrange(1 << 16))
        words(ds(0x82FC), rng.choice([0, 1, 2, -1, -2, 9, 0x7FFF]))
        words(ds(0x82FE), rng.choice([0, 1, 1, 2, -1, -1, -2, 9, 0x7FFF, 0x8000]))
        words(ds(0x8300), rng.choice([0, 1, 2, 3, 4, 9, 10, 40, 0x8000]))
        byte(ds(0x830C), rng.choice([0, 0, slot, holder, 5]))
        byte(ds(0x830B), rng.choice([holder, slot, 5]))
        byte(ds(0x8327), rng.choice([0, 1, 7, 7, 8, 8, 9]))
        byte(ds(0x8303), rng.choice([0, 1]))
        blob(ds(0x786), [rng.randrange(256) for _ in range(4)])
        byte(ds(0x830E), rng.choice([0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0xFF]))      # offside ends the routine at once: rarely here
        answers = [rng.choice([0, 0, 0, 1, 1, 2, 5, 10, 11, 20, 21, 25, 0x100, 0x101, 0xFF, 0xFFFF]) for _ in range(64)]
        if rng.random() < 0.8:                                          # 2EB8 of the slot's own point: held already in the rest
            answers[0] = rng.choice([0, 0x100])
        answers[4] = rng.choice([1, 1, 1, 0, 0x100])                    # a dribble's calls, in order: 06D0(3) chooses the adjustment,
        answers[8] = rng.choice([0, 0, 0, 0x100, 1])                    # 2DCA finds the landing point outside,
        answers[9] = rng.choice([1, 1, 1, 0])                           # and the skill test (287C) passes
        if rng.random() < 0.7:                                          # the ball's x plus the second move lands about 9 from the centre, or near it
            answers[7] = (rng.choice([9, -9, 9, -9, 8, -8, 10, -10, 3]) - ball[0]) & 0xFF
        for after in (('0791:3997',) if rng.random() < 0.25 else ()) + (('0791:39FC',) if rng.random() < 0.5 else ()):     # a y speed of 0 where
            out.append(f'poke {after} {ds(0x82FE):#x} 0')                # the port tests its sign: only a callee can leave one, the routine asked for
            out.append(f'poke {after} {ds(0x82FF):#x} 0')                # a speed that was not 0
    elif routine == '0791:3FAD':
        record()
        put(2, rng.choice([11, 11, 9, 8, 1, 0x10B, 12]))
        answers = [rng.choice([0, 0, 1, 2, 5, 8, 20, 39, 0x80, 0xFF, 0x100, 0x7FFF, 0xFFFF]) for _ in range(64)]
    elif routine == '0791:5A8E':
        frames(1)
        byte(ds(0x8326), rng.choice([0, 0, 0, 1, 0xFF]))
    elif routine in ('0791:5E41', '0791:5EAB'):
        record()
        byte(ds(0x8303), rng.choice([0, 1, 2, 0xFF]))
        blob(ds(0x802), [rng.randrange(256) for _ in range(3)])
        blob(ds(0x8311), [rng.randrange(23), rng.randrange(23)])
        answers = [rng.choice([0, 1, 2, 3, 5, 0x7F, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0xFFFE, 0xFFFF]) for _ in range(64)]
    elif routine == '0791:5F06':
        frames(2)
        byte(ds(0x8303), rng.choice([0, 0, 1, 2, 0xFF]))
        byte(ds(0x8327), rng.choice([0, 1, 7, 8]))
        blob(ds(0x80A), [rng.randrange(256), rng.randrange(256)])
        zf = [rng.randrange(2) for _ in range(rng.choice([2, 3]))]
    else:                                                              # 0791:5F8A
        chain = frames(1)
        byte(ds(0x8303), rng.choice([0, 0, 1, 0xFF]))
        byte(ds(0x8325), rng.choice([0, 1, 1, 0xFF]))
        byte(ds(0x8324), rng.choice([0, 1, 1, 0xFF]))
        words(ds(0x8300), rng.choice([0, 0, 1, 40, 0x8000]))
        byte(SS * 16 + ((chain[0] - 1) & 0xFFFF), rng.choice([0, 1, 0x55]))
        for table in (0x804, 0x806, 0x808):
            blob(ds(table), [rng.randrange(256), rng.randrange(256)])
        answers = [rng.choice([0, 0, 1, 1, 2, 5, 10, 11, 12, 0x100, 0x101, 0xFF, 0xFFFF]) for _ in range(64)]
    out.append('zf ' + ' '.join(map(str, zf)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def leaf_lines(routine, seed, sp):
    """T63: extra case lines for the small routines, in a stream of their own: the strings of a news column and the locals the drawing is skipped on,
    the pointers and tables the lines and the board read, the flags they test, the Pascal string to delete from, the coefficient tables of the logarithm
    and the exponential with arguments inside and outside their domains, and the scripted answers."""
    rng = random.Random(seed * 15461 + 63)
    far = LEAF[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    bytes_ = lambda n: [rng.randrange(256) for _ in range(n)]
    local = lambda k: SS * 16 + ((sp - 2 + k) & 0xFFFF)                 # BP + k of a routine entered by a near call, once it has pushed BP

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    answers = [rng.choice([0, 0, 1, 1, 2, 5, 11, 12, 0x7F, 0x80, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]) for _ in range(64)]
    if routine in ('000E:062F', '000E:075F'):
        for k in (0, 2, 4):
            lin = rng.randrange(0x34A40, 0x35000)
            seg, off = pair(lin)
            put(k, off)
            put(k + 1, seg)
        for k in (-0x15, -0x2A, -0x3F):                                  # the copy is a callee's: what the routine finds in the local is this
            byte(local(k), rng.choice([0, 0, 1, 5, 0x80]))
    elif routine == '000E:5978':
        put(0, rng.choice([0, 1, 2, 5, 40, 0x100]))
        put(1, rng.choice([0, 1, 9, 0x7FFF, 0xFFFF]))
        game = rng.randrange(0x36000, 0x36400)
        link(0xA923, game)
        data = bytes_(0x42)
        data[0x40] = rng.choice([0, 0, 0, 1, 0xFF])
        blob(game, data)
        countries = 0x38000
        link(0xA917, countries)
        for k in (0, 1, 2, 5, 40, 0x100):
            byte(countries + 0xBF * k + 0x2C, rng.randrange(12))
    elif routine == '000E:5DAF':
        parent = rng.randrange(0x9000, 0x9400) & ~1
        put(0, parent)
        which = rng.choice([0, 1, 2, 5, 9])
        words(SS * 16 + ((parent + 6) & 0xFFFF), which)
        names, fixtures, countries = 0x36800, 0x37000, 0x38000
        link(0x9B68, names)
        link(0xA92B, fixtures)
        link(0xA917, countries)
        round_ = rng.choice([1, 2, 3, 7])
        words(ds(0x9B43), round_)
        country = rng.choice([0, 1, 2, 5, 40])
        words(fixtures + 8 * round_ - 2, country)
        byte(countries + 0xBF * country + 0x2C, rng.randrange(12))
        answers[0] = rng.choice([0, 0x100, 1, 1, 2, 0xFF])
    elif routine == '23E4:07DB':
        lin = rng.randrange(0x36000, 0x36400)
        seg, off = pair(lin)
        n = rng.choice([0, 1, 2, 5, 20, 80, 0xFE, 0xFF])
        put(0, rng.choice([0, 0x8000, 0xFFFF, 1, 1, 2, 5, 20, 0xFF, 0x100, 0x7FFF]))
        put(1, rng.choice([0, 1, 1, 2, 5, n, (n + 1) & 0xFFFF, 0x7FFF, 0x8000, 0xFFFF]))
        put(2, off)
        put(3, seg)
        blob(lin, [n] + bytes_(300))
    elif routine in ('23E4:0E67', '23E4:0F10'):
        code = (0x823 + 0x23E4) * 16
        table, count = (0x0EEC, 6) if routine == '23E4:0E67' else (0x0F83, 8)
        data = []
        series = [1 / k for k in (13, 11, 9, 7, 5, 3)] if count == 6 else [1 / math.factorial(k) for k in range(8, 0, -1)]
        if rng.random() < 0.6:                                          # the series' own coefficients, highest first: 1.0 then gives exactly nothing
            for value in series:
                data += real6(value)
        else:
            for _ in range(count):
                data += [rng.choice([0x6A, 0x70, 0x78, 0x7C, 0x7E, 0x80, 0x81, 0])] + bytes_(5)
        blob(code + table, data)
        log = routine == '23E4:0E67'
        exponent = rng.choice([1, 0x40, 0x7F, 0x80, 0x81, 0x82, 0x90, 0xA0, 0xC0, 0xFF, 0, rng.randrange(256)]) if log else \
            rng.choice([0, 1, 0x40, 0x67, 0x70, 0x78, 0x7F, 0x80, 0x81, 0x82, 0x84, 0x86, 0x87, 0x88, 0x90, rng.randrange(0x60, 0x88)])
        sign = 0x80 if rng.random() < (0.1 if log else 0.5) else 0
        high = sign | rng.choice([0, 1, 0x31, 0x35, 0x40, 0x7F, rng.randrange(128)])
        mid = rng.choice([0, 0, 0xFFFF, 0x8000, rng.randrange(1 << 16)])
        low = rng.choice([0, 0xFF, 0x80, rng.randrange(256)])
        dl = rng.choice([0, 0x72, 0xFF, rng.randrange(256)])
        shape = rng.random()
        if log and shape < 0.12:                                       # 1.0 exactly and its neighbours: a result too small to keep, the logarithm of a power of 2
            exponent, high, mid, low = rng.choice([(0x81, 0, 0, 0), (0x80, 0x7F, 0xFFFF, 0xFF), (0x81, 0, 0, 1), (rng.choice([1, 0x7F, 0x82, 0xFF]), 0, 0, 0)])
            dl = 0xFF if exponent == 0x80 else 0
        elif log and shape < 0.3:                                      # 1 + about 2^-26: the logarithm sits at the exponent under which it is dropped
            exponent, high, mid, dl = 0x81, 0, rng.randrange(0x20, 0x80), 0
        elif not log and shape < 0.25:                                 # tiny and near-integer arguments of the exponential, either sign
            exponent = rng.choice([1, 2, 0x20, 0x50, 0x60, 0x67, 0x68, 0x80, 0x81, 0x87])
            high = sign | rng.choice([0, 0x31, 0x7F])
            mid, low = rng.choice([(0, 0), (0x17F7, 0x17), (0xFFFF, 0xFF), (0x17F7, 0xD2)])
            if rng.random() < 0.3:                                     # about 88.5, where the result's exponent no longer fits
                exponent, high, mid = 0x87, 0x31, rng.randrange(1 << 16)
        out.append(f'reg eax {(low << 8 | exponent):#x}')
        out.append(f'reg ebx {mid:#x}')
        out.append(f'reg edx {(high << 8 | dl):#x}')
    elif routine == '0791:05C6':
        parent = rng.randrange(0x9000, 0x9400) & ~1
        put(0, parent)
        slot = rng.choice([0, 1, 2, 10, 11, 12, 13, 22, 23])
        words(SS * 16 + ((parent - 2) & 0xFFFF), slot)
        byte(ds(0x66A), rng.choice([0, 1, 1, 2, 2, 3, 4, 4, 5, 0xFF]))
        byte(local(-1), rng.randrange(256))
        players = 0x38000
        link(0xA91B, players)
        number = rng.choice([0, 1, 5, 40])
        words(ds(0x80F5 + 0x16 * slot), number)
        byte(players + 0x14 * number + 6, rng.randrange(8))
        blob(ds(0x69A8), bytes_(8))
        byte(ds(0x8319), rng.choice([0, 1, 2, 0x7F, 0x80, 0xFF]))
        words(ds(0x831B), rng.choice([0, 1, 2, 0x7F, 0x80, 0xFF, 0xFF80, 0xFFFF, 0x8000]))
        blob(ds(0x6D2), bytes_(4))
    elif routine == '0791:0691':
        blob(ds(0x832E), bytes_(4))
        answers = [rng.choice([0, 0x100, 1, 1, 0, 2, 3, 0x81, 0xFF]) for _ in range(96)]
    elif routine == '0791:0000':
        byte(ds(0x832D), rng.choice([0xFF, 0, 1, 5, 9]))
        byte(ds(0x832C), rng.choice([0, 1, 5, 0x80, 0xFF]))
    elif routine == '0791:92FC':
        for at, common, other in ((0x9A3E, 0, 1), (0x8326, 0, 1), (0x0C21, 0, 1)):
            byte(ds(at), common if rng.random() < 0.85 else other)
        words(ds(0x831B), rng.choice([0, 1, 1, 90, 0x8000]))
        byte(ds(0x8325), rng.choice([0, 1, 1, 1]))
        for at in (0x0C20, 0x7C37, 0x9B55):
            byte(ds(at), rng.choice([0, 0, 0, 1]))
        byte(ds(0x7C38), rng.choice([0, 0, 1]))
    elif routine == '0791:0106':
        put(0, rng.choice([0, 0, 1, 0xFF, 0x100, 0x101]))
        byte(ds(0x9A3F), rng.choice([0, 0, 0, 1]))
        man = rng.choice([0, 1, 5, 40])
        words(ds(0x7C3A), man)
        players, lines_, names, numbers, shirts, board = 0x38000, 0x39000, 0x39800, 0x3A000, 0x3A800, 0x3B000
        for at, lin in ((0xA91B, players), (0x9B6C, lines_), (0x9B68, names), (0x9B70, numbers), (0xA96E, board), (0xA96A, shirts)):
            link(at, lin)
        byte(players + 0x14 * man + 6, rng.randrange(12))
        byte(numbers + man, rng.randrange(1, 100))
        blob(ds(0x674), bytes_(9))
        for at in (0x66E, 0x670, 0x672, 0x832E):
            blob(ds(at), [rng.randrange(80) for _ in range(2)])
        blob(ds(0x7B7E), bytes_(20))
        words(ds(0x9B34), rng.choice([0, 1, 2, 20]))
        words(ds(0x9B36), rng.choice([0, 1, 3, 40]))
        scorers = bytearray(rng.randrange(256) for _ in range(2 * 33 + 12))
        for side in range(2):
            for slot in range(1, 12):
                at = 33 * side + 3 * slot
                scorers[at:at + 3] = bytes([0, 0, 0]) if rng.random() < 0.6 else bytes([rng.choice([1, 2, 7]), rng.choice([0, 0, 1]), rng.choice([1, 2, 45, 0x80, 0x81, 0xC5])])
        blob(ds(0x7BD1), scorers)
        answers = [rng.choice([0, 0, 1, 2, 5, 0x100, 0xFF]) for _ in range(220)]
    else:                                                              # 0791:7B24
        put(0, rng.choice([0, 1, 5, 40, 0x7FFF, 0xFFFF]))
        put(1, rng.choice([0, 1, 2, 0x7F, 0x80, 0xFF, 0x101]))
        link(0xA91B, 0x38000)
        blob(ds(0x7B86 - 0x500), bytes_(16))
        for k in (0, 1, 2, 127, -128, -1):
            byte(ds((0x7B86 + 10 * k) & 0xFFFF), rng.choice([0, 1, 0xFF, rng.randrange(256)]))
        out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(2)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def real6(value):
    """A positive value as Turbo Pascal's six-byte Real: the exponent biased by 129, then 39 bits of the fraction, little-endian."""
    fraction, exponent = math.frexp(value)                              # fraction in [0.5, 1)
    bits, exponent = round((2 * fraction - 1) * 2 ** 39), exponent - 1
    if bits == 2 ** 39:
        bits, exponent = 0, exponent + 1
    return [exponent + 129] + list(bits.to_bytes(5, 'little'))


def swap_lines(routine, seed, sp):
    """T64: extra case lines for the forced swap and the routines under it, in a stream of their own: the country records (their words are player
    numbers), the players (position byte +6 from the few codes the tests tell apart), the pitch slots, the caller's frames of the nested listings, the
    position tables of C2A8 and its counts, the slots 230C's swaps follow, and the scripted answers."""
    rng = random.Random(seed * 15511 + 64)
    first = (sp + 2) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    countries, players = 0x50000, 0x52000                           # far above the data segment: its own pointers stay
    link(0xA917, countries)
    link(0xA91B, players)
    codes = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]
    common = rng.choice([codes, codes, [1, 2, 3], [2, 5, 13]])
    squad = bytearray(rng.randrange(256) for _ in range(0x14 * 64))
    for n in range(64):
        squad[0x14 * n + 6] = rng.choice(common)
    blob(players, squad)

    def country(lin):
        """A country record's words: player numbers, a few of them large (20 times one leaves a word)."""
        numbers = [rng.randrange(1, 64) if rng.random() < 0.9 else rng.randrange(0xD00, 0x3000) for _ in range(32)]
        blob(lin, b''.join(n.to_bytes(2, 'little') for n in numbers))
        return numbers

    for k in range(3):
        country(countries + 0xBF * k)
    words(ds(0x9B34), rng.choice([0, 1, 2]))
    words(ds(0x9B36), rng.choice([0, 1, 2]))
    pitch = bytearray(rng.randrange(256) for _ in range(23 * 0x16))
    blob(ds(0x80E8), pitch)
    for slot in range(23):
        words(ds(0x80F5 + 0x16 * slot), rng.randrange(1, 64))

    def parent():
        """The caller's frame: [bp + 4] leads there, its +6 is the far pointer to a country's words."""
        frame = rng.randrange(0x9000, 0x9400) & ~1
        put(0, frame)
        lin = 0x54000
        numbers = country(lin)
        seg, off = pair(lin)
        words(SS * 16 + ((frame + 6) & 0xFFFF), off)
        words(SS * 16 + ((frame + 8) & 0xFFFF), seg)
        return numbers

    answers = [rng.choice([0, 0, 0, 1, 1, 0x100, 0x101, 2, 0xFF]) for _ in range(200)]
    zf = [rng.randrange(2) for _ in range(rng.choice([2, 3, 5]))]
    if rng.random() < 0.12:                                             # every player unavailable: the walks run off their ends
        answers = [1] * 200
    if routine == '0791:230C':
        first_slot = rng.choice([[0, 11], [0, 11], [11, 0], [0, 12]])
        blob(ds(0x668), first_slot)
        for at in (0x830B, 0x830C, 0x830D):                              # a slot the swaps move, or none of them
            byte(ds(at), rng.choice([first_slot[0] + rng.randrange(1, 12), first_slot[1] + rng.randrange(1, 12), 0, 0x7F]))
    elif routine == '0791:C48D':
        slot = rng.randrange(1, 23)
        put(0, slot)
        number = rng.randrange(1, 64) if rng.random() < 0.8 else rng.randrange(0xD00, 0x3000)      # large: 20 times it leaves a word
        words(ds(0x80F5 + 0x16 * slot), number)
        byte(players + ((0x14 * number + 6) & 0xFFFF), rng.choice([0, 1, 2, 3, 4, 5, 12, 13]))
        lin = 0x54000
        country(lin)
        seg, off = pair(lin)
        put(1, off)
        put(2, seg)
    elif routine == '0791:BEC7':
        tall = rng.randrange(1, 14)
        blob(ds(0xA28), [tall, (tall + rng.randrange(1, 13)) % 14 or 14])      # the position given below a height of 72, and from it up
        answers = [rng.choice([0, 0, 1, 0x47, 0x48, 0x48, 0x49, 0x100, 0xFF]) if rng.random() < 0.5 else a for a in answers]
        lin = 0x54000
        country(lin)
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
    elif routine == '0791:C2A8':
        numbers = parent()
        put(1, rng.choice([1, 2, 2, 3, 0x102]))
        wanted = [rng.randrange(0, 14) for _ in range(6)]
        for n in numbers:                                                # a large number stands in a position asked for, so that the swap takes him
            if n >= 0xD00:
                byte(players + ((0x14 * n + 6) & 0xFFFF), rng.choice(wanted))
        for k in range(1, 6):                                            # the position asked for k-th, and how many of it there must be more than
            byte(ds(0xA29 + k), wanted[k])
            byte(ds(0xA2E + k), rng.choice([0, 0, 1, 2, 3, 0xFF]))
        blob(SS * 16 + ((sp - 2 - 0x12) & 0xFFFF), [rng.choice([0, 0, 1, 2, 3, 4]) for _ in range(0x10)])     # the counts: its fill is a callee's
    else:                                                              # 0791:C24D, 0791:C406
        parent()
    out.append('zf ' + ' '.join(map(str, zf)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def foul_lines(routine, seed, sp):
    """T65: extra case lines for the foul, injury and substitution routines, in a stream of their own: the countries (their words are player numbers),
    the players, the pitch records, the sides, the substitution counts, the formation rows and the bench map, the tables the routines read, their
    arguments and the scripted answers."""
    rng = random.Random(seed * 15551 + 65)
    far = FOUL[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    countries, players = 0x50000, 0x52000
    link(0xA917, countries)
    link(0xA91B, players)
    squad = bytearray(rng.randrange(256) for _ in range(0x14 * 64))
    for n in range(64):
        at = 0x14 * n
        squad[at + 0] = rng.randrange(6)
        squad[at + 6] = rng.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13])
        squad[at + 7] = rng.randrange(14)
        squad[at + 0xE] = rng.choice([0, 0, 1, 2, 5, 0x7F, 0x80, 0xFF])
        squad[at + 0x10] = rng.randrange(256)
    blob(players, squad)
    squads = {}
    for k in range(3):
        numbers = rng.sample(range(1, 64), 32)
        squads[k] = numbers
        blob(countries + 0xBF * k, b''.join(n.to_bytes(2, 'little') for n in numbers))
    home, away = rng.sample(range(3), 2)
    words(ds(0x9B34), home)
    words(ds(0x9B36), away)
    firsts = rng.choice([[0, 11], [0, 11], [11, 0]])
    blob(ds(0x668), firsts)
    pitch = []
    for slot in range(23):
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        number = rng.randrange(1, 64)
        data[6] = rng.choice([slot, slot, slot, 0, rng.randrange(23)])
        data[0xD:0xF] = number.to_bytes(2, 'little')
        pitch.append(data)
    for slot, data in enumerate(pitch):
        blob(ds(0x80E8 + 0x16 * slot), data)
    byte(ds(0x830B), rng.randrange(23))
    byte(ds(0x830C), rng.randrange(23))
    for side in range(2):
        byte(ds(0x9B3A + side), rng.choice([0, 0, 1, 2, 3]))
        words(ds(0x9978 + 10 * side), rng.randrange(1, 64))
        byte(ds(0x7B87 + 10 * side), rng.choice([0, 1, 5, 0xFF]))
    byte(ds(0x9A3E), rng.choice([0, 0, 0, 1]))
    words(ds(0x8321), rng.choice([0, 1, 4, 5, 6, 0x8000]))
    point = rng.randrange(1 << 16)
    words(ds(0x640), point)
    words(ds(0x644), rng.randrange(1 << 16))
    words(ds(0x63E), rng.randrange(1 << 16))
    blob(ds(0x832E), [rng.randrange(256) for _ in range(4)])
    blob(ds(0x8D5), [rng.choice([0, 1, 2, 3, 5, 9, 9, 200, rng.randrange(256)]) for _ in range(14 * 15)])
    for position in range(14):                                          # a formation row: how many roles, then the roles
        count = rng.choice([0, 1, 2, 3, 5, 7])
        blob(ds(0x99A + 8 * position), [count] + [rng.randrange(14) for _ in range(7)])
    bench = [rng.choice([0, 0, 12, 13, 15, 20]) for _ in range(14)]
    blob(ds(0x99A2), bench)

    def record(at):
        """A pitch record, far pointer in the argument words `at` and `at` + 1."""
        lin = rng.choice([ds(0x80E8 + 0x16 * rng.randrange(23)), 0x56000 + 2 * rng.randrange(64)])
        seg, off = pair(lin)
        put(at, off)
        put(at + 1, seg)
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[6] = rng.choice([0, 1, 2, 11, 12, 13, 22])
        data[0xD:0xF] = rng.randrange(1, 64).to_bytes(2, 'little')
        blob(lin, data)

    def squad_args(at_off, side):
        """The far pointer to a side's country words."""
        lin = countries + 0xBF * [home, away][side]
        seg, off = pair(lin)
        return off, seg

    side = rng.randrange(2)
    slot = firsts[side] + rng.randrange(1, 12)
    answers = [rng.choice([0, 0, 0, 1, 1, 2, 3, 4, 5, 0x100, 0x101, 0xFF, 0xFFFF]) for _ in range(120)]
    if routine == '0791:7D56':
        record(0)
    elif routine == '0791:7EEF':
        answers = [rng.choice([0, 0, 1, 1, 1, 2, 3, 4, 5, 0x100, 0x101, 0xFF, 0xFFFF]) for _ in range(120)]
    elif routine in ('0791:A260', '0791:A2E6'):
        record(0)
        put(2, rng.choice([1, 2, 11, 12, 13, 22]))
    elif routine == '0791:A9B8':
        put(0, rng.choice([0x14, 0x14, 0x14, 0xC, 0xD, 0x10, 0xB, 0]))
        put(1, rng.randrange(14))
        put(2, rng.randrange(3))
    elif routine == '0791:AAE8':
        off, seg = squad_args(0, side)
        put(0, off)
        put(1, seg)
        number = rng.randrange(1, 64)
        put(2, number)
        for _ in range(4):                                               # a role whose bench slot is 1: set, and the least a set one can be
            byte(ds(0x99A2 + rng.randrange(14)), 1)
    elif routine == '0791:C5DC':
        if rng.random() < 0.3:                                           # the outgoing player already off the pitch: his point is the bench's
            words(ds(0x80E8 + 0x16 * slot + 2), point)
        put(0, rng.randrange(12, 21))
        put(1, slot)
        put(2, rng.choice([0, 0x100]) | side)
    elif routine == '0791:C7EB':
        parent = rng.randrange(0x9000, 0x9400) & ~1
        put(0, parent)
        off, seg = squad_args(0, side)
        for at, v in ((6, side), (8, slot), (0xA, off), (0xC, seg)):
            words(SS * 16 + ((parent + at) & 0xFFFF), v)
    else:                                                              # 0791:C88D
        off, seg = squad_args(0, side)
        for k, v in enumerate((rng.choice([0, 0, 1]), side, slot, off, seg)):
            put(k, v)
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def goal_lines(routine, seed, sp):
    """T66: extra case lines for the goal and tactics routines, in a stream of their own: the countries, the players, the game, the top scorers'
    table, the sides, scores and counts, the flags a goal tests, the callers' frames, the arguments and the scripted answers."""
    rng = random.Random(seed * 15601 + 66)
    first = (sp + 2) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    countries, players, game, scorers, competition = 0x50000, 0x52000, 0x58000, 0x59000, 0x5A000
    for at, lin in ((0xA917, countries), (0xA91B, players), (0xA923, game), (0x7C2A, competition)):
        link(at, lin)
    out.append(f'mem {ds(0xA93F):#x} {word((scorers & 0xF) + 0x100)}{word((scorers >> 4) - 0x10)}')   # an offset above 0x70: B3B7 takes 0x70 away
    squad = bytearray(rng.randrange(256) for _ in range(0x14 * 64))
    for n in range(64):
        squad[0x14 * n + 6] = rng.choice([0, 1, 2, 3, 4, 5, 12, 13])
        squad[0x14 * n + 0x11] = rng.choice([0, 1, 2, 3, 9, 0xFF])
    blob(players, squad)
    for k in range(3):
        data = bytearray(rng.randrange(256) for _ in range(0xBF))
        data[0x10:0x12] = rng.randrange(1, 64).to_bytes(2, 'little')
        data[0x2D] = rng.randrange(256)
        blob(countries + 0xBF * k, data)
    words(ds(0x9B34), rng.randrange(3))
    words(ds(0x9B36), rng.randrange(3))
    blob(ds(0x9B7C), [rng.randrange(256) for _ in range(3)])
    blob(ds(0x668), rng.choice([[0, 11], [0, 11], [11, 0]]))
    record = bytearray(rng.randrange(256) for _ in range(0x42))
    record[0x40] = rng.choice([0, 0, 1])
    blob(game, record)
    player = rng.randrange(1, 64)
    competition_id = rng.randrange(6)
    table = bytearray(b''.join(rng.choice([0, 0, 1, 2, 3, 5, 9, 0x100]).to_bytes(2, 'little') for _ in range(0x30 * 8)))   # goal counts near the players' own
    for comp in range(8):
        for k in range(1, 4):
            at = 0x60 * comp + 16 * k - 0x70 + 0x60
            if 0 <= at + 0x10 <= len(table):
                table[at + 0xE:at + 0x10] = rng.choice([player, rng.randrange(1, 64), 0]).to_bytes(2, 'little')
    blob(scorers - 0x60, table)
    for slot in range(23):
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[6] = slot if rng.random() < 0.8 else rng.randrange(23)
        data[0xD:0xF] = rng.randrange(1, 64).to_bytes(2, 'little')
        blob(ds(0x80E8 + 0x16 * slot), data)
    byte(ds(0x830B), rng.randrange(1, 23))
    byte(ds(0x830C), rng.randrange(23))
    for at, choices in ((0x830E, [0, 0, 1, 5]), (0x8324, [0, 0, 1]), (0x8326, [0, 0, 0, 1]), (0x9A3E, [0, 0, 1]), (0x0C20, [0, 0, 1]),
                        (0x7C39, [0, 0, 1]), (0x7C3C, [0, 1, 0x80]), (0x80FC, [0, 1, 1]), (0x9B3C, [0, 1, 2, 3, 5, 0xFF]),
                        (0x9B3D, [0, 1, 2, 3, 5, 0x80]), (0x80F0, [0, 1, 10, 11, 12]), (0x80F1, [0, 5, 10, 11]), (0x8332, [0, 0, 1]), (0x8333, [0, 0, 1]),
                        (0x8334, [0, 0, 1]), (0x8335, [0, 0, 1])):
        byte(ds(at), rng.choice(choices))
    words(ds(0x831F), rng.choice([1, 45, 90, 0x7F, 0x80]))

    def parent():
        frame = rng.randrange(0x9000, 0x9400) & ~1
        put(0, frame)

    side = rng.randrange(2)
    answers = [rng.choice([0, 0, 1, 1, 2, 3, 5, 9, 22, 0x100, 0x101, 0xFF, 0xFFFF]) for _ in range(200)]
    zf = [rng.randrange(2) for _ in range(rng.choice([2, 3, 5]))]
    if routine == '0791:6443':
        put(0, rng.choice([1, 45, 90, 0x80]))
        put(1, rng.randrange(1, 23))
        put(2, rng.choice([0, 0x100]) | side)
    elif routine == '0791:BD83':
        put(0, rng.choice([0, 0x100]) | side)
    elif routine == '0791:BF6B':
        parent()
        put(1, side)
        put(2, rng.choice([0, 1, 1, 0x100]))
    elif routine == '0791:C173':
        parent()
        if rng.random() < 0.25:                                          # a callee levels the score after the gap was taken: neither side is ahead
            mine = rng.choice([3, 5])
            byte(ds(0x9B3C), mine)
            byte(ds(0x9B3D), rng.choice([0, 1]))
            out.append(f'poke 0791:C1A2 {ds(0x9B3D):#x} {mine}')
    elif routine == '0791:B3B7':
        put(0, competition_id)
        put(1, player)
        if rng.random() < 0.25:                                          # 20 and 11 times this number both leave a word
            big = 0x1746 + player
            put(1, big)
            for at in range(0xE, len(table), 0x10):
                if table[at:at + 2] == player.to_bytes(2, 'little'):
                    table[at:at + 2] = big.to_bytes(2, 'little')
            blob(scorers - 0x60, table)
            byte(players + ((0x14 * big + 0x11) & 0xFFFF), rng.choice([0, 1, 2, 3, 9]))
    elif routine in ('0791:C01A', '0791:C0DF'):
        parent()
        put(1, side)
        country = None
        if rng.random() < 0.25:                                          # 191 times this country number leaves a word
            country = 344 + rng.randrange(3)
            words(ds(0x9B34 + 2 * side), country)
        data = bytearray(rng.randrange(256) for _ in range(0xBF))
        data[0x10:0x12] = (rng.randrange(1, 64) if rng.random() < 0.7 else 0xCCD + rng.randrange(60)).to_bytes(2, 'little')     # large: 20 times it too
        for k in ([country] if country else range(3)):
            blob(countries + ((0xBF * k) & 0xFFFF), data)
    out.append('zf ' + ' '.join(map(str, zf)))
    out.append('script ' + ' '.join(str(a) for a in answers))
    return out


def view_lines(routine, seed, sp):
    """T67: extra case lines for the competition view, in a stream of their own: the countries, the game record, the fixtures, the group tables,
    the two callers' frames a nested routine reads, the arguments, the keys and the scripted answers."""
    rng = random.Random(seed * 17389 + 67)
    first = (sp + (4 if ENTRIES[routine] else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def pair(lin):
        j = rng.choice([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    countries, game, fixtures, tables, scorers, names = 0x50000, 0x58000, 0x5B000, 0x60000, 0x66000, 0x68000
    for at, lin in ((0xA917, countries), (0xA923, game), (0xA92B, fixtures), (0xA933, tables), (0xA93F, scorers), (0xA96A, names)):
        link(at, lin)
    out.append(f'fill {tables:#x} 0x3000 {seed * 2 + 11} {["full", "small", "sparse"][seed % 3]}')
    out.append(f'fill {scorers:#x} 0x800 {seed * 2 + 13} {["full", "sparse", "small"][seed % 3]}')
    out.append(f'fill {names:#x} 0x100 {seed * 2 + 15} full')
    stage = rng.choice([1, 2, 3, 4, 5, 5, 6, 6, 7, 8])
    for k in range(8):
        data = bytearray(rng.randrange(256) for _ in range(0xBF))
        data[0x2C] = rng.choice([0, 1, 2, 3, 3, 4, 5])
        blob(countries + 0xBF * k, data)
    record = bytearray(rng.randrange(256) for _ in range(0x60))
    for at in range(0x0C, 0x3C, 2):
        record[at:at + 2] = rng.choice([0, 0, 1, 2, 3, 4, 7, 0x20]).to_bytes(2, 'little')
    record[0x3C] = stage
    record[0x40] = rng.choice([0, 0, 1])
    if rng.random() < 0.2:                                              # 937C tests for a round of sixteen
        record[0x28:0x2A] = (int.from_bytes(record[0x2A:0x2C], 'little') + 16).to_bytes(2, 'little')
    blob(game, record)
    out.append(f'fill {ds(0xF40):#x} 0x280 {seed * 2 + 17} full')      # the layout tables: rows, columns, colours
    for at in (0x1136, 0x1137):                                          # 9028 compares the group with these
        byte(ds(at), rng.choice([1, 2, 8, 9, 12]))
    matches = bytearray()
    for _ in range(0x100):
        a = rng.choice([0, 1, 2, 3, 9, 200, 253, 254, 255])
        matches += bytes([a, rng.choice([0, 1, 2, 9, 10, 99]), rng.choice([0, 1, 1, 2, 6, 0xFF]), rng.choice([0, 0, 1, 2, 3])])
        matches += rng.randrange(1, 64).to_bytes(2, 'little') + rng.randrange(1, 64).to_bytes(2, 'little')
    blob(fixtures, matches)
    blob(fixtures + 8 * 0x961 - 8, matches[8:8 * 33])                    # the second finals' fixtures, from number 0x961
    byte(ds(0xAAB2), rng.randrange(256))
    byte(ds(0xA976), rng.choice([27, 32, 0xAE, 0xAF, 0xB6, 0xB7, 65]))

    def frame(at, above):
        """A caller's frame: the fields the nested routines read by offset from its BP."""
        for off, v in ((-2, rng.choice([1, 2, 3, 4])), (-4, rng.choice([1, 1, 2, 3, 8, 9, 9, 10])), (-8, rng.randrange(6)), (4, above),
                       (6, rng.randrange(6)), (8, rng.choice([0, 1, 2]))):
            words(SS * 16 + ((at + off) & 0xFFFF), v)
        byte(SS * 16 + ((at - 9) & 0xFFFF), rng.choice([0, 0, 1]))
        byte(SS * 16 + ((at + 10) & 0xFFFF), rng.choice([0, 1, 1]))
        words(SS * 16 + ((at - 13) & 0xFFFF), game & 0xF)
        words(SS * 16 + ((at - 11) & 0xFFFF), game >> 4)

    parent, grand = rng.randrange(0x9000, 0x9100) & ~1, rng.randrange(0x9200, 0x9300) & ~1
    frame(parent, grand)
    frame(grand, grand)
    fixture = rng.randrange(1, 0x100)
    fseg, foff = pair(fixtures + 8 * fixture - 8)
    tail = routine[5:]
    if tail in ('5C94', '5CCB'):
        put(0, foff)
        put(1, fseg)
    elif tail in ('76FA', '77C3'):
        put(0, rng.choice([1, 20, 40, 0]))
        put(1, rng.choice([0, 1, 12, 20, 0x100]))
        put(2, foff)
        put(3, fseg)
    elif tail == '8CA2':
        put(0, parent)
        put(1, rng.choice([1, 40, 58]))
        put(2, rng.choice([1, 8, 20]))
        put(3, rng.choice([0, 1, fixture, fixture, fixture]))       # 1: the least number that is drawn
    elif tail == '8CCF':
        for k in range(3):
            put(k, rng.choice([parent, 1, 8, 20]))
        put(3, rng.choice([1, 8, 40]))
        put(4, rng.choice([1, 8, 20]))
        put(5, rng.choice([0, 1, fixture, fixture, fixture]))
    elif tail == '5AC4':
        put(0, rng.randrange(6))
        put(1, rng.choice([0, 0, 1, 0x100, 0x101]))
        put(2, rng.choice([0, 1, 2, 3, 0xFF, 0x101]))
    elif tail == '958D':
        put(0, rng.randrange(6))
        put(1, rng.choice([0, 0, 1, 2, 9]))
        put(2, rng.choice([0, 1, 1, 0x100]))
        keys = rng.sample([32, 0xAE, 0xAF, 0xB6, 0xB7, 65], rng.randrange(0, 4)) + [27]
        out.append(f'poke 1771:9629 {ds(0xA976):#x} ' + ' '.join(map(str, keys)))
    else:
        put(0, parent)
        put(1, rng.choice([0, 1, 1, 0x100]))
        if tail in ('89FE', '8D84', '9028', '9509') and rng.random() < 0.25:     # 191 times this country number leaves a word
            words(SS * 16 + ((parent - 8) & 0xFFFF), 344 + rng.randrange(3))
        if tail == '9509':                                                # it passes on the far pointer held at DS:A96E
            blob(ds(0xA96E), [rng.randrange(1, 256) for _ in range(5)])
    out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(rng.choice([2, 3, 5]))))
    out.append('script ' + ' '.join(str(rng.choice([0, 0, 1, 1, 2, 3, 5, 9, 22, 0x100, 0x101, 0xFF, 0xFFFF])) for _ in range(200)))
    return out


def last_lines(routine, seed, sp):
    """T68: extra case lines for the last gaps, in a stream of their own: the countries, players, managers, pool, game record, fixtures and
    tables behind their DS pointers, the pitch records and flags, the caller's frame a nested routine reads, the arguments, the keys (pokes
    at a return, so that each loop ends) and the scripted answers. The scripted callee leaves DX = (7 AX + 3) / 8, so an answer read as a far
    pointer lands in low memory, which the selection rows fill."""
    rng = random.Random(seed * 19001 + 68)
    far = ENTRIES[routine]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    stack = lambda off: SS * 16 + (off & 0xFFFF)
    own = lambda k: stack(sp - 2 + k)                                    # the routine's own frame: push bp; mov bp, sp
    pick = rng.choice

    def pair(lin):
        j = pick([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    countries, players, managers, pool, game = 0x50000, 0x52000, 0x4E000, 0x4C000, 0x58000
    fixtures, tables, season, rows, names, names2 = 0x5B000, 0x60000, 0x64000, 0x65000, 0x69000, 0x6A000
    for at, lin in ((0xA917, countries), (0xA91B, players), (0xA91F, managers), (0xA923, game), (0xA927, pool), (0xA92B, fixtures), (0xA92F, season),
                    (0xA933, tables), (0xA96A, 0x66000), (0xA96E, 0x68000), (0xA972, 0x67000), (0x9B68, names), (0x9B6C, names2), (0x7C2A, 0x6B000)):
        link(at, lin)
    # the DS tables: random first, then the values a branch tests
    out.append(f'fill {ds(0x600):#x} 0xB80 {seed * 2 + 21} {["small", "full", "sparse"][seed % 3]}')
    out.append(f'fill {ds(0x6800):#x} 0x700 {seed * 2 + 23} full')
    out.append(f'fill {ds(0x7880):#x} 0x100 {seed * 2 + 25} full')
    out.append(f'fill {tables:#x} 0x3000 {seed * 2 + 27} {["full", "small", "sparse"][seed % 3]}')

    number = lambda: pick([0, 1, 2, 3, 0]) if rng.random() < 0.12 else rng.randrange(1, 100)
    squad = bytearray(rng.randrange(256) for _ in range(0x14 * 130))
    for n in range(130):
        at = 0x14 * n
        squad[at] = rng.randrange(6)
        squad[at + 1] = rng.randrange(16, 40)
        squad[at + 6] = pick([0, 0, 1, 2, 3, 4, 5, 6, 8, 12, 13])
        squad[at + 7] = rng.randrange(12)
        squad[at + 0xE] = pick([0, 0, 1, 1, 5, 40, 0x80, 0xFF])
    blob(players, squad)
    one, other = rng.sample(range(6), 2)
    if rng.random() < 0.1:
        other = one
    for k in range(8):
        data = bytearray(rng.randrange(256) for _ in range(0xBF))
        for i in range(22):
            data[2 * i:2 * i + 2] = number().to_bytes(2, 'little')
        data[0x2C] = pick([0, 1, 2, 3, 3, 4, 5])
        data[0x2E] = 0x80 + rng.randrange(3)
        blob(countries + 0xBF * k, data)
    for m in range(6):
        blob(managers + 3 * (0x80 + m), [rng.randrange(6), pick([0, 1, 2, 9, 17]), rng.randrange(256)])
        blob(managers + 3 * m, [rng.randrange(6), pick([0, 0, 1, 2, 9, 17]), rng.randrange(256)])
    blob(pool, b''.join(number().to_bytes(2, 'little') for _ in range(0x140)))
    manager = rng.randrange(3)
    record = bytearray(rng.randrange(256) for _ in range(0x70))
    record[1] = manager
    low = pick([0, 1, 2, 4])
    record[0x26:0x28] = pick([0, low, low + 1, low + 3, low + 6, low + 8]).to_bytes(2, 'little')
    for at in range(0x28, 0x3C, 2):
        record[at:at + 2] = pick([0, 0, 1, 2, 3, 4]).to_bytes(2, 'little')
    record[0x2C:0x2E] = low.to_bytes(2, 'little')
    record[0x38:0x3A] = pick([0, 1, 2]).to_bytes(2, 'little')
    record[0x3C] = pick([1, 3, 3, 6, 6, 7, 7, 8])
    record[0x40] = pick([0, 0, 1])
    record[0x41] = pick([0, 1])
    record[0x47] = pick([0, 0, 1])
    for m in range(3):
        top = pick([1, 2, 5, 20, 30, 40, 1, 2, 0xFFF0])
        record[0x52 + 2 * m:0x54 + 2 * m] = top.to_bytes(2, 'little')
        record[0x5E + 2 * m:0x60 + 2 * m] = pick([1, 2, 5, 12, 20, 21]).to_bytes(2, 'little')
    blob(game, record)
    matches = bytearray()
    for _ in range(0x60):
        matches += bytes([pick([0, 1, 1, 2, 2, 3, 200, 253, 254, 255]), pick([0, 1, 1, 2, 2, 3]), pick([record[0x3C], record[0x3C], 1, 6]), pick([0, 1, 1, 3])])
        matches += pick([one, rng.randrange(6)]).to_bytes(2, 'little') + pick([one, other, rng.randrange(6)]).to_bytes(2, 'little')
    blob(fixtures, matches)
    blob(fixtures + 8 * 0x961 - 8, matches[:8 * 24])
    blob(season, b''.join(pick([0, 0, 1, 2, 3, 5, 9, 17, 30]).to_bytes(2, 'little') for _ in range(0x48 * 8 // 2)))
    group = bytearray()
    for _ in range(4):
        group += rng.randrange(6).to_bytes(2, 'little') + bytes(rng.randrange(4) for _ in range(6))
    blob(rows, group)

    words(ds(0x9B34), one)
    words(ds(0x9B36), other)
    for m in range(3):
        words(ds(0x6D18 + 2 * m), pick([0, 80, 160]))
    blob(ds(0x668), pick([[0, 11], [0, 11], [11, 0]]))
    for slot in range(23):
        data = bytearray(rng.randrange(256) for _ in range(0x16))
        data[0:2] = bytes([rng.randrange(256), pick([0, 0, 1, 0xFF])])
        data[6] = slot
        data[0xD:0xF] = rng.randrange(1, 100).to_bytes(2, 'little')
        data[0x10] = rng.randrange(256)
        data[0x12:0x14] = pick([0, 5, 0x0D, 30, 60, 89, 100, 0xFFF0, 0x8000]).to_bytes(2, 'little')
        blob(ds(0x80E8 + 0x16 * slot), data)
    byte(ds(0x830B), rng.randrange(1, 23))
    byte(ds(0x830C), pick([0, 0, rng.randrange(23)]))
    for at, choices in ((0x66D, [0, 0, 1]), (0x8302, [0, 0, 1]), (0x8303, [0, 1]), (0x8324, [0, 0, 1]), (0x8325, [0, 1, 1]), (0x8326, [0, 0, 0, 1]),
                        (0x8327, [0, 1, 4, 5, 9]), (0x9976, [0, 1, 9]), (0x9A3E + 0x60, [0]), (0x9B3A, [0, 1, 1, 2, 3]), (0x9B3B, [0, 1, 1, 3]),
                        (0x9B40, [0, 1]), (0x9B41, [0, 0, 1]), (0xA964, [0, 0, 1]), (0xA976, [27, 13, 32, 67, 82, 65, 0xAB, 0xAC, 0xAD, 0xAE, 0xAF, 0xB0, 0xB1, 0xB2, 0xB6]),
                        (0xA977, [0x1B, 0x1B, 0x0D]), (0xC1E, [0, 1]), (0xC1F, [0, 0, 1]), (0xC20, [0, 0, 1]), (0xC21, [0, 1]), (0x9A3E + 0x61, [0]),
                        (0x9B55, [0])):
        byte(ds(at), pick(choices))
    words(ds(0x82F6), rng.randrange(1 << 16))
    for at in (0x82FC, 0x82FE):
        words(ds(at), pick([0, 1, 100, 0x7FFF, 0x8000, 0xFFFF]))
    words(ds(0x8300), pick([0, 0, 5, 40, 400, 4000, 0xFFFF]))
    words(ds(0x831B), pick([0, 1, 2, 10, 30, 34, 35, 40, 89]))
    words(ds(0x8321), pick([0, 0, 45]))
    words(ds(0xC1B), pick([1, 3, 11, 12, 13, 18]))
    words(ds(0xD8E), pick([0, 1, 3, 4, 5, 7]))
    words(ds(0xF38), pick([0, 1, 2, 4, 5, 5, 6]))
    for g, lo in enumerate((pick([1, 1, 2, 12]), pick([1, 12, 12, 14]))):
        byte(ds(0xF3A + g), lo)
        byte(ds(0xF3C + g), lo + pick([0, 1, 4, 9, 10]) if rng.random() < 0.9 else lo - 1)
    for i in range(0, 12):
        byte(ds(0x6BBF + i), pick([0, 1, 2, 3, 8, 8, 9]))
    blob(ds(0xD5C), [rng.randrange(4) for _ in range(0x20)])
    blob(ds(0xAC2), [pick([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]) for _ in range(4)])
    for i, v in enumerate((3, 2, 2, 1)):
        byte(ds(0x1110 + i), pick([0, 1, v, v]))
    for t in range(2):
        for k in range(12):
            words(ds(0x9A3E + 0x28 * t + 2 * k), number())

    def frame(at, fields, bytes_=()):
        for off, v in fields:
            words(stack(at + off), v)
        for off, v in bytes_:
            byte(stack(at + off), v)

    parent = rng.randrange(0x9000, 0x9400) & ~1
    keys = None
    tail = routine.split(':')[1]
    if routine in ('0791:5B36', '0791:6188'):
        slot = rng.randrange(23)
        lin = ds(0x80E8 + 0x16 * slot)
        seg, off = pair(lin)
        put(0, off)
        put(1, seg)
        if rng.random() < 0.2:
            byte(lin + 0x12, 0x0D)
        if tail == '6188':
            byte(ds(0x9A3E), pick([0, 0, 0, 1]))
            byte(ds(0x830B), pick([slot, rng.randrange(1, 23)]))
    elif tail == '8206':
        put(0, pick([rng.randrange(23), 0x100 + rng.randrange(23)]))
    elif tail == 'ED8A':
        put(0, pick([0, 1, 0x100]))
        chosen = rng.sample([0x0D, 0x0D, 0xAB, 0xB0, 0xAE, 0xAF, 0xB6, 0x20, 0x41], rng.randrange(1, 6)) + [0x1B]
        out.append(f'poke 0791:EE9F {ds(0xA976):#x} ' + ' '.join(map(str, chosen)))
        out.append(f'poke 0791:EE9F {ds(0xC1F):#x} ' + ' '.join([str(pick([0, 1])) for _ in chosen[:-1]] + ['1']))
    elif tail == '0E6C':
        put(0, rng.randrange(6))
        put(1, rng.randrange(0x100))
        put(2, 0x6C00)
    elif tail == '3E2F':
        hi_lo = pick([(0xD, 0xC), (0xB, 9), (8, 5), (1, 1), (4, 2)])
        put(0, parent)
        put(1, hi_lo[0])
        put(2, hi_lo[1])
        frame(parent, (), [(j - 0x1C, pick([0, 1, hi_lo[0], hi_lo[1], hi_lo[0] - 1, rng.randrange(14)])) for j in range(2, 12)])
    elif tail == '4E22':
        put(0, pick([0, 1, 2, 2]))
        put(1, pick([one, other]))
    elif tail in ('157D', '1981'):
        put(0, pick([one, other, rng.randrange(6)]))
        if tail == '1981':
            chosen = rng.sample([0x0D, 0x0D, 0x41, 0xAE], rng.randrange(0, 4)) + [0x1B]
            out.append(f'poke 1771:1A24 {ds(0xA976):#x} ' + ' '.join(map(str, chosen)))
    elif tail == '15B1':
        count, page = pick([1, 5, 20, 21, 22, 40, 60]), pick([1, 5, 20, 21])
        top, cursor = 0x6D000, 0x6D010
        words(top, pick([1, 1, 2, count - page + 1, max(1, count - page), count, rng.randrange(1, 40)]))
        words(cursor, pick([1, 1, 2, page - 1, page, page, rng.randrange(1, page + 1)]))
        put(0, count)
        put(1, page)
        for k, lin in ((2, top), (4, cursor)):
            seg, off = pair(lin)
            put(k, off)
            put(k + 1, seg)
    elif tail == '4952':
        put(0, pick([0, 1, 2, rng.randrange(1, 100), rng.randrange(1, 100)]))
    elif tail == '49B8':
        put(0, parent)
        frame(parent, [(8, rng.randrange(1, 100))])
    elif tail == '4B61':
        put(0, pick([0, 1, 1, 0x100]))
        put(1, pick([0, 1, rng.randrange(1, 100), rng.randrange(1, 100), rng.randrange(1, 100)]))
        chosen = rng.sample([0x0D, 0x0D, 0x0D, 0x41], rng.randrange(0, 4)) + [0x1B]
        out.append(f'poke 1771:4C0A {ds(0xA976):#x} ' + ' '.join(map(str, chosen)))
    elif tail == '82BD':
        seg, off = pair(rows)
        put(0, off)
        put(1, seg)
        for k in range(4):
            country = rng.randrange(6)
            blob(rows + 8 * k, country.to_bytes(2, 'little') + bytes(rng.randrange(3) for _ in range(6)))
        blob(season, b''.join(pick([0, 1, 2, 3, 4, 5, 6, 7, 8]).to_bytes(2, 'little') for _ in range(0x48 * 7 // 2)))
        for n in range(1, 9):
            home, away = rng.randrange(6), rng.randrange(6)
            data = bytes([pick([0, 1, 2, 3, 254, 255]), pick([0, 1, 2, 3]), pick([record[0x3C], record[0x3C], record[0x3C], 1]), pick([0, 1])])
            blob(fixtures + 8 * n - 8, data + home.to_bytes(2, 'little') + away.to_bytes(2, 'little'))
    elif tail == 'E929':
        put(0, pick([0, 1, 0x100, 0x1FF]))
        put(1, rng.randrange(6))
    elif tail == '0AF8':
        put(0, pick([1, 20, 40]))
        put(1, pick([1, 12, 20, 0x100]))
        put(2, pick([0, 1, 2, 3, 5]))
    elif tail == '1527':
        put(0, pick([1, 24, 40]))
        put(1, pick([8, 12, 0x100]))
        put(2, rng.randrange(6))
    elif tail in ('DEA6', 'E022', 'E2E6', 'E949', 'EA09'):
        out.append(f'fill 0x0 0x8000 {seed * 2 + 29} {["small", "small", "sparse"][seed % 3]}')
        put(0, parent)
        pane = pick([1, 2, 2])
        frame(parent, [(-5, pane if tail in ('DEA6', 'E022', 'E2E6') else pick([one, other, rng.randrange(6)])), (6, pick([one, other])),
                       (-7, pick([1, 2])), (-9, pick([0, 1, 5, 11, 12, 13, 18])), (-11, pick([0, 1, 2, 3, 5, 20, 21]))],
              [(-1, pick([0, 0, 1])), (-3, pick([0, 1]))] if tail in ('DEA6', 'E022') else ())
        if tail == 'E022':
            frame(parent, (), [(-1, pick([0, 1, 1])), (-3, pick([0, 1]))])
        if tail == 'DEA6':
            byte(ds(0xC1F), 1 if rng.random() < 0.05 else 0)
    elif tail == 'E44F':
        out.append(f'fill 0x0 0x8000 {seed * 2 + 29} {["small", "small", "sparse"][seed % 3]}')
        put(0, pick([one, other]))
        chosen = [pick([0x41, 0x0D, 0x1B, 0xAE]) for _ in range(rng.randrange(0, 4))] + [0x1B, 0x1B]
        out.append(f'poke 0791:E61F {ds(0xA976):#x} ' + ' '.join(map(str, chosen)))
        # the frame's bytes that only its near callees write: the mark, and the selected places
        for at, values in ((-1, [pick([0, 0, 1]), 0, pick([0, 1])]), (-7, [pick([0, 1]), 1]), (-9, [pick([0, 1, 12, 13, 18]), pick([1, 11])]),
                           (-3, [pick([0, 1])])):
            for ret in ('0791:E4D2', '0791:E4D8'):
                out.append(f'poke {ret} {own(at):#x} ' + ' '.join(map(str, values)))
    elif tail == '517A':
        put(0, parent)
        lo = pick([1, 1, 2, 12])
        put(1, lo + pick([0, 1, 4, 9, 10]))
        put(2, lo)
        frame(parent, [(6, pick([one, other]))])
    elif tail == '53E8':
        put(0, parent)
        lo = pick([0, 80, 160])
        put(1, lo + pick([0, 1, 7, 30, 79]))
        put(2, lo)
        frame(parent, [(-84, lo)])
    elif tail == '52CC':
        put(0, pick([one, other, rng.randrange(6)]))
    for i in range(1, 14):
        v = pick([0, 1, 2, 3, 5])                                        # 3E2F's own string near the caller's frame
        if tail not in ('DEA6', 'E022', 'E2E6'):                         # not over the fields those three read there
            byte(stack(parent + i - 0x10), v)
    if tail == '3E2F':
        byte(stack(parent - 0x10), 10)
    out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(pick([2, 3, 5]))))
    answers = [0, 0, 0, 0, 1, 1, 2, 3, 5, 9, 13, 13, 22, 65, 67, 82, 84, 0xA0, 0xAE, 0xAF, 0xB6, 0x100, 0x101, 0xFF, 0x4001, 0xFFFF]
    script = [pick(answers) for _ in range(200)]
    if tail == '5B36':                                                  # past 2B51 to the duel and the catch; rolls that tie and parries of 1 and 2
        byte(ds(0x8302), pick([0, 1]))
        script = [pick([0, 0, 1, 1, 2, 2, 5, 5, 9, 0x100, 0x100, 0x9000, 0xFFFF]) for _ in range(200)]
        script[0] = 0 if rng.random() < 0.85 else 1
    elif tail == '8206':                                                # the slot byte as a callee leaves it, read again for the fouls count
        out.append(f'poke 0791:825F {ds(0x830C):#x} {pick([5, 11, 12, 12, 20])}')
    # branches the coverage run did not reach, in draws after every other one
    if tail == '8062':                                                  # a callee uses up the last substitution
        for at in (0x9B3A, 0x9B3B):
            out.append(f'poke 0791:81DE {ds(at):#x} {pick([0, 1])} {pick([0, 2])}')
    elif tail == 'DC7E' and rng.random() < 0.15:                        # a pool base whose 80 places wrap: none is searched
        for m in range(3):
            words(ds(0x6D18 + 2 * m), 0xFFC0 + m)
    elif tail == 'ED8A' and rng.random() < 0.5:                         # the tactics editor changes the tactics byte
        for k in range(8):
            out.append(f'poke 0791:EFEB {countries + 0xBF * k + 0x2D:#x} {rng.randrange(256)} {rng.randrange(256)}')
    elif tail == '4B61':                                                # the marking item chosen while the editor runs
        out.append(f'poke 1771:4BF7 {ds(0xF38):#x} {pick([5, 5, 1, 2])} {pick([5, 0, 4])}')
    elif tail == 'E44F':                                                # the keys of the marked place and the request; small words in the frame
        script = [pick([13, 13, 13, 0xB6, 0xB6, 0xB6, 0xAE, 0xAF, 0xA0, 82, 67, 84, 0x41, 0]) for _ in range(200)]
        byte(ds(0xC1F), pick([0, 1]))
        for ret in ('0791:E4D2', '0791:E4D8'):
            for at in (-6, -8):                                         # the high bytes of the words at bp - 7 and bp - 9
                out.append(f'poke {ret} {own(at):#x} 0')
    elif tail == 'EA09':                                                # every check passing, so that the later ones are asked
        script = [pick([0] * 40 + [1]) for _ in range(200)]
        script[2] = 1                                                   # the first side managed: its eleven and every position asked
        for k in range(-16, -1):                                        # the counts 214B:0018 zeroes; the scripted callee does not
            out.append(f'poke 0791:EA94 {own(k):#x} 0')
    elif tail == 'E022':                                                # every check answered "no message": the substitution is made
        script = [pick([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 5, 0x4001]) for _ in range(200)]
    out.append('script ' + ' '.join(map(str, script)))
    return out


def dead_lines(routine, seed, sp):
    """T70: the ports translated code calls through tables. The match side gets pitch records, a ball and the parent frames of the nested
    procedures; the season stages get the game record, 256 countries, the managers, the fixtures and the group tables."""
    rng = random.Random(seed * 7919 + 70)
    far = DEAD[routine][1]
    first = (sp + (4 if far else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    blob = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    stack = lambda off: SS * 16 + (off & 0xFFFF)
    pick = rng.choice

    def pair(lin):
        j = pick([0, 0, 1, 7, 0x100])
        return (lin >> 4) - j, (lin & 0xF) + 16 * j

    def link(at, lin):
        seg, off = pair(lin)
        out.append(f'mem {ds(at):#x} {word(off)}{word(seg)}')

    def far_word(lin_at, lin):
        seg, off = pair(lin)
        words(lin_at, off)
        words(lin_at + 2, seg)

    countries, managers, players, game, tables, order, fixtures, ball = 0x40000, 0x4E000, 0x52000, 0x58000, 0x60000, 0x64000, 0x70000, 0x5A000
    for at, lin in ((0xA917, countries), (0xA91B, players), (0xA91F, managers), (0xA923, game), (0xA92B, fixtures), (0xA933, tables),
                    (0xA93F, order), (0xA96A, 0x66000)):
        link(at, lin)
    tail = routine.split(':')[1]
    season = routine.startswith('1771:')
    parent = rng.randrange(0x9000, 0x9300) & ~1
    grand = parent + 0x80
    out.append(f'zf {" ".join(str(rng.randrange(2)) for _ in range(pick([2, 3, 5])))}')
    if tail == '11D7' and rng.random() < 0.6:                       # a host with a clock (the new game's) and one without
        out.append(f'clock {rng.randrange(1 << 16)} {rng.randrange(1 << 16)}')

    if season:
        out.append(f'fill {countries:#x} 0xC000 {seed * 2 + 31} full')
        out.append(f'fill {tables:#x} 0x3000 {seed * 2 + 33} {["full", "small", "small"][seed % 3]}')
        out.append(f'fill {fixtures:#x} 0x6000 {seed * 2 + 35} {["full", "small", "small"][seed % 3]}')
        out.append(f'fill {managers:#x} 0x300 {seed * 2 + 37} small')
        for n in range(256):
            at = countries + 0xBF * n
            byte(at + 0x2C, pick([1, 2, 3, 4]))
            byte(at + 0x2E, pick([0x80 + rng.randrange(4), 0x80 + rng.randrange(4), rng.randrange(0x80), rng.randrange(256)]))
            words(at + 0x2F, pick([0, 1, 5, rng.randrange(40), rng.randrange(40), rng.randrange(1 << 16)]))
        for m in range(8):
            blob(managers + 3 * (0x80 + m), [pick([1, 2, 3, 5, 60, 0]), pick([0, 1, 2, 64, 127, 128]), pick([0, 1, 0xFF, 5, 0x80, 0x7F])])
        record = bytearray(rng.randrange(256) for _ in range(0x48))
        count = pick([0, 1, 2, 3, 4])
        record[0] = count
        for m in range(1, 5):
            record[m] = pick([0, 1, 2, 5, 8])
        record[0x28:0x2A] = pick([1, 2, 9, 40, 100, 0x200]).to_bytes(2, 'little')
        record[0x2A:0x2C] = pick([1, 2, 9, 40, 100, 0x200]).to_bytes(2, 'little')
        record[0x2C:0x2E] = pick([1, 2, 9, 40]).to_bytes(2, 'little')
        record[0x38:0x3A] = pick([0, 0, 1, 2]).to_bytes(2, 'little')
        record[0x3C] = pick([1, 2, 2, 3, 6])
        record[0x3D] = pick([1, 1, 2, 2, 3, 4, 4, 0])
        record[0x40] = pick([0, 0, 1])
        blob(game, record)
        for i in range(1, 129):
            byte(ds(0x9BFD + i), i)
        link(0x9B56, ds(0x9BFD))
        for a, c in zip(range(1, 129), rng.sample(range(1, 129), 128)):
            byte(ds(0x9C7E + a), c)
        for k in range(0, 0x80):
            byte(ds(0x9CFF + k), pick([rng.randrange(1, 129), rng.randrange(1, 129), k + 1]))
        # the wide block first: the tables after it lie inside it
        for off, n, values in ((0x0F54, 0x1C0, [1, 2, 3, 4]), (0x1102, 2, [1, 2, 4, 8, 0]), (0x1104, 4, [0, 1, 2, 3, 4]),
                               (0x1106, 2, [0, 1, 6, 12]), (0x10C6, 16, [1, 2, 3, 4]), (0x10D5, 20, [1, 2, 3, 4, 8]),
                               (0x10BC, 24, [1, 2, 3, 4]), (0x10F9, 6, [1, 20, 33, 65, 97]), (0x1087, 0x36, [0, 0, 1, 2, 8])):
            for k in range(n):
                byte(ds(off + k), pick(values))
        for k in range(16):
            byte(ds(0x0F71 + k + 1), pick([1, 2, 3, 4]))
        words(ds(0x6936), pick([1, 9, 40]))
        words(ds(0x6938), pick([1, 9, 40]))
        lo = pick([1, 1, 2, 5, 33])
        if tail == '5EE1':
            link(0x9B56, ds(0x9BFD))
            put(0, parent)
            put(1, lo + pick([0, 1, 3, 9, 31]))
            put(2, lo)
            for i in range(1, 160):                       # points around the order: mostly falling, so that the two scans meet soon
                words(countries + 0xBF * i + 0x2F, pick([rng.randrange(8), rng.randrange(8), rng.randrange(1 << 16)]))
        elif tail in ('602D', '6103', '61F8'):
            put(0, parent)
        elif tail == '6617':
            put(0, pick([0, 0, 1, 1]))
        answers = [0, 0, 1, 1, 2, 3, 4, 5, 7]
        if tail == '63A4':
            answers = [0, 1, 1, 1, 2, 5, 60, 127, 128, 0x7F, 0xFF, 0xFFFF, 0x8000, 0xFF80]
        script = [pick(answers) for _ in range(200)]
        if tail == '6E59' or tail == '74BE':
            script = [pick([0, 1, 2, 5, 17, 33, 100, 128]) for _ in range(200)]
        if tail == '6730' and rng.random() < 0.3:    # some answers with bit 15: the sign extension of the two draws of each swap takes both arms
            script = [v | 0x8000 if rng.random() < 0.1 else v for v in script]
    else:
        out.append(f'fill {players:#x} 0xA30 {seed * 2 + 39} full')
        out.append(f'fill {countries:#x} 0x600 {seed * 2 + 41} full')
        record = bytearray(rng.randrange(256) for _ in range(0x48))
        record[0x3F] = pick([0, 1, 2, 7])
        record[0x40] = pick([0, 1])
        blob(game, record)
        holder = rng.randrange(1, 23)
        x, y = pick([0, 1, 0xFF, 2, 0xFE, rng.randrange(256)]), pick([0x25, 0xDB, 0x26, 0x24, 0, rng.randrange(256)])
        slots = []
        for slot in range(24):
            data = bytearray(rng.randrange(256) for _ in range(0x16))
            data[0:2] = bytes([pick([x, rng.randrange(256)]), pick([0x25, 0xDB, 1, 0xFF, 0, rng.randrange(256)])])
            data[6] = slot
            data[0xD:0xF] = rng.randrange(1, 100).to_bytes(2, 'little')
            data[0x10] = pick([0, 0, 1, 2, 40])
            data[0x12:0x14] = pick([0, 5, 30, 0xFFF0]).to_bytes(2, 'little')
            slots.append(data)
        same = pick([0, 1])
        subject = pick([holder, holder, rng.randrange(1, 23)])
        if subject != holder and same:
            slots[subject][0:2] = slots[holder][0:2]
        data = slots[subject]
        data[7] = pick([6, 0xFA, 0, 3, 0xFD, 1, rng.randrange(256)])
        data[8] = pick([0, 5, 0xFB, 1, rng.randrange(256)])
        for slot, data in enumerate(slots):
            blob(ds(0x80E8 + 0x16 * slot), data)
        record_at = ds(0x80E8 + 0x16 * subject)
        byte(ds(0x830B), holder)
        for at, values in ((0x8302, [0, 0, 1]), (0x8303, [0, 1]), (0x8323, [0, 1]), (0x8324, [0, 0, 1]), (0x8325, [0, 1, 1, 1]),
                           (0x8326, [0, 0, 0, 1]), (0x830E, [0, 0, 1]), (0x7C39, [0, 0, 0, 1]), (0xC1F, [0, 1, 1]), (0x9B3C, [0, 0, 1, 2, 3]),
                           (0x9B3D, [0, 0, 1, 2, 3]), (0x8311, [subject, holder, 5]), (0x8312, [subject, holder, 16]),
                           (0x82F6, [0, 1, 0xFF, 2, 0xFE, x]), (0x82F7, [0x25, 0xDB, 0x26, 0x24, y]),
                           (0x8315, [0, 1, 0xFF, 5, 0xFB, 0x19, 0xE7, 0x1A, 0x20, data[0], data[0]]),
                           (0x8316, [1, 0xFF, 5, 0xFB, 0x19, 0xE7, 0x1A, 0x20, 0x60, 0xA0, 0]), (0x7920, [1]), (0x7921, [0xFF]),
                           (0x668, [0]), (0x669, [11])):
            byte(ds(at), pick(values))
        if rng.random() < 0.3:
            byte(ds(0x668), 11)
            byte(ds(0x669), 0)
        if rng.random() < 0.4:
            words(ds(0x8315), int.from_bytes(bytes(slots[subject][0:2]), 'little'))
        for k in range(8):
            byte(ds(0x7F4 + k), pick([0, 1, 2, 3, 4, 5]))
        for k in range(24):
            byte(ds(0x812 + k), pick([0, 1, 2, 0xFF, 0xFE]))
        for at in (0x820, 0x822, 0x84E, 0x850):
            words(ds(at), rng.randrange(1 << 16))
        words(ds(0x8300), pick([0, 5, 400, 0xFFFF]))

        def frame_pointer(at, lin):
            far_word(stack(at + 6), lin)

        zeros = [0, 0, 0, 0, 0, 0, 1, 1, 0x100, 0x101]
        generic = [0, 0, 1, 1, 2, 3, 5, 0xD, 0xFF, 0x100, 0x101, 0x7FFF, 0x8000, 0xFFFF]
        script = [pick(generic) for _ in range(200)]
        if tail in ('539F', '5474', '5513'):
            put(0, parent)
            words(stack(parent + 4), grand)
            frame_pointer(grand, record_at)
        elif tail in ('5565', '74C2'):
            put(0, parent)
            frame_pointer(parent, record_at)
        elif tail in ('6240', '69BD', '7069', '7621', '73BA'):
            seg, off = pair(record_at)
            put(0, off)
            put(1, seg)
        elif tail == '72F2':
            put(0, parent)
            frame_pointer(parent, record_at)
        if tail == '539F':                                           # both coins and the near test failing: the plain foul line
            script = [pick([0, 0, 0, 1]) for _ in range(200)]
        elif tail == '59B3' and rng.random() < 0.6:                  # the ball at the post, dead centre or beside it
            byte(ds(0x82F6), pick([0, 0, 1, 0xFF]))
            byte(ds(0x82F7), pick([0x25, 0xDB]))
            words(ds(0x8300), pick([5, 400]))
            byte(ds(0x8325), 1)
            script = [pick([0, 0, 0, 1]) for _ in range(200)]
        elif tail == '5565':
            script = [pick(zeros) for _ in range(200)]
            script[0] = pick([0, 1, 1])
            script[4] = pick([1, 0xFF, 0])
            byte(record_at + 1, pick([1, 0xFF, 0, 5]))
        elif tail == '7621':
            script = [pick([0, 1, 1, 1, 1, 0xFF, 3, 7, 8, 9, 12]) for _ in range(200)]
            script[0] = pick([0, 0, 0, 1])
            script[2] = pick([script[2], 0, 0])
            if rng.random() < 0.6:                                   # the ball's two signed bytes near the middle, deep enough to place
                byte(ds(0x8315), pick([0, 1, 0xFF, 5, 0xFB, 8, 0xF8, 3]))
                byte(ds(0x8316), pick([0x19, 0x18, 0x12, 0xE8, 0xEE, 0x1A, 0x20, 0x60, 0xA0]))
                script[0] = 0
                script[1] = pick([1, 1, 0xFF])
            if rng.random() < 0.75:                                  # most players are not the holder: the holder goes to 74C2
                byte(ds(0x830B), subject % 22 + 1)
            if rng.random() < 0.2:                                   # the player already level with the ball
                byte(ds(0x8315), slots[subject][7])
            if rng.random() < 0.3:
                script = [pick([0, 0, 1, 0xFF, 7]) for _ in range(200)]
                script[0] = 0
        elif tail == '74C2':
            byte(record_at + 1, pick([0x25, 0xDB, 0x25, 0x24]))
            other = ds(0x80E8 + 0x16 * 1)
            byte(other + 1, pick([0x25, 0xDB, 0x25]))
            byte(ds(0x80E8 + 0x16 * 12) + 1, pick([0x25, 0xDB, 0x25, 0x10]))
            script = [pick([1, 1, 1, 0, 0, 0x100, 5]) for _ in range(200)]
        elif tail == '6240':
            script = [pick([0, 1, 1, 0xFF, 0, 1, 5]) for _ in range(200)]
        elif tail == '0572':
            put(0, parent)
            byte(stack(parent + 4), pick([0, 1]))
            byte(stack(parent + 6), pick([0, 0, 1]))
            script = [pick([0, 1, 1, 1, 0x100, 5]) for _ in range(200)]
        elif tail == '83A2':
            state = bytearray(rng.randrange(256) for _ in range(0x16))
            state[0] = pick([0, 1, 0xFF, 2, 0xFE, rng.randrange(256)])
            state[1] = pick([0, 0x25, 0x26, 0x27, 0xDA, 0xD9, rng.randrange(256)])
            state[6] = pick([0, 1, 0xFF, rng.randrange(256)])
            state[8] = pick([0, 1, 0xFF, rng.randrange(256)])
            state[0xA:0xC] = pick([0, 0, 1, 5]).to_bytes(2, 'little')
            state[0xD] = pick([0, 1, 1])
            blob(ball, state)
            seg, off = pair(ball)
            put(0, off)
            put(1, seg)
            script = [pick([0, 0, 0, 1, 2, 3, 0xFF, 0x100, 0x101]) for _ in range(200)]
        elif tail == '20E3':
            one, other = rng.sample(range(6), 2)
            words(ds(0x9B34), one)
            words(ds(0x9B36), other)
            words(ds(0x9978), rng.randrange(1, 100))
            words(ds(0x9982), rng.randrange(1, 100))
            for k in range(8):
                byte(ds(0x764 + k), rng.randrange(12))
            script = [pick([0, 0, 1, 1, 2, 5, 11, 12, 13, 40, 0x100]) for _ in range(200)]
    out.append('script ' + ' '.join(map(str, script)))
    return out


# T71: per screen port, from the instruction comments of the oracle's port: the constants it compares with, the data-segment operands it
# tests (address, width) and the return sites of its calls (address: (constants, operands, return sites))
SCREEN_STEER = {'000E:68A4': ([278], [],
               ['000E:68AE', '000E:68C4', '000E:68D0', '000E:68DC', '000E:68FC', '000E:690A', '000E:6924', '000E:692E', '000E:6931', '000E:6941',
                '000E:694B', '000E:6958', '000E:6964']),
 '000E:715E': ([0, 262], [(43698, 1)], ['000E:71C1', '000E:71DD', '000E:71EE', '000E:7206', '000E:7218']),
 '000E:721E': ([0, 2], [], ['000E:723F']),
 '000E:724A': ([0, 1, 290], [(39747, 2)],
               ['000E:72A6', '000E:72BE', '000E:72CE', '000E:72E8', '000E:72EB', '000E:72F5', '000E:7315', '000E:7327', '000E:732C', '000E:737B',
                '000E:7386', '000E:73A5', '000E:73B3', '000E:73CC', '000E:73E0', '000E:73EA', '000E:740F', '000E:741D', '000E:7435']),
 '000E:7439': ([0, 1, 2, 3, 4, 5, 6, 13, 32, 84, 116, 159, 160, 161, 162, 165, 168, 174, 175, 264], [(176, 2), (183, 1), (43382, 1)],
               ['000E:744F', '000E:7454', '000E:7463', '000E:7472', '000E:7481', '000E:749F', '000E:74C1', '000E:74C4', '000E:7550', '000E:7564',
                '000E:758E', '000E:75B7', '000E:75CC', '000E:75D1', '000E:75DF', '000E:7625', '000E:7667', '000E:7682', '000E:768D', '000E:76CF',
                '000E:76E0', '000E:771F', '000E:772D', '000E:7788', '000E:77AC', '000E:77C2', '000E:77D6', '000E:77F6', '000E:7805', '000E:7810',
                '000E:781B']),
 '0791:B19D': ([0, 1, 6], [], ['0791:B1DF', '0791:B1F1', '0791:B213', '0791:B225', '0791:B244', '0791:B256']),
 '0791:D733': ([0, 1, 15, 22, 54], [(33020, 1), (33547, 1), (33561, 1), (33563, 2), (39485, 1), (39740, 2)],
               ['0791:D753', '0791:D773', '0791:D78E', '0791:D79D', '0791:D7B7', '0791:D7E7', '0791:D7F6', '0791:D830', '0791:D83F', '0791:D8ED',
                '0791:D97C', '0791:D9B0', '0791:D9F9', '0791:DA30', '0791:DA66', '0791:DA6F', '0791:DADC', '0791:DAE5', '0791:DAEE', '0791:DAF1',
                '0791:DAF4']),
 '1771:09A0': ([0, 32, 272], [],
               ['1771:09BF', '1771:09EB', '1771:09F8', '1771:0A06', '1771:0A22', '1771:0A34', '1771:0A39', '1771:0A6A', '1771:0A7B', '1771:0A9C']),
 '1771:101A': ([0, 128, 274], [], ['1771:103E', '1771:1054', '1771:1088', '1771:10A4', '1771:10AE', '1771:10B3', '1771:10DC']),
 '1771:1934': ([2, 16], [], ['1771:1949', '1771:1975']),
 '1771:1A7D': ([0], [], ['1771:1AA5']),
 '1771:1C85': ([32, 272], [], ['1771:1CCF', '1771:1D0C', '1771:1D2D', '1771:1D37', '1771:1D41', '1771:1D4F']),
 '1771:1D5C': ([0, 1, 2, 4, 10, 20, 128, 418], [],
               ['1771:1D88', '1771:1D97', '1771:1DA6', '1771:1DB5', '1771:1E05', '1771:1E22', '1771:1EAC', '1771:1EBD', '1771:1EE6', '1771:1F1D',
                '1771:1F27', '1771:1F38', '1771:1F64', '1771:1F75', '1771:1F8E', '1771:1F9F', '1771:1FB8', '1771:1FC9', '1771:1FE2', '1771:1FF3',
                '1771:200C', '1771:201D', '1771:2031', '1771:2042', '1771:20CD', '1771:2119', '1771:218C', '1771:219D', '1771:21C9', '1771:21DA',
                '1771:2206', '1771:2217', '1771:2243', '1771:2254', '1771:2272', '1771:22B0', '1771:22B7', '1771:22DB', '1771:22FE', '1771:230B',
                '1771:234E', '1771:23A5', '1771:23AF', '1771:23BE', '1771:23D2', '1771:23E9', '1771:23FD', '1771:242E', '1771:2451', '1771:2458',
                '1771:247C', '1771:249F', '1771:24AC', '1771:24EF', '1771:2546', '1771:2550', '1771:255F', '1771:2573', '1771:258A', '1771:259E',
                '1771:25CA', '1771:25DF', '1771:25E4']),
 '1771:25EA': ([0, 4, 128], [], []),
 '1771:26B9': ([0, 1, 2, 3, 4, 13, 16, 27, 32, 48, 49, 51, 77, 83, 84, 113, 160, 161, 168, 171, 172, 173, 174, 175, 176, 177, 178, 182, 264],
               [(3508, 2), (3510, 1), (43382, 1)],
               ['1771:26E3', '1771:2707', '1771:2726', '1771:2755', '1771:2764', '1771:2779', '1771:2797', '1771:27B1', '1771:27C4', '1771:27DB',
                '1771:27F2', '1771:2809', '1771:2825', '1771:2835', '1771:283C', '1771:2853', '1771:2866', '1771:287C', '1771:2895', '1771:28B8',
                '1771:28DB', '1771:28F0', '1771:28F5', '1771:28FE', '1771:29E4', '1771:29F7', '1771:2A11', '1771:2A42', '1771:2A5C', '1771:2A88',
                '1771:2AC1', '1771:2AF7', '1771:2B31', '1771:2B9E', '1771:2BE7', '1771:2C06', '1771:2C19', '1771:2C2C', '1771:2C5D', '1771:2C68',
                '1771:2CE5', '1771:2D06']),
 '1771:2D15': ([0, 12], [], ['1771:2D55', '1771:2D73', '1771:2DC5', '1771:2E05', '1771:2E09']),
 '1771:78BA': ([2, 36], [], ['1771:791E']),
 '1771:793F': ([1, 4], [(39782, 2)], ['1771:7972', '1771:7A70']),
 '1771:7A9A': ([0, 254, 256], [(39782, 2)], ['1771:7AAE', '1771:7B04', '1771:7B0E', '1771:7B13', '1771:7B5A', '1771:7B69', '1771:7B6F']),
 '1771:7BA2': ([0, 1, 13, 24, 27, 254, 255], [(43382, 1)],
               ['1771:7C29', '1771:7C38', '1771:7C47', '1771:7C69', '1771:7C78', '1771:7C8C', '1771:7CB2', '1771:7CCD', '1771:7CED', '1771:7D07',
                '1771:7D1D', '1771:7D66', '1771:7D85', '1771:7D9A', '1771:7D9F', '1771:7DC6', '1771:7E15', '1771:7E3B']),
 '1771:9873': ([], [], ['1771:98BE']),
 '1771:98C4': ([0, 4, 9, 13, 20], [], ['1771:994F', '1771:999D', '1771:99C5', '1771:99FB', '1771:9A32', '1771:9A3C']),
 '214B:0D90': ([2, 61440], [], ['214B:0DB9']),
 '214B:0E41': ([0, 256], [], ['214B:0E5E', '214B:0E8C', '214B:0EC8', '214B:0EE1', '214B:0F49', '214B:0FA5', '214B:0FAF']),
 '214B:0FB5': ([0, 256], [(31268, 1)], ['214B:100C', '214B:1025']),
 '214B:1086': ([0, 1, 7, 8, 25, 27, 32, 126, 171, 174, 175, 176, 182, 183, 215, 216, 774], [(31268, 1), (43382, 1)],
               ['214B:10B0', '214B:10C4', '214B:10E2', '214B:10F8', '214B:1107', '214B:110B', '214B:1127', '214B:112B', '214B:114C', '214B:1152',
                '214B:1160', '214B:117A', '214B:117F', '214B:1189', '214B:11B2', '214B:11D3', '214B:11EE', '214B:125C', '214B:12FB', '214B:1311',
                '214B:1343', '214B:1360'])}


SCREEN_STRINGS = {'000E:721E': 1, '1771:1C85': 1, '214B:1086': 4}    # the first of the two argument words


# the locals (BP - N) each tests: a nested procedure writes some of them, which the scripted callee does not
SCREEN_LOCALS = {'000E:715E': [2], '000E:721E': [1], '000E:7439': [2], '0791:B19D': [1, 3], '0791:D733': [2, 4, 38, 42, 44, 45, 46], '1771:09A0': [14, 15, 16], '1771:101A': [16, 18], '1771:1934': [2], '1771:1C85': [10], '1771:1D5C': [2, 4, 6, 8, 10, 12, 13, 14], '1771:25EA': [2, 4], '1771:26B9': [1, 2, 3, 5, 7], '1771:2D15': [2], '1771:78BA': [2], '1771:793F': [2], '1771:7BA2': [4, 6, 8, 10, 11, 12], '1771:98C4': [2, 4, 6, 8], '214B:0D90': [2], '214B:1086': [2, 4, 517]}


def screens_lines(routine, seed, sp):
    """T71: extra case lines for the listing ports of the new game's screens and two of quick, in a stream of their own: the data segment,
    what its far pointers hold, the arguments, a caller's frame and the scripted answers, keys and flags."""
    rng = random.Random(seed * 15013 + 71)
    first = (sp + (4 if SCREENS[routine][1] else 2)) & 0xFFFF
    arg = lambda k: SS * 16 + ((first + 2 * k) & 0xFFFF)
    word = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    ds = lambda off: DS_LINEAR + off
    out = []
    put = lambda k, v: out.append(f'mem {arg(k):#x} {word(v)}')
    words = lambda lin, v: out.append(f'mem {lin:#x} {word(v)}')
    pick = rng.choice

    def link(at, lin):
        j = pick([0, 0, 1, 7, 0x100])
        out.append(f'mem {ds(at):#x} {word((lin & 0xF) + 16 * j)}{word((lin >> 4) - j)}')

    constants, operands, rets = SCREEN_STEER[routine]
    near = sorted({(v + d) & 0xFFFF for v in constants for d in (-1, 0, 0, 0, 1)} | {0, 1, 2})
    pointers = (0x9B56, 0x9B68, 0x9B74, 0x9B78, 0xA917, 0xA91B, 0xA91F, 0xA923, 0xA927, 0xA92B, 0xA92F, 0xA937, 0xA93B, 0xA96A, 0xA96E, 0xA972)
    tested = [(at, width) for at, width in operands if not any(p <= at < p + 4 for p in pointers)]
    out.append(f'fill {ds(0):#x} 0xA900 {seed * 2 + 51} {["sparse", "small", "full"][seed % 3]}')      # first: what follows lies inside it
    for at, width in tested:
        v = pick(near)
        out.append(f'mem {ds(at):#x} ' + (word(v) if width == 2 else f'{v & 0xFF:02x}'))
    for n, at in enumerate(pointers):
        region = 0x40000 + 0x2000 * n
        out.append(f'fill {region:#x} 0x2000 {seed * 2 + 61 + 2 * n} {pick(["sparse", "small", "full"])}')
        if rng.random() < 0.5:                                   # the first records hold the values the routine looks for
            values = [v & 0xFF for v in near] + [0, 1, 0x20, 0xFE, 0xFF]
            out.append(f'mem {region:#x} ' + bytes(pick(values) for _ in range(0x400)).hex())
        link(at, region)
    below = max(0, sp - 0x800)                                   # what a local holds when only a callee would have written it
    if sp > below:
        out.append(f'fill {SS * 16 + below:#x} {sp - below:#x} {seed * 2 + 49} {pick(["sparse", "small", "full"])}')
    words(0x46C, rng.randrange(1 << 16))                         # the BIOS tick count, read through segment 0
    parent = rng.randrange(0x9000, 0x9100) & ~1
    for off in range(-0x40, 0x20, 2):
        words(SS * 16 + ((parent + off) & 0xFFFF), pick([0, 1, 1, 2, 3, 5, 8, rng.randrange(1 << 16)]))
    put(0, pick([parent, parent, 0, 1, 2, 3, 4, 5, pick(near)]))
    for k in range(1, 8):
        put(k, pick([0, 1, 1, 2, 3, 4, 5, 8, 20, 0x100, pick(near), pick(near), rng.randrange(1 << 16)]))
    low = [v for v in near if v < 256]
    if tested and rets:                                          # a key or a flag written at a return, so that menus take each arm and end
        for ret in rets:
            if rng.random() < 0.5:
                at, _ = pick(tested)
                values = [pick(low) for _ in range(pick([1, 2, 4, 7]))] + [pick([27, 27, 13, 0, 1])]
                out.append(f'poke {ret} {ds(at):#x} ' + ' '.join(map(str, values)))
    if routine in SCREEN_STRINGS:                                # an argument that is a far pointer to a string, with blanks in it
        k = SCREEN_STRINGS[routine]
        text = 0x60000 + 2 * rng.randrange(8)
        out.append(f'mem {text:#x} ' + bytes(pick([0x20, 0x20, 65, 66, 97, 0, 46]) for _ in range(0x60)).hex())
        put(k, text & 0xF)
        put(k + 1, text >> 4)
    if routine in SCREEN_LOCALS and rets:                       # a caller's local written at a return, as a nested procedure does
        for ret in rets:
            if rng.random() < 0.25:
                lin = SS * 16 + ((sp - 2 - pick(SCREEN_LOCALS[routine])) & 0xFFFF)
                out.append(f'poke {ret} {lin:#x} ' + ' '.join(str(pick(low)) for _ in range(pick([1, 2, 3, 5]))))
    out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(pick([2, 3, 5]))))
    out.append('polls ' + ' '.join(str(pick([0, 0, 1])) for _ in range(pick([3, 5, 8]))) + ' 1')
    out.append('kitkeys ' + ' '.join(str(pick(low + [13, 27, 32, 8, 65, 72, 80])) for _ in range(12)))
    plain = [0, 0, 1, 1, 2, 3, 5, 8, 13, 27, 32, 0x100, 0x101, 0xFF, 0xFFFF]
    mode = seed % 4                                              # mostly small answers; else the constants the routine compares with
    script = [pick(plain if mode < 2 else near if mode == 2 else plain + near) for _ in range(200)]
    script = screens_aim(routine, seed, script, out, ds, put, parent)
    out.append('script ' + ' '.join(map(str, script)))
    return out


def screens_aim(routine, seed, script, out, ds, word_arg, parent):
    """T71: the paths that 500 cases of the streams above left rare or unreached, each a conjunction: for half the seeds of those routines,
    record bytes and data words that agree with each other (lines appended to `out`, later than what they overwrite), answers that hold the
    keys the menu looks for, or those keys written where it reads them. A stream of its own, so no other routine's cases change."""
    if routine not in ('000E:724A', '000E:7439', '1771:1D5C', '1771:26B9', '1771:7BA2', '214B:0E41', '214B:1086'):
        return script
    aim = random.Random(seed * 15013 + 72)
    if aim.random() < 0.5:
        return script
    pick = aim.choice
    put = lambda lin, data: out.append(f'mem {lin:#x} {bytes(data).hex()}')
    a91f, a923, a92b = (0x40000 + 0x2000 * n for n in (6, 7, 9))    # the regions screens_lines links these far pointers to
    records = lambda first, third, sixth: b''.join(bytes([pick(first), aim.randrange(256), pick(third), aim.randrange(256),
                                                          aim.randrange(256), aim.randrange(256), pick(sixth), 0]) for _ in range(64))
    if routine == '000E:724A':                  # 73F4: the word of a record equals the byte the record index picks in the second table
        index, value = aim.randrange(8), aim.randrange(1, 0x80)
        put(a923 + 1, [index])
        put(a91f + 3 * (index + 0x80), [value])
        put(ds(0x9B43), [pick([1, 2, 3, 5]), 0])
        put(a92b, records([0, 1, 0xFF], [1, 1, 1, 0, 2], [value, value, value ^ 1]))
    elif routine == '000E:7439':                # Enter in each of the menu's five rows, and answers that are 0 twice in a row
        put(ds(0xB0), [pick([1, 2, 3, 4, 5, 5, 5]), 0])
        script = [pick([13, 13, 13, 0, 0, 0, 0x100, 1, 5]) for _ in script]
    elif routine == '1771:1D5C':                # 232C, 24CD: a table word above the one the loop compares it with
        put(ds(0x6D18), b''.join(pick([0, 1, 0x7FFF, 0xFFFE, 0xFFFF]).to_bytes(2, 'little') for _ in range(0x100)))
    elif routine == '1771:26B9':                # 293D: the word at 0xDB4 reaching 0x10 itself, in steps of 0x10
        put(ds(0xDB4), [pick([0x10, 0x20, 0x20, 0x30, 0x0F]), 0])
        put(ds(0xDB6), [pick([0, 1, 1, 2])])
    elif routine == '1771:7BA2':                # 7CF6, 7E21, 7E35: a record that starts with 0xFF and whose third byte is 0 or 1
        put(a92b, records([0xFF, 0xFF, 0xFE, 0], [1, 1, 0, 0, 2], [0, 1, 2]))
    elif routine == '214B:0E41':                # 0E9A: the caller's string (a far pointer at its +0xE) 0, 1 or 2 characters long
        text = 0x60000 + 2 * aim.randrange(8)
        put(text, [pick([0, 1, 1, 2]), 65, 66])
        word_arg(0, parent)
        put(SS * 16 + ((parent + 0xE) & 0xFFFF), (text & 0xF).to_bytes(2, 'little') + (text >> 4).to_bytes(2, 'little'))
    else:                                       # 214B:1086
        text = 0x60000 + 2 * aim.randrange(8)
        if aim.random() < 0.5:                  # 122E: right to the end of a short string that ends in a blank, then left
            length = aim.randrange(1, 5)
            chars, width = [pick([65, 66, 97]) for _ in range(length - 1)] + [0x20], 40     # the field is wider than the string
            keys = [0xAF] * (length - 1) + [0xD7] + [0xAF] * length + [0xAE, pick([0xAE, 0xAF, 27, 13]), 27, 13]  # 0xD7: 127B, a word left
        else:                                   # 12A9, 12CC: 0xD8, a word right, onto the last character and the last column;
            length = aim.randrange(4)           # 1210, 12C2: a field 0 wide, where 0xB0 puts the cursor at 0
            chars, width = [65] * length, pick([0, length, 40])
            keys = [0xD8, 0xD8, 0xB0, 0xAE, 0xD8, 27, 13]
        put(text, [length] + chars)
        word_arg(3, width)                      # [bp+0xc]
        word_arg(4, text & 0xF)
        word_arg(5, text >> 4)
        out.append(f'poke 214B:112B {ds(0xA976):#x} ' + ' '.join(map(str, keys)))
    return script


def match_lines(routine, seed, sp):
    """T72: extra case lines for the ports that run and settle a match, in a stream of their own: the data segment, what its far pointers
    hold, the flags each routine branches on (and, for the loops and the calls in between, the bytes a callee changes), the arguments."""
    rng = random.Random(seed * 15013 + 73)
    first = (sp + (4 if MATCH[routine][1] else 2)) & 0xFFFF
    out = []
    pick = rng.choice
    ds = lambda off: DS_LINEAR + off
    le = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    byte = lambda off, values: out.append(f'mem {ds(off):#x} {pick(values) & 0xFF:02x}')
    words = lambda off, values: out.append(f'mem {ds(off):#x} {le(pick(values))}')
    arg = lambda k, v: out.append(f'mem {SS * 16 + ((first + 2 * k) & 0xFFFF):#x} {le(v)}')
    poke = lambda ret, off, values: out.append(f'poke {ret} {ds(off):#x} ' + ' '.join(map(str, values)))

    for at, length in ((0, 0x1200), (0x6000, 0x4B00)):              # the two stretches of the data segment these routines read; small, since
        out.append(f'fill {ds(at):#x} {length:#x} {seed * 2 + 51 + at} {["sparse", "small", "full"][seed % 3]}')     # filling memory is the slow part
    regions = {}
    for n, at in enumerate((0x9B56, 0x9B68, 0x9B6C, 0x9B70, 0x9B74, 0x9B78, 0x7C2A, 0xA917, 0xA91B, 0xA91F, 0xA923, 0xA927, 0xA92B,
                            0xA96A, 0xA96E, 0xA972, 0xA978)):
        region, j = 0x40000 + 0x2000 * n, pick([0, 0, 1, 7, 0x100])
        regions[at] = region
        out.append(f'fill {region:#x} 0x800 {seed * 2 + 61 + 2 * n} {pick(["sparse", "small", "full"])}')
        out.append(f'mem {ds(at):#x} {le((region & 0xF) + 16 * j)}{le((region >> 4) - j)}')
    below = max(0, sp - 0x800)
    if sp > below:
        out.append(f'fill {SS * 16 + below:#x} {sp - below:#x} {seed * 2 + 49} {pick(["sparse", "small", "full"])}')
    for k in range(6):
        arg(k, pick([0, 0, 1, 2, rng.randrange(1 << 16)]))
    flag = [0, 0, 1]
    for off in (0x9A3E, 0x80FD, 0x9B55, 0x7C37, 0x7C36, 0x0C1E):
        byte(off, flag)
    byte(0x831A, [0, 0, 1, 0xFF])
    for off in (0x9B3C, 0x9B3D):
        byte(off, [0, 1, 1, 2, 0x80, 0xFF])

    if routine == '0791:970C':                   # the sub-tick, the tenths, the minute, the flag at 0x8326, the wanted minute
        byte(0x8325, [0, 1, 1, 1, 1])
        words(0x831D, [0, 0, 0, 1, 5])
        left = pick([0, 1, 2, 0x2D, 0x2E, 0x7F, 0x80, 0xFFFF])
        out.append(f'mem {ds(0x831B):#x} {le(left)}')
        words(0x8321, [0, 0, 1, -left, -left, 0xFFFF])
        byte(0x8319, [left - 1, left - 1, left, 0x2D, 0, 0x80, 0xFF])
        words(0x831F, [0, 1, 0x7F, 0x80, 0x81, 0xFFFF])
    elif routine == '0791:97D0':                 # [bp+4] and DS:0C20 keep the loop going past a half that is over
        byte(0x0C20, [0, 0, 1])
        arg(0, pick([0, 0, 1, 0x100, 0x101]))
        if rng.random() < 0.5:
            poke(pick(['0791:980E', '0791:9828']), 0x9A3E, [pick(flag) for _ in range(4)])
        if rng.random() < 0.5:
            poke('0791:9828', 0x0C20, [1, 1, 0])
    elif routine == '0791:983F':
        if rng.random() < 0.3:
            poke('0791:987F', 0x9A3E, [pick(flag)])
    elif routine == '0791:98C4':
        for off in (0x0668, 0x0669):
            byte(off, [0, 1, 11, 0xFF])
    elif routine == '0791:998C':
        for off in (0x0668, 0x0669, 0x0667):
            byte(off, [0, 1, 11, 0xFF])
        for off in (0x9B34, 0x9B36, 0x9B32):
            words(off, [0, 1, 2, 0x10, 0xFFFF])
    elif routine == '0791:9A32':                 # energies around the set {1..30}; the keys the board takes
        byte(0xA977, [0, 13, 27, 32])
        out.append(f'mem {regions[0xA91B]:#x} ' + bytes(pick([0, 1, 29, 30, 31, 0xFE, 0xFF]) for _ in range(0x1000)).hex())
        for j in range(1, 23):
            words(0x80E8 + j * 0x16 + 0xD, [j, j + 1, 0, 40, 0xFFFF])
    elif routine == '0791:F098':                 # the parent frame's fixture record; the goals the callees leave
        parent = rng.randrange(0x9000, 0x9100) & ~1
        arg(0, parent)
        record, j = 0x60000 + 2 * rng.randrange(8), pick([0, 1, 7])
        out.append(f'mem {SS * 16 + ((parent + 6) & 0xFFFF):#x} {le((record & 0xF) + 16 * j)}{le((record >> 4) - j)}')
        for ret, off in (('0791:F0A7', 0x9B3C), ('0791:F117', 0x9B3C), ('0791:F117', 0x9B3D), ('0791:F17C', 0x9B3D)):
            if rng.random() < 0.6:
                poke(ret, off, [pick([0, 1, 2, 3])])
        if rng.random() < 0.5:
            v = pick([0, 1, 2])
            out.append(f'mem {ds(0x9B3C):#x} {v:02x}{v:02x}')
        if rng.random() < 0.4:
            poke('0791:F0A7', 0x7C36, [1])
    elif routine in ('0791:9B0C', '0791:9B5B'):
        for off in (0x0668, 0x0669, 0x0667):
            byte(off, [0, 1, 11, 0xFF])
    elif routine == '0791:0C65':                 # the replay question: asked (and refused) only when the record's byte +0x41 is set
        out.append(f'mem {regions[0xA923] + 0x41:#x} {pick(flag):02x}')
        byte(0x0C1E, [0, 1, 1, 1])
    elif routine == '1771:5BF6':
        out.append(f'mem {regions[0xA923] + 0x3C:#x} {pick([0, 4, 5, 6, 0xFF]):02x}')
    elif routine == '1771:7812':                 # [bp+0xA] the fixture, [bp+8] the row, [bp+6] the column
        fixture, j = 0x60000 + 2 * rng.randrange(8), pick([0, 1, 7])
        out.append(f'mem {fixture:#x} {pick([0xFE, 0xFE, 0, 0x7E, 0x7F, 0xFF]):02x}{rng.randrange(256):02x}{pick([0, 0, 1, 2, 0xFF]):02x}')
        arg(2, (fixture & 0xF) + 16 * j)
        arg(3, (fixture >> 4) - j)
        arg(0, pick([0, 1, 40, 0xFFF0]))
        arg(1, pick([0, 1, 20, 0xFF]))

    small = None
    if routine in ('23E4:0787', '23E4:12F6', '235C:000B'):
        match_library(routine, rng, out, arg)
    if routine in MATCH_SQUADS:
        small = match_squads(routine, rng, out, regions, arg, poke, byte, words)
    out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(pick([2, 3, 5, 7]))))
    out.append('polls ' + ' '.join(str(pick([0, 0, 1])) for _ in range(pick([3, 5]))) + ' 1')
    out.append('kitkeys ' + ' '.join(str(pick([0, 13, 27, 32])) for _ in range(6)))
    plain = [0, 0, 1, 1, 2, 3, 5, 13, 27, 0x80, 0xFF, 0x100, 0x101, 0xFFFF, rng.randrange(1 << 16)]
    out.append('script ' + ' '.join(str(pick(small if small and rng.random() < 0.9 else plain)) for _ in range(200)))
    return out


def match_library(routine, rng, out, arg):
    """T72: the two string routines and the interrupt."""
    pick = rng.choice
    at = lambda: 0x60000 + 0x400 * rng.randrange(8) + rng.randrange(16)
    where = lambda lin: (lin & 0xF, lin >> 4)
    text = lambda lin, n: out.append(f'mem {lin:#x} ' + bytes([n] + [rng.randrange(32, 127) for _ in range(n)]).hex())
    if routine == '23E4:0787':                              # args: index, max, s (offset, segment), src (offset, segment)
        s, src = at(), at() + 0x2000
        n, m = pick([0, 1, 2, 5, 20, 100, 200, 255]), pick([0, 1, 2, 5, 20, 100, 200])
        text(s, n)
        text(src, m)
        words = [pick([0, 1, 2, n, n + 1, n + 2, max(n - 1, 0), 0x8000, 0xFFFF, 300]), pick([0, 1, 10, 100, 255, 256, 0x1FF]),
                 *where(s), *where(src)]
    elif routine == '23E4:12F6':                            # args: max, s (offset, segment), width, the long (low, high)
        dest = at()
        value = pick([0, 1, 9, 10, 99, 100, 65535, 65536, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0xFFFF0000, rng.randrange(1 << 32),
                      rng.randrange(1000)])
        words = [pick([0, 1, 2, 3, 10, 20, 255]), *where(dest), pick([0, 1, 2, 5, 12, 40, 255, 300, 0x8000, 0xFFFF]),
                 value & 0xFFFF, value >> 16]
    else:                                                   # args: the register record (offset, segment), the interrupt number
        record = at()
        out.append(f'mem {record:#x} ' + bytes(rng.randrange(256) for _ in range(18)).hex())
        out.append(f'fill 0 0x400 {rng.randrange(1 << 20)} full')
        words = [*where(record), pick([0x10, 0x21, 0x33, 0, 0xFF, rng.randrange(256)])]
    for k, w in enumerate(words):
        arg(k, w)


def match_squads(routine, rng, out, regions, arg, poke, byte, words):
    """T72: a fixture record, the country records' squad words and the player records they name; per routine, its arguments. Returns the
    values the scripted answers are mostly drawn from."""
    pick = rng.choice
    ds = lambda off: DS_LINEAR + off
    le = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    countries, players = regions[0xA917], regions[0xA91B]
    used = [0, 1, 2, 3, 5]
    home, away = pick(used), pick(used)
    for c in used:
        squad = [pick([0, 1, 2, 3]) if rng.random() < 0.15 else rng.randrange(1, 40) for _ in range(20)]
        out.append(f'mem {countries + 0xBF * c:#x} ' + ''.join(le(w) for w in squad))
        out.append(f'mem {countries + 0xBF * c + 0x2C:#x} {pick([0, 1, 7, 0xFF]):02x}')
        out.append(f'mem {countries + 0xBF * c + 0x3B:#x} ' + bytes(pick([0, 0, 1, 2, 3, 0x7F, 0xFF]) for _ in range(0x84)).hex())
    role = lambda: pick([0, 1, 1, 2, 2, 3, 4, 5, 9])
    for p in range(40):
        record = [rng.randrange(256) for _ in range(0x14)]
        record[6], record[7], record[0xC] = role(), role(), pick([0, 1, 20, 0xFF])
        out.append(f'mem {players + 0x14 * p:#x} ' + bytes(record).hex())
    fixture, j = 0x60000 + 0x10 * rng.randrange(8), pick([0, 1, 7])
    goals = [pick([0, 0, 1, 1, 2, 3]), pick([0, 0, 1, 1, 2, 3])]
    kind, winner = pick([0, 1, 2, 2, 5]), pick([0, 1, 2, 2])
    if routine == '000E:6970' and rng.random() < 0.5:
        goals[0] = 0xFE
    record = bytes(goals + [kind, winner]).hex() + le(home) + le(away)
    out.append(f'mem {fixture:#x} {record}')
    far = le((fixture & 0xF) + 16 * j) + le((fixture >> 4) - j)
    out.append(f'mem {ds(0x9B34):#x} {le(home)}{le(away)}')
    pair = lambda: (arg(0, (fixture & 0xF) + 16 * j), arg(1, (fixture >> 4) - j))
    parent = rng.randrange(0x9000, 0x9100) & ~1
    local = lambda off, v: out.append(f'mem {SS * 16 + ((parent + off) & 0xFFFF):#x} {le(v)}')

    if routine in ('0791:A3DE', '0791:A4A1', '0791:B602', '0791:BB2F', '0791:D47E', '0791:D050', '0791:F1F6'):
        pair()
    if routine in ('0791:B602', '0791:BB2F', '0791:D47E'):          # the draw table DS:0A09: squad slots 1..20
        out.append(f'mem {ds(0x0A09):#x} ' + bytes(rng.randrange(1, 21) for _ in range(0x40)).hex())
    if routine == '0791:D47E':
        for ret in ('0791:D4C1', '0791:D512'):
            if rng.random() < 0.7:
                poke(ret, 0x9B3C, [pick([0, 1, 2, 3])])
    elif routine == '0791:AD8F':                                    # [bp+4] B11F's BP, [bp+6] the starter slot
        arg(0, parent)
        arg(1, rng.randrange(1, 12))
        local(-2, rng.randrange(1, 21))
        local(6, home)
    elif routine == '0791:AFA3':
        arg(0, parent)
        local(6, home)
        local(-2, pick([0, 1, 12, 20]))
        return [0, 0, 1, 1, 2, 3, 11, 12, 13, 20]
    elif routine == '0791:B11F':
        arg(0, home)
    elif routine == '0791:BC5D':
        arg(0, home)
        out.append(f'mem {ds(0x9B7C):#x} ' + bytes(pick([0, 1, 2, 5]) for _ in range(8)).hex())
    elif routine == '000E:6970':                                    # the game record's cursor and speed, the fixtures, route_fixture's locals
        arg(0, parent)
        cursor = rng.randrange(1, 40)
        game = regions[0xA923]
        out.append(f'mem {game + 0x26:#x} {le(cursor)}')
        out.append(f'mem {game + 0x3E:#x} {pick([0, 1, 2, 4, 5, 6]):02x}')
        out.append(f'mem {regions[0xA92B] + 8 * cursor - 8:#x} {record}')
        local(-2, pick([0, 1, 0xFF]))
        local(-6, pick([0, 1, max(cursor - 3, 0), cursor, cursor + 1, cursor + 20]))
        poke('000E:6B92', 0xA976, [pick([0xAE, 0xAF, 0x20, 0x41]) for _ in range(3)])
    elif routine == '0791:F1F6':
        byte(0xA977, [0, 13, 27])
    elif routine == '0791:B71C':                                    # [bp+6] the side, [bp+8] the fixture
        arg(0, pick([0, 0, 1, 1, 2, 0x100, 0x101]))
        arg(1, (fixture & 0xF) + 16 * j)
        arg(2, (fixture >> 4) - j)
    elif routine == '0791:B7FA':
        pair()
        out.append(f'mem {ds(0x9B34):#x} {le(home)}{le(away)}')
    elif routine == '0791:BA4E':                                    # the country's pool: DS:6D18's first word, the words at DS:A927
        arg(0, home)
        which = rng.randrange(8)
        out.append(f'mem {countries + 0xBF * home + 0x2E:#x} {0x80 + which:02x}')
        out.append(f'mem {ds(0x6D18) + 2 * which:#x} {le(pick([0, 1, 2, 7, 100, 0xFFB0, 0xFFB1, 0xFFFF]))}')
        out.append(f'mem {regions[0xA927]:#x} ' + ''.join(le(rng.randrange(40)) for _ in range(0x100)))
        out.append(f'mem {regions[0x7C2A] + 2:#x} {pick([0, 0, 1, 2]):02x}')
    elif routine in ('1771:3558', '1771:3651'):                     # the player's age, peak, form and energy
        p = rng.randrange(40)
        arg(0, p if routine == '1771:3558' else pick([0, 0, 1, 1, 0x100, 0xFF]))
        arg(1, p)
        peak = pick([0, 20, 28, 0x7F, 0xFC, 0xFF])
        age = (peak + pick([2, 3, 4, 5, 0, 10, 0x80])) & 0xFF
        energy = pick([0, 1, 2, 15, 16, 17, 31, 32, 33, 40, 0x7F, 0x80, 0xFF])
        out.append(f'mem {players + 0x14 * p + 1:#x} {age:02x}{peak:02x}')
        out.append(f'mem {players + 0x14 * p + 0xD:#x} {energy:02x}{pick([0, 0, 1, 16, 0x7F, 0x80, 0xFF]):02x}')
        out.append(f'mem {ds(0x0E82):#x} ' + bytes(pick([0, 1, 2, 5, 20, 33, 0x80]) for _ in range(4)).hex())
    return [0, 0, 0, 1, 1, 2, 3, 5, home, away, 20]


def press_lines(routine, seed, sp):
    """T73: extra case lines for the news routines, in a stream of their own: the far pointers and small records they follow, the caller's
    frames (a parent, and for the nested ones a grandparent) with the fixture, the side and the country, and the scripted answers."""
    rng = random.Random(seed * 15013 + 74)
    out = []
    pick = rng.choice
    ds = lambda off: DS_LINEAR + off
    le = lambda v: (v & 0xFFFF).to_bytes(2, 'little').hex()
    byte = lambda lin, v: out.append(f'mem {lin:#x} {v & 0xFF:02x}')
    word = lambda lin, v: out.append(f'mem {lin:#x} {le(v)}')
    for at, length in ((0, 0x1200), (0x6000, 0x4B00)):
        out.append(f'fill {ds(at):#x} {length:#x} {seed * 2 + 51 + at} {["sparse", "small", "full"][seed % 3]}')
    regions = {}
    for n, at in enumerate((0x9B68, 0x9B6C, 0x9B70, 0x9B74, 0x9B78, 0xA917, 0xA91B, 0xA91F, 0xA923, 0xA927, 0xA92B, 0xA92F, 0xA96A, 0xA96E)):
        region, j = 0x40000 + 0x2000 * n, pick([0, 0, 1, 7, 0x100])
        regions[at] = region
        out.append(f'fill {region:#x} 0x800 {seed * 2 + 61 + 2 * n} {pick(["sparse", "small", "full"])}')
        out.append(f'mem {ds(at):#x} {le((region & 0xF) + 16 * j)}{le((region >> 4) - j)}')
    below = max(0, sp - 0x800)
    if sp > below:
        out.append(f'fill {SS * 16 + below:#x} {sp - below:#x} {seed * 2 + 49} {pick(["sparse", "small", "full"])}')
    countries, players = regions[0xA917], regions[0xA91B]
    used = [0, 1, 2, 3]
    home, away = pick(used), pick(used)
    for c in used:
        base = countries + 0xBF * c
        out.append(f'mem {base:#x} ' + ''.join(le(pick([0, 1]) if rng.random() < 0.1 else rng.randrange(1, 40)) for _ in range(20)))
        byte(base + 0x2E, pick([0x80, 0x81, 0x82, 0x83]))
        # T73: the record past the squad words in small values: the news tests its bytes against 0, 1, 2 and 3
        dominant = pick([0, 1, 1, 2, 3, 4, 5, 6, 7])
        out.append(f'mem {base + 0x28:#x} ' + bytes(dominant if rng.random() < 0.6 else pick([0, 0, 1, 2, 3, 4, 5, 6, 7, 0x80]) for _ in range(0x97)).hex())
        byte(base + 2, pick([0, 1, 2, 0x7F, 0xFF]))
        byte(base + 0xBE, pick([0, 0, 1, 0xFF]))
    for p in range(40):
        record = [rng.randrange(256) for _ in range(0x14)]
        record[6], record[7] = pick([0, 1, 2, 3, 4, 5]), pick([0, 1, 1, 2, 3])
        out.append(f'mem {players + 0x14 * p:#x} ' + bytes(record).hex())
    out.append(f'mem {regions[0xA927]:#x} ' + ''.join(le(rng.randrange(40)) for _ in range(0x100)))
    for k in range(8):
        word(ds(0x6D18) + 2 * k, pick([0, 1, 2, 5, 40, 100, 0xFFC0]))           # 0xFFC0: the pool's limit wraps below its start
    for k in range(0, 0x20):                                  # the tallies by side, ten bytes a side
        byte(ds(0x7B7E) + k, pick([0, 0, 1, 2, 3, 5, 9, 10, 11, 0x7F, 0x80, 0xFF]))
    byte(ds(0x22), pick([0, 1, 2, 3, 4, 5]))
    game = regions[0xA923]
    for k in range(0x10, 0x20):
        byte(game + k, pick([0, 0, 1]))
    word(game + 0x38, pick([0, 1, 2, 3, 0x100, 0xFFFF]))

    side = pick([0, 1, 0, 1, 2, 0xFF])
    kind = pick([0xCB, 0x67, 0xC9, 0x65, 0xC8, 8, 0, 1, 2, 5, 0xFE])
    winner = pick([0, 1, 2] + [side & 0xFF] * 8)
    goals = [pick([0, 0, 1, 2, 3, 6, 0xFE]), pick([0, 0, 1, 2, 3, 6])]
    deep = rng.random() < 0.5         # half the cases pass the first gates of the chains: a plain kind, the caller's side the winner, no tallies
    if deep:
        kind, winner = pick([0, 0, 1, 1, 2, 5, 0xFE]), side & 0xFF
        for k in range(0, 0x20):
            byte(ds(0x7B7E) + k, 0)
    record = goals + [kind, winner] + list(bytes.fromhex(le(home) + le(away)))
    fixture, j = 0x60000 + 0x10 * rng.randrange(8), pick([0, 1, 7])
    out.append(f'mem {fixture:#x} ' + bytes(record).hex())
    far = le((fixture & 0xF) + 16 * j) + le((fixture >> 4) - j)
    first = (sp + 2) & 0xFFFF
    arg = lambda k, v: word(SS * 16 + ((first + 2 * k) & 0xFFFF), v)
    parent = rng.randrange(0x9000, 0x9100) & ~1
    grand = (parent + 0x200) & 0xFFFF
    at = lambda bp, off: SS * 16 + ((bp + off) & 0xFFFF)

    def frame(bp, up):
        byte(at(bp, -1), side)
        kinds = [0, 1, 2, 3] if routine == '000E:319B' else [0, 1, 2, 5]      # 319B tests its grandparent's byte for 1, 2 and 3
        out.append(f'mem {at(bp, -0x1B):#x} ' + bytes(1 if deep else pick(kinds) for _ in range(0x18)).hex())
        word(at(bp, -6), rng.randrange(1, 21))           # after the block: the index of the byte the headline chain tests
        word(at(bp, -8), pick([0, 1, 2, 5]))
        if up is None:
            out.append(f'mem {at(bp, 4):#x} {far}')
            word(at(bp, 8), pick([home, away]))
        else:
            word(at(bp, 4), up)

    if routine in ('000E:11D9', '000E:26F2', '000E:4DB7'):
        arg(0, parent)
        frame(parent, None)
    elif routine in ('000E:2071', '000E:319B', '000E:3CC8', '000E:4440', '000E:4A87'):
        arg(0, parent)
        arg(1, pick([0, 1, 6, 12]))
        frame(parent, grand)
        frame(grand, None)
    elif routine == '000E:4E0E':
        out.append(f'mem {SS * 16 + (first & 0xFFFF):#x} {far}')
        arg(2, pick([home, away, away, 7]))
        for k in range(20):
            byte(ds(0x7BD1) + 3 * (k + 1), rng.randrange(1, 12))
            word(ds(0x7BD1) + 3 * (k + 1) - 2, rng.randrange(1, 40))
        byte(game + 0x3E, pick([0, 1, 2]))
        if rng.random() < 0.2:       # [bp - 2], cleared at 4E1D and tested at 4F76: only a callee could change it, here the key wait 05F6
            out.append(f'poke 000E:4F72 {SS * 16 + ((sp - 4) & 0xFFFF):#x} 1')
    elif routine == '000E:01FA':
        c = rng.randrange(4)
        arg(0, c)
        table = regions[0xA91F]
        i = rng.randrange(4)
        byte(table + 3 * (c + 0x80), i)
        record = regions[0xA92F] + 0x48 * i
        zeros = pick([0x15, 0x16, 0x20, 0x23, 0x24, 0x25, 0x30]) - 1
        out.append(f'mem {record:#x} ' + ''.join(le(0 if k < zeros else rng.randrange(1, 0x40)) for k in range(0x40)))
        for k in range(1, 0x40):
            byte(regions[0xA92B] + 8 * k - 8, pick([0xFE, 0xFE, 0, 1]))
        word(ds(0x6D18) + 2 * c, pick([0, 1, 7, 0xFFB0, 0xFFB1, 0xFFFF]))
    elif routine == '000E:045D':
        arg(0, pick([0, 1, 5]))
        arg(1, pick([0, 1, 5, 100]))
        out.append(f'fill {regions[0xA96A]:#x} 0x2000 {seed * 2 + 99} {pick(["sparse", "small", "full"])}')

    out.append('zf ' + ' '.join(str(rng.randrange(2)) for _ in range(pick([2, 3, 5, 7]))))
    draws = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 3, 3, 3, 4, 4, 5, 6, 7, 8, 9, 10, 11, 12]
    signed = [0xFFFA, 0xFFF5, 0xFFF4, 0xFF01, 0xFF00, 0xFFFF, 0xFFFF, 0xFFFE, 0xFFFD, 0xFFFC, 0xFFFB, 0x100, 0x101, 0xFF, 0x7FFF, 0x8000]
    # most cases answer from one to three values only, so that a chain of tests on successive answers (a draw of 4 after a kind of 1) is met
    few = [pick(draws if rng.random() < 0.8 else signed) for _ in range(pick([1, 2, 2, 3, 3]))] if rng.random() < 0.7 else None
    if rng.random() < 0.4:
        few = [0, pick([1, 1, 2, 2, 3, 3, 4, 4, 5, 6, 0xFFFF])]          # a test for nothing, then one for this value
    out.append('script ' + ' '.join(str(pick(few) if few and rng.random() < 0.9 else pick(draws if rng.random() < 0.75 else signed))
                                    for _ in range(200)))
    if rng.random() < 0.8:        # each draw within its own range; the other cases answer draws from the script, outside it too
        out.append('draws ' + ' '.join(str(rng.randrange(1 << 16)) for _ in range(64)))
    # the answers the news' chains are steered by: the margin (signed), the result's kind and the two yes-or-no helpers
    for target, values, chance in (('0791:B71C', [0xFFFF] * 4 + [0, 0, 0, 1, 1, 2, 3, 5, 0xFFFE, 0xFFFD, 0xFFFC, 0xFFFB, 0xFFFA, 0xFF01, 0xFF00], 0.9),
                                   ('1771:5C60', [0, 0, 1, 1, 1, 2, 3, 4], 0.5), ('000E:09DB', [0, 1, 1], 0.7), ('000E:2071', [0, 0, 1], 0.7),
                                   ('000E:1F4D', [0, 1, 1], 0.7), ('000E:0A53', [0, 1], 0.5), ('214B:06FA', [0, 1], 0.5),
                                   ('000E:0B77', [0xFF00, 0xFF01, 0xFFF4, 0xFFF5, 0xFFF6, 0xFFF7, 0xFFF8, 0xFFF9, 0xFFFA, 0xFFFB, 0xFFFC, 0xFFFF, 0, 1], 0.7)):
        if rng.random() < chance:
            out.append(f'answers {target} ' + ' '.join(str(pick(values)) for _ in range(pick([5, 16, 32]))))
    return out


class Last73:
    """T73: the common part of the new game's, retirement, route, stage and ageing cases, in a stream of their own: the data segment, the
    far pointers and what they hold, and helpers to lay out records, arguments and answers."""

    def __init__(self, routine, seed, sp, regions):
        self.rng = random.Random(seed * 15013 + 75)
        self.out, self.seed = [], seed
        self.first = (sp + (4 if LAST73[routine][1] else 2)) & 0xFFFF
        rng, out = self.rng, self.out
        for at, length in ((0, 0x1200), (0x6000, 0x4B00)):
            out.append(f'fill {DS_LINEAR + at:#x} {length:#x} {seed * 2 + 51 + at} {["sparse", "small", "full"][seed % 3]}')
        self.regions = {}
        for n, at in enumerate(regions):
            region, j = 0x40000 + 0x2000 * n, rng.choice([0, 0, 1, 7, 0x100])
            self.regions[at] = region
            out.append(f'fill {region:#x} 0x800 {seed * 2 + 61 + 2 * n} {rng.choice(["sparse", "small", "full"])}')
            out.append(f'mem {DS_LINEAR + at:#x} {self.le((region & 0xF) + 16 * j)}{self.le((region >> 4) - j)}')
        below = max(0, sp - 0x800)
        if sp > below:
            out.append(f'fill {SS * 16 + below:#x} {sp - below:#x} {seed * 2 + 49} {rng.choice(["sparse", "small", "full"])}')

    @staticmethod
    def le(v):
        return (v & 0xFFFF).to_bytes(2, 'little').hex()

    def pick(self, values):
        return self.rng.choice(values)

    def byte(self, lin, v):
        self.out.append(f'mem {lin:#x} {v & 0xFF:02x}')

    def word(self, lin, v):
        self.out.append(f'mem {lin:#x} {self.le(v)}')

    def blob(self, lin, data):
        self.out.append(f'mem {lin:#x} {bytes(data).hex()}')

    def ds(self, off):
        return DS_LINEAR + off

    def arg(self, k, v):
        self.word(SS * 16 + ((self.first + 2 * k) & 0xFFFF), v)

    def poke(self, ret, off, values):
        self.out.append(f'poke {ret} {DS_LINEAR + off:#x} ' + ' '.join(map(str, values)))

    def string(self, lin, n, spaces=False):
        chars = [self.pick([65, 66, 97, 46, 32] if spaces else [65, 66, 97, 46]) for _ in range(n)]
        self.blob(lin, [n] + chars)

    def answers(self, values, count=200):
        self.out.append('zf ' + ' '.join(str(self.rng.randrange(2)) for _ in range(self.pick([2, 3, 5, 7]))))
        self.out.append('script ' + ' '.join(str(self.pick(values)) for _ in range(count)))


def last73_lines(routine, seed, sp):
    if routine in ('1771:0021', '1771:011B', '1771:018A', '1771:97CC', '1771:9A40', '1771:9B85', '214B:1A36', '214B:1B47', '214B:1BF5'):
        return newgame_lines(routine, seed, sp)
    if routine in ('1771:96D3', '1771:7E80', '1771:7FDF', '1771:80DA', '000E:60CB', '1771:8208'):
        return season_lines(routine, seed, sp)
    if routine in ('000E:50D4', '000E:54F0', '000E:56F3', '000E:57E5', '1771:1B2E', '000E:5AC5', '000E:5CF4', '000E:772A'):
        return retire_lines(routine, seed, sp)
    if routine in ('000E:6685', '000E:6C21', '000E:6CA7', '000E:70B9', '0791:E80D'):
        return route_lines(routine, seed, sp)
    raise KeyError(routine)


def newgame_lines(routine, seed, sp):
    """T73: the new game's routines and the host's file service: the game record, the manager-count menu's keys, the country records, the
    squad table DS:9F02, the file name and the service's answers."""
    g = Last73(routine, seed, sp, (0xA923, 0xA917, 0xA91F, 0xA978, 0xA92B, 0xA96A, 0xA96E))
    pick, le = g.pick, g.le
    plain = [0, 0, 1, 1, 2, 3, 5, 0xFF, 0x100, 0xFFFF]
    if routine == '1771:0021':
        g.byte(g.regions[0xA923], pick([0, 0, 0, 0, 1]))
        g.word(g.ds(0x0C4E), pick([0, 1, 2, 5, 6]))
        g.blob(g.ds(0x0C4F), [pick([0, 1, 2, 5]) for _ in range(8)])
        keys = [pick([0xAE, 0xAF, 0x0D, 0x41, 0x30, 0x37, 0x1B if g.rng.random() < 0.3 else 0x20]) for _ in range(pick([0, 1, 2, 4]))]
        g.poke('1771:00A9', 0xA976, keys + [pick([0x31, 0x32, 0x36, 0x0D, 0x31])] + [0x31] * 6)
    elif routine == '1771:011B':
        name = 0x60000 + 2 * g.rng.randrange(8)
        g.string(name, pick([0, 1, 8, 20, 30]))
        g.arg(0, name & 0xF)
        g.arg(1, name >> 4)
    elif routine in ('1771:97CC', '1771:9A40', '1771:9B85'):
        countries = g.regions[0xA917]
        if routine == '1771:97CC':
            c = pick([0, 1, 2, 5])
            g.arg(0, c)
            base = countries + 0xBF * c
            g.blob(base, b''.join(g.rng.randrange(40).to_bytes(2, 'little') for _ in range(20)))
            g.blob(base + 0x2A, [g.rng.randrange(256), g.rng.randrange(256)])
            g.byte(base + 0x2E, pick([0, 1, 5, 40, 0x80, 0xFF]))
        if routine == '1771:9B85':
            g.word(g.ds(0xA9FD), pick([1990, 1991, 1992, 1993, 1994, 0xFFFF, 0, 3, g.rng.randrange(1 << 16)]))
            g.blob(g.ds(0x118E), [pick([0, 1, 2, 3, 8]) for _ in range(4)])
    elif routine == '214B:1BF5':
        name = 0x60000 + 2 * g.rng.randrange(8)
        g.string(name, pick([0, 1, 8, 20, 0x50, 0x60]), spaces=g.rng.random() < 0.3)
        g.arg(0, name & 0xF)
        g.arg(1, name >> 4)
    elif routine == '214B:1B47':
        count = pick([0, 1, 2, 5, 16, 40])
        buffer = 0x60000 + 2 * g.rng.randrange(8)
        g.arg(0, count)
        g.arg(1, buffer & 0xF)
        g.arg(2, buffer >> 4)
        g.word(g.ds(0xAAA4), pick([0, 5, 5, 5, 6]))
    elif routine == '214B:1A36':
        g.word(g.ds(0xAAA4), pick([0, 5, 6]))
    if routine in ('214B:1BF5', '214B:1B47', '214B:1A36') and g.rng.random() < 0.9:     # one case in ten has no file host: refused
        g.out.append('files ' + ' '.join(str(pick([0, 5, 5, 7])) for _ in range(3)))
        reads = [bytes(g.rng.randrange(256) for _ in range(pick([0, 1, 2, 5, 16, 40, 60]))) for _ in range(3)]
        g.out.append('reads ' + ' '.join(r.hex() or '-' for r in reads))
    g.answers(plain)
    return g.out


def season_lines(routine, seed, sp):
    """T73: the yearly ageing and the stage's news and end: the player, country and game records, the draw tables and the answers."""
    g = Last73(routine, seed, sp, (0xA923, 0xA91B, 0xA927, 0x9B68, 0x9B70))
    pick, le = g.pick, g.le
    game, players = g.regions[0xA923], g.regions[0xA91B]
    countries, tables = 0x70000, 0x78000
    for at, lin, length in ((0xA917, countries, 0x6200), (0xA933, tables, 0x4000)):     # too large for the 0x2000 spacing of the other regions
        g.out.append(f'fill {lin:#x} {length:#x} {seed * 2 + 101 + at} {pick(["sparse", "small", "small"])}')
        g.out.append(f'mem {g.ds(at):#x} {le(lin & 0xF)}{le(lin >> 4)}')
    g.word(g.ds(0x6D18), pick([0, 1, 7, 40]))
    for k in range(1, 8):
        g.word(g.ds(0x6D18) + 2 * k, pick([0, 1, 7, 40, 100]))
    g.blob(g.regions[0xA927], b''.join(g.rng.randrange(40).to_bytes(2, 'little') for _ in range(0x100)))
    plain = [0, 0, 1, 1, 2, 3, 5, 0x80, 0xFF, 0x100, 0xFFFF]
    country = pick([1, 2, 3, 5, 40])

    def squad(c):
        g.blob(countries + 0xBF * c, b''.join(g.rng.randrange(1, 40).to_bytes(2, 'little') for _ in range(20)))
        g.byte(countries + 0xBF * c + 0x2E, pick([0x80, 0x81, 0x82, 0x83, 0x81]))
        g.byte(countries + 0xBF * c + 0x2C, pick([1, 2, 3, 5]))

    if routine == '1771:96D3':
        g.arg(0, pick([0, 1, 0x100, 0xFF]))
        g.arg(1, pick([0, 1, 2, 3]))
        g.arg(2, country)
        g.arg(3, g.rng.randrange(40))
        g.blob(g.ds(0x118A), [pick([0, 1, 5, 20, 30]) for _ in range(4)])
    elif routine == '1771:7E80':
        g.arg(0, g.rng.randrange(40))
        g.blob(g.ds(0x110C), [pick([0, 1, 5, 17, 30]) for _ in range(4)])
    elif routine == '1771:7FDF':
        squad(country)
        g.arg(0, country)
        g.word(g.ds(0x6D18) + 2 * pick([0, 1, 2, 3]), pick([0, 1, 5, 0xFFB0, 0xFFB1, 0xFFFF]))
    elif routine == '1771:80DA':
        for c in range(1, 129):
            g.byte(countries + 0xBF * c + 0x2E, pick([0x80, 0x81, 0x82, 0x83]))
            if c < 8:
                g.blob(countries + 0xBF * c + 0x3B, [pick([0, 1, 2, 3, 9]) for _ in range(6)])
        g.blob(game + 0x3C, [pick([1, 2, 3, 5, 7, 4]), 1, 0, 0, pick([0, 1, 1, 2, 0xFF])])
        g.blob(game + 0x19 - 6, [pick([0, 1, 2, 3, 9]) for _ in range(30)])
        g.word(game + 0x38, pick([0, 1, 0x100, 0xFFFF]))
    elif routine == '000E:60CB':
        manager = pick([1, 2, 3])
        squad(country)
        g.arg(0, country)
        g.byte(game + 1, manager)
        g.byte(game + 0x40, pick([0, 0, 1, 0xFF]))
        g.word(game + 0x36, pick([country, 1, 2]))
        for k in range(1, 8):
            g.word(game + 0x2C + 2 * k, pick([country, country, 1, 2]))
        for k in range(8):
            g.byte(game + 7 + k, pick([0, 1, 2]))
        for m in range(4):
            g.byte(game + m + 1, pick([0, 0, 1, 2]))
        # the draw tables: words that are often the country itself
        g.out.append(f'mem {tables:#x} ' + ''.join(le(pick([country, 1, 2, 3, 7])) for _ in range(0x1000)))
        g.answers([0, 0, 1, 1, 2, 3, country, 0x40, 0x80, 0xFF, 0x100, 0x7FFF, 0x8000, 0xFFFF, 20, 60, 130])
        return g.out
    elif routine == '1771:8208':
        g.byte(game + 0x3D, pick([1, 1, 1, 0, 2, 3]))
        g.byte(game + 0x3C, pick([2, 3, 4, 5, 7, 8, 1]))
    g.answers(plain)
    return g.out


def retire_lines(routine, seed, sp):
    """T73: the retirement and finals-news routines: the game, country and player records, the pool words, the ranking tables, the
    enclosing frame of the nested ones and the answers."""
    g = Last73(routine, seed, sp, (0xA923, 0xA91B, 0xA927, 0x9B68, 0x9B6C, 0x9B70, 0xA91F, 0xA92B, 0xA937, 0xA93B))
    pick, le, rng = g.pick, g.le, g.rng
    game, players, pool = g.regions[0xA923], g.regions[0xA91B], g.regions[0xA927]
    countries = 0x70000
    g.out.append(f'fill {countries:#x} 0x6200 {seed * 2 + 101} {pick(["sparse", "small", "small"])}')
    g.out.append(f'mem {g.ds(0xA917):#x} {le(countries & 0xF)}{le(countries >> 4)}')
    country, manager = pick([1, 2, 3, 5, 40]), pick([1, 2, 3])
    parent = min(0xFF00, max(0x100, (sp + 0x4000) & 0xFFFE))

    def frame(off, v):
        g.word(SS * 16 + ((parent + off) & 0xFFFF), v)

    # the squad's twenty players are 1..20, the manager's eighty pool words 21..100; `low` of them rate below DS:0x76 + 4
    base = pick([0, 1, 7, 40, 0, 1, 7, 40, 0xFFC0])     # 0xFFC0: the pool's limit wraps below its start and the walk is skipped
    g.blob(countries + 0xBF * country, b''.join(k.to_bytes(2, 'little') for k in range(1, 21)))
    g.byte(countries + 0xBF * country + 0x2E, 0x80 + manager)
    g.byte(countries + 0xBF * country + 0x2C, pick([1, 2, 3, 5]))
    g.word(g.ds(0x6D18) + 2 * manager, base)
    g.blob(pool + 2 * (base if base < 0x100 else 0), b''.join(k.to_bytes(2, 'little') for k in range(21, 101)))
    g.byte(g.ds(0x76), 10)
    g.byte(g.ds(0x77), pick([10, 10, 5, 20, 120]))
    g.byte(g.ds(0x78), pick([8, 12, 30]))
    g.byte(g.ds(0x79), pick([8, 12, 30]))
    low = set(rng.sample(range(1, 101), pick([0, 1, 18, 19, 20, 20, 21, 40])))
    records = bytearray(rng.choice([0, 0, 1, 2, 5]) for _ in range(20 * 101))
    for k in range(101):
        records[20 * k + 1] = 0 if k in low else 100
        records[20 * k + 3] = pick([0x7F, 0x80, 0x90, 0xA0, 0x10])
        records[20 * k + 8:20 * k + 10] = pick([0, 1, 2, 5, 7, 8, 9, 100, 0x8000]).to_bytes(2, 'little')
        records[20 * k + 0xA:20 * k + 0xC] = pick([0, 1, 2, 9, 20]).to_bytes(2, 'little')
    g.blob(players, records)
    g.byte(game, pick([1, 2, 3]))
    g.byte(game + 1, pick([1, 2, 3]))
    g.word(game + 0x38, pick([0, 1, 1, 2, 0x100]))
    g.byte(game + 0x40, pick([0, 0, 1, 0xFF]))
    g.word(game + 0x36, pick([country, 1, 2]))
    for k in range(1, 6):
        g.word(game + 0x2C + 2 * k, pick([country, country, 1, 2]))
    for m in range(5):
        for k in (0x13, 0x41, 0x47, 0x4D):
            g.byte(game + k + m, pick([0, 0, 0, 0, 0, 1]))
    plain = [0, 0, 0, 1, 1, 2, 2, 3, 4, 5, 0x20, 0x80, 0xFF, 0x100, 0xFFFF]

    if routine == '000E:50D4':
        word = rng.randrange(1, 100)
        g.arg(0, parent)
        g.arg(1, word)
        frame(4, country)
        g.answers([0, 1, 1, 2, 2, 3, 3, 4, 1, 2, 0x80, 0x90, 0xFFFF])
        return g.out
    if routine in ('000E:54F0', '000E:56F3'):
        word = rng.randrange(1, 100)
        for off, v in ((4, country), (-9, rng.randrange(1, 100)), (-7, manager), (-3, rng.randrange(1, 20)), (-0xD, pick([0, 1, 0x100]))):
            frame(off, v)
        g.arg(0, parent)
        if routine == '000E:54F0':
            g.arg(1, word)
        else:
            g.arg(1, pick([0, 1, 1, 0x100]))
            g.arg(2, word)
    elif routine == '000E:57E5':
        g.arg(0, country)
        g.answers([0] * 30 + [1, 0xFF00])       # 0xFF00: nothing in AL, a word with the sign bit (58B0 cdq)
        return g.out
    elif routine == '1771:1B2E':
        word, c, flag = rng.randrange(1, 100), pick([1, 2, 3]), pick([0, 0, 1])
        g.arg(0, flag)
        g.arg(1, c)
        g.arg(2, word)
        for at in (0xA937, 0xA93B):
            top = pick([0, 2, 9, 20, 40])
            values = sorted((rng.choice([0, 1, 2, 5, 9, 20, top]) for _ in range(10)), reverse=True)
            table = b''.join(bytes(rng.randrange(65, 91) for _ in range(12)) + v.to_bytes(2, 'little') for v in values)
            g.blob(g.regions[at] + 0x8C * (c - 1), table)
    elif routine == '000E:5AC5':
        g.arg(0, parent)
        frame(4, country)
    elif routine == '000E:5CF4':
        g.arg(0, country)
        g.word(g.ds(0x9B43), pick([1, 2, 7]))
    elif routine == '000E:772A':
        bp = min(0xFF00, max(0x100, (sp + 0x2000) & 0xFFFE))
        g.out.append(f'reg ebp {bp:#x}')
        g.word(SS * 16 + bp - 6, game & 0xF)
        g.word(SS * 16 + bp - 4, game >> 4)
        g.answers([0, 0, 0, 0, 1, 0x100])
        return g.out
    g.answers(plain)
    return g.out


def route_lines(routine, seed, sp):
    """T73: a fixture's route: the game record's cursor, managers and stage, the fixtures, the countries, the watch prompt's words and the
    answers."""
    g = Last73(routine, seed, sp, (0xA923, 0xA91F, 0xA92B, 0xA93F, 0x9B68))
    pick, le, rng = g.pick, g.le, g.rng
    game, fixtures = g.regions[0xA923], g.regions[0xA92B]
    countries = 0x70000
    g.out.append(f'fill {countries:#x} 0x6200 {seed * 2 + 101} {pick(["sparse", "small", "small"])}')
    g.out.append(f'mem {g.ds(0xA917):#x} {le(countries & 0xF)}{le(countries >> 4)}')
    plain = [0, 0, 0, 1, 1, 2, 2, 3, 4, 5, 0x20, 0x80, 0xFF, 0x100, 0xFFFF]
    for c in range(1, 9):
        g.byte(countries + 0xBF * c + 0x2C, pick([1, 2, 3, 4, 5]))
        g.byte(countries + 0xBF * c + 0x2E, pick([1, 2, 0x7F, 0x80, 0x81, 0x82, 0x83]))
    start = pick([1, 2, 3, 5])
    count = pick([0, 1, 2, 3])
    g.byte(game, count)
    for k in range(1, 5):
        g.byte(g.regions[0xA91F] + 3 * (k + 0x80), pick([1, 2, 3, 4]))

    def fixture(k, lin):
        """A fixture record: the gate byte, the kind, the two countries (the second word is also the one the continent is read from)."""
        kind = pick([0, 0, 1, 2, 3, 7, 0x67, 0x67, 0xCB, 0xCB, rng.randrange(256)])
        g.blob(lin, [pick([0, 1, 0xFE, 0xFE]), rng.randrange(256), kind, rng.randrange(256)])
        g.word(lin + 4, rng.randrange(1, 9))
        g.word(lin + 6, rng.randrange(1, 9))

    for k in range(1, 16):
        fixture(k, fixtures + 8 * k - 8)

    if routine == '000E:6685':
        fx = 0x60000 + 2 * rng.randrange(8)
        fixture(0, fx)
        g.arg(0, fx & 0xF)
        g.arg(1, fx >> 4)
        g.byte(game + 0x40, pick([0, 0, 1]))
        for c in range(1, 6):
            record = g.regions[0xA93F] + 0x60 * (c - 1)
            g.blob(record, [3, 65, 66, 67] + [rng.randrange(65, 91) for _ in range(8)])
            g.word(record + 0xC, pick([0, 1, 2, 3, 100]))
            g.word(record + 0xE, pick([0, 1, 1, 0x100]))
        g.answers([1, 2, 3, 1, 2, 3, 0, 4, 5, 0x80, 0xFFFF])
        return g.out
    if routine == '000E:6C21':
        parent = min(0xFF00, max(0x100, (sp + 0x4000) & 0xFFFE))
        g.arg(0, parent)
        g.arg(1, pick([0, 1, 1, 0x100]))
        g.byte(SS * 16 + parent - 2, pick([0, 0, 1, 0x80]))
        g.word(game + 0x26, start)
    elif routine == '000E:6CA7':
        g.word(game + 0x26, start)
        g.word(game + 0x28, start + pick([0, 1, 1, 2, 3, 4]))
        # a fixture not played is left to 000E:6970, which the case stands for by moving the cursor on
        g.out.append(f'poke 000E:7017 {game + 0x26:#x} ' + ' '.join(str(start + k) for k in range(1, 12)))
        g.answers([0, 0, 1, 1, 1, 2, 3, 0x80, 0x100])
        if seed % 8 in (1, 3, 5):
            # 6F12's add of the cursor's offset and 0xFFF8, at the edges of 16 bits: the sign set, the overflow, no carry (cursor 2)
            x = {1: 0x9000, 3: 0x7FF0, 5: 0xFFF0}[seed % 8]
            g.out.append(f'mem {g.ds(0xA92B):#x} {le(x)}{le((fixtures - x) >> 4)}')
        return g.out
    elif routine == '000E:70B9':
        g.word(game + 0x26, start)
        g.word(game + 0x28, start + pick([0, 0, 0, 1, 0xFFFF]))
        if seed % 8 == 1:
            g.word(game + 0x28, 0x8000)      # 70E2's compare overflowing
        g.byte(game + 0x3C, pick([1, 2, 3, 4, 5, 8]))
        for k in range(1, 5):
            g.byte(game + 0x47 + k, pick([0, 0, 1]))
        g.answers([0, 0, 0, 0, 1, 0x100])
        return g.out
    elif routine == '0791:E80D':
        fx = 0x60000 + 2 * rng.randrange(8)
        g.arg(0, fx & 0xF)
        g.arg(1, fx >> 4)
        g.word(g.ds(0x0ABE), pick([0, 1, 1, 2, 3]))
        g.byte(g.ds(0x0AC0), pick([3, 10]))
        g.byte(g.ds(0x0AC1), pick([3, 10]))
        g.byte(g.ds(0xA976), pick([0x4E, 0x1B, 0x59, 0xAE, 0xAF, 0x0D, 0x41]))
        g.word(g.ds(0x9B34), rng.randrange(1, 9))
        g.word(g.ds(0x9B36), rng.randrange(1, 9))
        zf = [rng.randrange(2) for _ in range(pick([1, 2, 4]))] + [0]
        rng.shuffle(zf)
        g.out.append('zf ' + ' '.join(map(str, zf)))
        g.out.append('script ' + ' '.join(str(pick([0x4E, 0x1B, 0x59, 0x59, 0xAE, 0xAF, 0x0D, 0x41, 0x20])) for _ in range(200)))
        return g.out
    g.answers(plain)
    return g.out


def chain_lines(seed):
    """T34: one of the two ways a chain of suspended calls ends other than by returning: the K-th guest call is never
    answered (`stop K`: the kit stopped the match inside it), or it comes back with SP two bytes off (`badret K`:
    `PortFrame.returned` is false, a deeper or recursive reach of the same address)."""
    rng = random.Random(seed * 104729 + 7)
    return [f'{rng.choice(["stop", "badret"])} {rng.choice([1, 1, 2, 2, 3, 4, 6, 9])}']


def run(routine, far, count, seed0=0, keep=None, **kw):
    bad = []
    with tempfile.TemporaryDirectory() as tmp:
        for k in range(count):
            path = Path(keep or tmp) / f'{routine.replace(":", "_")}-{seed0 + k}.case'
            path.write_text(case_text(routine, far, seed0 + k, **kw))
            problem = compare.compare(path)
            if problem:
                bad.append((seed0 + k, problem))
    return bad


if __name__ == '__main__':
    routine = sys.argv[1]
    count = int(sys.argv[2])
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 0
    far = ENTRIES.get(routine, True)
    bad = run(routine, far, count, seed0)
    for seed, problem in bad[:10]:
        print(f'seed {seed}: {problem}')
    print(f'{routine}: {count - len(bad)}/{count} same')
    sys.exit(1 if bad else 0)
