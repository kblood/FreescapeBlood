//! The reference side of src/tools/dump_play.blood: random play with FreescapeBevy's own
//! rules (see build.rs). Only keyboard, mouse, clock and sound are made up here.

use crate::Rng;
use glam::{Vec2, Vec3};
use std::fmt::Write;

#[allow(dead_code, unused)]
mod original {
    use crate::palette;
    use freescape_data::*;
    use glam::{Vec2, Vec3};
    // Sorted sets: the original's order is random where several objects are entered at once.
    use std::collections::{BTreeSet as HashSet, HashMap, VecDeque};

    macro_rules! println { ($($t:tt)*) => {}; }
    macro_rules! eprintln { ($($t:tt)*) => {}; }

    include!(concat!(env!("OUT_DIR"), "/original.rs"));
    include!(concat!(env!("OUT_DIR"), "/play.rs"));

    pub struct Spot;
    pub struct Time(pub f32);
    impl Time {
        fn delta_secs(&self) -> f32 {
            self.0
        }
    }
    #[derive(PartialEq, Clone, Copy)]
    pub enum KeyCode { KeyR, Enter, Space, Escape, KeyC, KeyF, KeyW, KeyA, KeyS, KeyD }
    #[derive(PartialEq, Clone, Copy)]
    pub enum MouseButton { Left }
    pub struct Keys<T>(pub Vec<T>);
    impl<T: PartialEq> Keys<T> {
        fn just_pressed(&self, k: T) -> bool {
            self.0.contains(&k)
        }
        fn pressed(&self, k: T) -> bool {
            self.0.contains(&k)
        }
    }
    pub struct Motion { pub delta: Vec2 }
    #[derive(PartialEq)]
    pub enum CursorGrabMode { None, Locked }
    pub struct Cursor { pub grab_mode: CursorGrabMode }
    #[derive(Default)]
    pub struct Bot {
        active: bool, yaw_delta: f32, gate: u32, shoot_now: bool, use_now: bool,
        fwd: bool, back: bool, left: bool, right: bool,
    }
    #[derive(Default)]
    pub struct Bank { pub hush: bool, pub ids: Vec<u8> }
    impl Bank {
        fn stop_all(&mut self) {
            self.hush = true;
            self.ids.clear();
        }
        fn play(&mut self, id: u8) {
            self.ids.push(id);
        }
    }
    pub struct Sfx(pub Option<Bank>);
    pub struct Flash(pub f32);

    fn spawn_shot_tracer(c: &mut Vec<[f32; 7]>, _: &mut (), _: &mut (), o: Vec3, d: Vec3, dist: f32, _: f32) {
        c.push([o.x, o.y, o.z, d.x, d.y, d.z, dist]);
    }

    struct AreaGeo { scale: u8, objects: Vec<FObject> }
    fn area_geo(gs: &GameState, gd: &GameData, area_id: u8) -> Result<AreaGeo, String> {
        let ad = gs.areas.get(&area_id).ok_or("area")?;
        Ok(AreaGeo { scale: area_scale(gd, area_id), objects: ad.render_objects.clone() })
    }

    /// A new game, as after a restart.
    pub fn start(gd: &GameData) -> (GameState, Player) {
        let mut gs = GameState {
            fcl: FclState::default(), obj_states: HashMap::new(), spots: Vec::new(), spot_idx: 0,
            current_area: gd.db.start_area, area_ids: gd.db.areas.iter().map(|a| a.area_id).collect(),
            areas: HashMap::new(), needs_rebuild: true, pending_goto: None, cinematic: None,
            game_over: true, game_won: false, spirits_meter: 32, last_minute_half: i64::MAX,
            countdown: CASTLE_COUNTDOWN_INIT, countdown_acc: 0.0, keys_collected: Vec::new(),
            hud_message: String::new(), hud_timer: 0.0, hud_queue: VecDeque::new(),
            group_anims: HashMap::new(), anim_acc: 0.0, under_fire: false, sensor_acc: 0.0,
            creature_armed: false, crawling: false, timer: 0.0, intro_active: false, intro_elapsed: 0.0,
            was_blocked: false, last_support: 0.0, last_support_area: 0, fall_frames: 0,
            last_collided: None, inside_ids: HashSet::new(), stand_ids: HashSet::new(),
        };
        let mut player = Player { pos: Vec3::ZERO, yaw: 0.0, pitch: 0.0 };
        restart_game(&mut gs, gd, &mut player);
        (gs, player)
    }

