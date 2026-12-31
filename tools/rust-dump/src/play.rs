//! The reference side of src/tools/dump_play.blood: random play with FreescapeBevy's own code (see
//! build.rs). Only keyboard, mouse, clock and sound are made up here.

use crate::Rng;
use glam::{Vec2, Vec3};
use std::fmt::Write;

#[allow(dead_code, unused, mismatched_lifetime_syntaxes)]
pub mod original {
    use crate::palette;
    use freescape_data::rules::{Ending, Gait, GameEvent};
    use freescape_data::*;
    use glam::{Vec2, Vec3};
    use messages::{Kind, Messages};
    use play::{Play, PlayerInput};
    use std::collections::HashMap;

    macro_rules! println { ($($t:tt)*) => { {} }; }

    pub mod play {
        include!(concat!(env!("OUT_DIR"), "/play.rs"));
    }
    pub mod messages {
        include!(concat!(env!("OUT_DIR"), "/messages.rs"));
        impl Messages {
            pub fn waiting_count(&self) -> usize {
                self.waiting.len()
            }
        }
    }
    pub mod control {
        include!(concat!(env!("OUT_DIR"), "/control.rs"));
    }
    include!(concat!(env!("OUT_DIR"), "/original.rs"));

    pub struct Time(pub f32);
    impl Time {
        fn delta_secs(&self) -> f32 {
            self.0
        }
    }
    #[derive(PartialEq, Clone, Copy)]
    pub enum KeyCode { KeyR, Enter, Space, Escape, KeyC, KeyF, KeyW, KeyA, KeyS, KeyD, ShiftLeft }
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
    pub mod sfx {
        pub const BUMP: u8 = 32;
        #[derive(Default)]
        pub struct SoundBank { pub hush: bool, pub ids: Vec<u8> }
        impl SoundBank {
            pub fn stop_all(&mut self) {
                self.hush = true;
                self.ids.clear();
            }
            pub fn play(&mut self, id: u8) {
                self.ids.push(id);
            }
        }
    }
    pub struct Sfx(pub Option<sfx::SoundBank>);
    pub struct Flash(pub f32);

    /// Sines rounded the way Blood does it, to the nearest number. Those of Windows are off by the
    /// last bit for one angle in a thousand.
    pub trait Exact {
        fn exact_sin_cos(self) -> (f32, f32);
    }
    impl Exact for f32 {
        fn exact_sin_cos(self) -> (f32, f32) {
            ((self as f64).sin() as f32, (self as f64).cos() as f32)
        }
    }

    /// Directions with plain sines: a quaternion gives other last bits.
    struct Quat([f32; 2]);
    enum EulerRot { YXZ }
    impl Quat {
        fn from_euler(_: EulerRot, yaw: f32, pitch: f32, _: f32) -> Quat {
            Quat([yaw, pitch])
        }
        fn from_rotation_y(yaw: f32) -> Quat {
            Quat([yaw, 0.0])
        }
    }
    impl std::ops::Mul<Vec3> for Quat {
        type Output = Vec3;
        fn mul(self, v: Vec3) -> Vec3 {
            let [(sy, cy), (sp, cp)] = self.0.map(Exact::exact_sin_cos);
            match v {
                Vec3::NEG_Z => Vec3::new(-sy * cp, sp, -cy * cp),
                Vec3::X => Vec3::new(cy, 0.0, -sy),
                _ => unreachable!(),
            }
        }
    }

    fn default<T: Default>() -> T {
        T::default()
    }
    fn spawn_shot_tracer(c: &mut Vec<[f32; 7]>, _: &mut (), _: &mut (), o: Vec3, d: Vec3, dist: f32, _: f32) {
        let d = d.normalize_or_zero();
        c.push([o.x, o.y, o.z, d.x, d.y, d.z, dist]);
    }

    pub fn full_data(dec: Vec<u8>, strings: Vec<String>, riddles: Vec<Riddle>) -> GameData {
        let db = parse_dos_db(&dec).expect("CMEDF");
        let global_conditions = parse_global_conditions(&dec);
        GameData { dec, db, strings, global_conditions, riddles }
    }

