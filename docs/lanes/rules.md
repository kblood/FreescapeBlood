Your lane: MESSAGES AND RULES. You own only src/engine/messages.blood and src/engine/rules.blood. Replace the stubs:
- Game.message = resolve_message (R line 3047). Riddle number i without a riddle or without lines gives "RIDDLE i"; a missing string gives "Message N". Riddles are in g.riddles.
- Play.say = set_hud (R 3749), with p.message as the current one and p.waiting as the queue (max 4, oldest dropped).
- Play.tick_messages = the timer and queue part of hud_message_update (R ~5393-5409).
- Play.status = status_line (R 5423) called as in status_update (R ~5594): keys, state.vars[61], vars[29], vars[28]. Score is padded to 7 digits.
- Play.castle_rules = castle_rules_tick (R 5617, constants R ~719-731), whole function: key sweep, countdown (p.countdown, p.countdown_part), spirits meter, win, loss. Rust `last_key as u8` keeps the low byte. i64 division truncates towards zero.
Unit tests: queue order and overflow, same text twice, a key picked up, countdown second by second, win by bit 31, silent loss at shield 0, loss by countdown.