    /// The systems beside player_control, in the port's order.
    pub fn after(gd: &GameData, gs: &mut GameState, sfx: &mut Sfx, dt: f32) {
        if !(gs.game_over || gs.game_won) {
            gs.anim_acc += dt.min(0.1);
            while gs.anim_acc >= GROUP_STEP_SECS {
                gs.anim_acc -= GROUP_STEP_SECS;
                step_area_groups(gs, gd, sfx);
            }
        }
        if !(gs.game_over || gs.game_won) {
            sensor_tick(gs, dt);
        }
        if gs.hud_timer > 0.0 {
            gs.hud_timer -= dt;
        }
        if gs.hud_timer <= 0.0 && !gs.hud_queue.is_empty() {
            if let Some((text, secs)) = gs.hud_queue.pop_front() {
                gs.hud_message = text;
                gs.hud_timer = secs;
            }
        }
    }

    pub fn full_data(dec: Vec<u8>, strings: Vec<String>, riddles: Vec<Riddle>) -> GameData {
        let db = parse_dos_db(&dec).expect("CMEDF");
        let global_conditions = parse_global_conditions(&dec);
        GameData { dec, db, strings, global_conditions, riddles }
    }

    /// Everything a step can change, as one line.
    pub fn describe(gd: &GameData, gs: &GameState, player: &Player) -> (Vec<i64>, Vec<f32>, String) {
        let mut n: Vec<i64> = vec![
            gs.current_area as i64, gs.crawling as i64,
            if gs.game_won { 1 } else if gs.game_over { 2 } else { 0 },
            gs.under_fire as i64, gs.creature_armed as i64, gs.spirits_meter as i64, gs.countdown,
            gs.last_collided.map_or(-1, i64::from), gs.stand_ids.iter().next().map_or(-1, |v| *v as i64),
            gs.cinematic.is_some() as i64, gs.hud_queue.len() as i64,
            gs.fcl.score as i64, gs.fcl.energy as i64, gs.fcl.shield as i64,
        ];
        n.extend(gs.inside_ids.iter().map(|v| *v as i64));
        n.push(-9);
        n.extend(gs.fcl.vars.iter().take(64).map(|v| *v as i64));
        n.extend(gs.fcl.bits.iter().take(33).map(|v| *v as i64));
        let ad = &gs.areas[&gs.current_area];
        for o in &ad.objects {
            let s = gs.obj_states.get(&(ad.area_id, o.id)).copied().unwrap_or_else(|| ad.default_states[&o.id]);
            n.push(s.invisible as i64 + 2 * s.destroyed as i64);
        }
        for (a, b) in &ad.color_remaps {
            n.push(*a as i64 * 16 + *b as i64);
        }
        let mut f = vec![player.pos.x, player.pos.y, player.pos.z, player.yaw, player.pitch, gs.hud_timer, gs.sensor_acc, gs.timer];
        for g in ad.objects.iter().filter(|o| o.obj_type == 15 && !o.group_ops.is_empty()) {
            let st = &gs.group_anims[&(ad.area_id, g.id)];
            n.extend([g.id as i64, st.step as i64, st.active as i64, st.destroyed as i64]);
            f.extend(st.deltas.iter().flatten());
        }
        let status = status_line(&gd.strings, gs.keys_collected.len(), gs.fcl.vars[61], gs.fcl.vars[29], gs.fcl.vars[28]);
        (n, f, format!("{}|{status}", gs.hud_message))
    }
    pub fn ended(gs: &GameState) -> bool {
        gs.game_over || gs.game_won
    }
    pub fn go(gs: &mut GameState, area: u8, entrance: u8) {
        gs.pending_goto = Some((area, entrance));
    }
    /// The middle of some other game.
    pub fn upset(gs: &mut GameState, r: &mut crate::Rng) {
        for b in 1..31 {
            gs.fcl.bits[b] = (r.next() % 2) as u8;
        }
        gs.countdown = 1 + (r.next() % 300) as i64;
    }
    pub fn set_variable(gs: &mut GameState, var: usize, value: i32) {
        gs.fcl.vars[var] = value;
    }
    pub fn strengthen(gs: &mut GameState) {
        gs.fcl.shield = 24;
        gs.fcl.vars[29] = 24;
    }
    pub fn volumes(gs: &GameState) -> &[(u8, [f32; 3], [f32; 3])] {
        &gs.areas[&gs.current_area].shot_targets
    }
    pub fn place(p: &mut Player, pos: [f32; 3], yaw: f32) {
        p.pos = pos.into();
        p.yaw = yaw;
        p.pitch = 0.0;
    }
}
use original::*;