    /// The database, and all areas as the original loads them.
    pub fn castle(gd: &GameData) -> &CastleDb {
        &gd.db
    }
    /// One area, with its private parts readable from outside.
    pub struct Level {
        ad: AreaData,
    }
    impl Level {
        pub fn new(gd: &GameData, id: u8) -> Level {
            let mut gs = GameState::new(gd);
            Level { ad: gs.areas.remove(&id).expect("area") }
        }
        pub fn head(&self) -> (&str, [[f32; 3]; 2]) {
            (&self.ad.name, [self.ad.sky, self.ad.under_fire_bg])
        }
        pub fn volumes(&self) -> &[(u8, [f32; 3], [f32; 3])] {
            &self.ad.shot_targets
        }
        pub fn objects(&self) -> &[FObject] {
            &self.ad.objects
        }
        pub fn shown(&self) -> impl Iterator<Item = &FObject> {
            self.ad.render_objects.iter().filter(|o| match self.ad.default_states.get(&o.id) {
                Some(s) => !(s.invisible || s.destroyed),
                None => o.flags & 0xA0 == 0,
            })
        }
        pub fn separate(&self, p: [f32; 3]) -> [f32; 3] {
            separate_camera_from_wall(&self.ad.shot_targets, p.into(), 0.094).into()
        }
    }

    /// A game with its player and its picture.
    pub struct Session<'a> {
        gd: &'a GameData,
        play: Play,
        gs: GameState,
        player: Player,
        standing: Option<Gait>,
        pub sfx: Sfx,
        pub shots: Vec<[f32; 7]>,
    }
    impl<'a> Session<'a> {
        pub fn new(gd: &'a GameData) -> Self {
            let (play, mut gs) = (Play::new(gd), GameState::new(gd));
            let mut player = Player { pos: Vec3::ZERO, yaw: 0.0, pitch: 0.0 };
            play.show(&mut gs, &mut player, true, true);
            let sfx = Sfx(Some(sfx::SoundBank::default()));
            Session { gd, play, gs, player, standing: None, sfx, shots: Vec::new() }
        }
        pub fn put(&mut self, area: u8, entrance: u8, eyes: Option<Vec3>) {
            self.play.put(area, entrance, eyes);
            follow(&mut self.play, self.gd, &mut self.gs, &mut self.player, &mut self.sfx, true);
        }
        pub fn frame(&mut self, dt: f32, keys: Vec<KeyCode>, buttons: Vec<MouseButton>, delta: Vec2) {
            let mut cursor = Cursor { grab_mode: CursorGrabMode::Locked };
            frame(
                self.gd, &mut self.play, &mut self.gs, &mut self.player, &mut self.sfx, &mut Flash(0.0),
                &mut control::ControlIntent::default(), &Time(dt), &Keys(keys), &Keys(buttons), &Motion { delta },
                &mut cursor, &mut self.standing, &mut self.shots,
            );
            self.gs.messages.tick(dt);
        }
        pub fn ended(&self) -> bool {
            self.play.game.ending().is_some()
        }
        pub fn area(&self) -> u8 {
            self.gs.current_area
        }
        pub fn volumes(&self) -> &[(u8, [f32; 3], [f32; 3])] {
            &self.gs.areas[&self.gs.current_area].shot_targets
        }
        pub fn state(&mut self) -> &mut FclState {
            &mut self.play.game.state
        }
        /// Everything a frame can change: numbers, moved objects, floats, sounds and texts.
        pub fn describe(&self) -> (Vec<i64>, Vec<(u8, [f32; 3])>, Vec<f32>, String) {
            let gs = &self.gs;
            let mut n = vec![
                gs.current_area as i64,
                match gs.gait { Gait::Crawl => 0, Gait::Walk => 1, Gait::Run => 2 },
                crate::rules::ending(gs.ending) as i64,
                gs.under_fire as i64,
                self.play.in_cut() as i64,
                gs.messages.waiting_count() as i64,
            ];
            let ad = &gs.areas[&gs.current_area];
            n.extend(ad.color_remaps.iter().map(|(a, b)| *a as i64 * 16 + *b as i64));
            n.push(-9);
            for o in &ad.render_objects {
                if gs.obj_states.get(&(ad.area_id, o.id)).is_some_and(|s| s.invisible || s.destroyed) {
                    n.push(o.id as i64);
                }
            }
            let by = group_delta_map(gs, ad);
            let moved = ad.render_objects.iter().filter_map(|o| Some((o.id, *by.get(&o.id)?))).collect();
            let mut f = self.player.pos.to_array().to_vec();
            f.extend([self.player.yaw, self.player.pitch]);
            if !gs.under_fire {
                f.extend(camera(gs, &self.player).to_array());
            }
            let status = status_line(&self.gd.strings, gs.keys, gs.score, gs.strength.0, gs.spirits);
            (n, moved, f, format!("{}|{status}", gs.messages.text()))
        }
    }
}
use original::*;

pub fn data(dec: Vec<u8>, strings: Vec<String>, riddles: Vec<freescape_data::Riddle>) -> GameData {
    full_data(dec, strings, riddles)
}

const STEPS: u64 = 400;

pub fn dump(o: &mut String, gd: &GameData, round: u64) {
    let r = &mut Rng(0x0123_4567_89AB_CDEF + round);
    let floats = |o: &mut String, list: &[f32]| list.iter().for_each(|v| write!(o, "{} ", (v + 0.0).to_bits()).unwrap());
    for area in castle(gd).areas.iter().map(|a| a.area_id).filter(|a| *a != 255) {
        writeln!(o, "play {area} {round} ").unwrap();
        let mut s = Session::new(gd);
        let entrance = (r.next() % 32) as u8;
        s.put(area, entrance, None);
        if round > 0 {
            for b in 1..31 {
                s.state().bits[b] = (r.next() % 2) as u8;
            }
        }
        let mut held = 0;
        for _ in 0..STEPS {
            let dt = [1.0 / 120.0, 1.0 / 60.0, 1.0 / 60.0, 1.0 / 30.0, 0.1, 0.4][(r.next() % 6) as usize];
            if r.next() % 12 == 0 {
                held = r.next() % 16;
            }
            let look = [(r.next() % 41) as f32 - 20.0, (r.next() % 21) as f32 - 10.0];
            let act = r.next() % 28;
            let (jump, pick, off) = (r.next() % 16, r.next(), r.next() % 6);
            s.shots.clear();
            s.sfx = Sfx(Some(sfx::SoundBank::default()));
            // Before an object, looking some way: programs get something to do.
            if jump == 0 && !s.volumes().is_empty() && !s.ended() {
                let v = s.volumes();
                let (_, lo, hi) = v[(pick % v.len() as u64) as usize];
                let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5);
                s.put(s.area(), entrance, Some(Vec3::new(mid[0], mid[1], hi[2] + off as f32)));
            }
            let mut keys = Vec::new();
            for (bit, k) in [KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD].into_iter().enumerate() {
                if held >> bit & 1 == 1 {
                    keys.push(k);
                }
            }
            let mut buttons = Vec::new();
            match act {
                0..=2 => buttons.push(MouseButton::Left),
                3..=5 => keys.push(KeyCode::KeyF),
                6 => keys.push(KeyCode::KeyC),
                7 => keys.push(KeyCode::KeyR),
                8 => keys.push(KeyCode::ShiftLeft),
                9 => {
                    let var = [28, 30, 31, 32, 61, 8, 1, 2][(r.next() % 8) as usize];
                    s.state().vars[var] = (r.next() % 30) as i32;
                }
                10 => s.state().vars[29] = 24,
                _ => {}
            }
            let again = act == 7 && s.ended();
            s.frame(dt, keys, buttons, Vec2::from(look));
            if again {
                s.put(area, entrance, None);
            }

            let (n, moved, f, text) = s.describe();
            write!(o, "step ").unwrap();
            n.iter().for_each(|v| write!(o, "{v} ").unwrap());
            for (id, by) in &moved {
                write!(o, "{id} ").unwrap();
                floats(o, by);
            }
            floats(o, &f);
            s.shots.iter().for_each(|t| floats(o, t));
            let bank = s.sfx.0.as_ref().unwrap();
            write!(o, "{} ", bank.hush as i64).unwrap();
            bank.ids.iter().for_each(|v| write!(o, "{v} ").unwrap());
            writeln!(o, "{} ", text.replace('\n', "/")).unwrap();
        }
    }
}