pub fn data(dec: Vec<u8>, strings: Vec<String>, riddles: Vec<freescape_data::Riddle>) -> GameData {
    full_data(dec, strings, riddles)
}

const STEPS: u64 = 300;

pub fn dump(o: &mut String, gd: &GameData, areas: &[u8], round: u64) {
    let r = &mut Rng(0x0123_4567_89AB_CDEF + round);
    {
        for &area in areas {
            writeln!(o, "play {area} {round} ").unwrap();
            let (mut gs, mut player) = start(gd);
            let entrance = (r.next() % 32) as u8;
            go(&mut gs, area, entrance);
            if round == 1 {
                upset(&mut gs, r);
            }
            let mut held = 0;
            for _ in 0..STEPS {
                let dt = [1.0 / 60.0, 1.0 / 30.0, 0.1][(r.next() % 3) as usize];
                if r.next() % 12 == 0 {
                    held = r.next() % 16;
                }
                let look = [(r.next() % 41) as f32 - 20.0, (r.next() % 21) as f32 - 10.0];
                let act = r.next() % 24;
                let (jump, pick, off) = (r.next() % 10, r.next(), r.next() % 6);
                // Before an object, looking at it: programs get something to do.
                if jump == 0 && !volumes(&gs).is_empty() {
                    let v = volumes(&gs);
                    let (_, lo, hi) = v[(pick % v.len() as u64) as usize];
                    let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
                    place(&mut player, [mid[0], mid[1], hi[2] + off as f32], 0.0);
                }
                let mut keys = Vec::new();
                for (bit, k) in [KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD].into_iter().enumerate() {
                    if held >> bit & 1 == 1 {
                        keys.push(k);
                    }
                }
                let mut buttons = Vec::new();
                match act {
                    0 | 1 => buttons.push(MouseButton::Left),
                    2 | 3 => keys.push(KeyCode::KeyF),
                    4 => keys.push(KeyCode::KeyC),
                    5 => keys.push(KeyCode::KeyR),
                    6 => set_variable(&mut gs, [28, 30, 31, 32, 61, 8, 1, 2][(r.next() % 8) as usize], (r.next() % 30) as i32),
                    7 => strengthen(&mut gs),
                    _ => {}
                }
                let again = act == 5 && ended(&gs);
                let mut sfx = Sfx(Some(Bank::default()));
                let mut shots = Vec::new();
                let motion = Motion { delta: if jump == 0 { Vec2::ZERO } else { Vec2::from(look) } };
                let mut cursor = Cursor { grab_mode: CursorGrabMode::Locked };
                frame(gd, &mut gs, &mut player, &Time(dt), &Keys(keys), &Keys(buttons), &motion, &mut cursor,
                    &Bot::default(), &mut sfx, &mut shots, &mut Flash(0.0));
                after(gd, &mut gs, &mut sfx, dt);
                if again {
                    go(&mut gs, area, entrance);
                }

                let (n, f, text) = describe(gd, &gs, &player);
                write!(o, "step ").unwrap();
                n.iter().for_each(|v| write!(o, "{v} ").unwrap());
                f.iter().chain(shots.iter().flatten()).for_each(|v| write!(o, "{} ", (v + 0.0).to_bits()).unwrap());
                let bank = sfx.0.unwrap();
                write!(o, "{} ", bank.hush as i64).unwrap();
                bank.ids.iter().for_each(|v| write!(o, "{v} ").unwrap());
                writeln!(o, "{} ", text.replace('\n', "/")).unwrap();
            }
        }
    }
}
