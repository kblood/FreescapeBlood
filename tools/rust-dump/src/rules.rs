//! The reference side of src/tools/dump_rules.blood: the same play on the original's rules.

use crate::Rng;
use freescape_data::rules::*;
use freescape_data::Condition;
use std::fmt::Write;

const STEPS: u64 = 150;
const VARS: [usize; 8] = [28, 29, 31, 32, 61, 62, 8, 1];
const DIRECTIONS: [[f32; 2]; 5] = [[0.0, 0.0], [1.0, 0.0], [0.6, -0.8], [-0.707, 0.707], [0.0, 1.0]];

fn floats(o: &mut String, list: &[f32]) {
    for v in list {
        write!(o, "{} ", (v + 0.0).to_bits()).unwrap();
    }
}

fn spread(r: &mut Rng, half: u64) -> f32 {
    (r.next() % (half * 32)) as f32 / 16.0 - half as f32
}

pub fn ending(e: Option<Ending>) -> u8 {
    match e {
        None => 0,
        Some(Ending::Won) => 1,
        Some(Ending::NoStrength) => 2,
        Some(Ending::Fallen) => 3,
        Some(Ending::Crushed) => 4,
        Some(Ending::Timeout) => 5,
    }
}

fn events(o: &mut String, list: &[GameEvent]) {
    use GameEvent::*;
    for e in list {
        match *e {
            Goto { area, entrance } => write!(o, "goto {area} {entrance} "),
            Code { area, id, trigger } => {
                let t = match trigger {
                    Condition::Collided => 0,
                    Condition::Timeout => 1,
                    Condition::Shot => 2,
                    Condition::Activated => 3,
                    #[allow(unreachable_patterns)]
                    _ => 4,
                };
                write!(o, "code {area} {id} {t} ")
            }
            Object { area, id, visible, destroyed } => write!(o, "object {area} {id} {} {} ", visible as u8, destroyed as u8),
            Bit { bit, set } => write!(o, "bit {bit} {} ", set as u8),
            Key(k) => write!(o, "key {k} "),
            ClearMessages => write!(o, "clear "),
            Message(m) => write!(o, "message {m} "),
            Riddle(r) => write!(o, "riddle {r} "),
            Sound { id, sync } => write!(o, "sound {id} {} ", sync as u8),
            Bump => write!(o, "bump "),
            Climbed => write!(o, "climbed "),
            Fell { cells } => write!(o, "fell {cells} "),
            Hurt { strength, by } => {
                let by = match by {
                    HurtBy::Fall => 0,
                    HurtBy::Ghost => 1,
                    HurtBy::Object => 2,
                };
                write!(o, "hurt {strength} {by} ")
            }
            StartAnim { area, id } => write!(o, "anim {area} {id} "),
            Spfx { area, src, dst } => write!(o, "spfx {area} {src} {dst} "),
            Redraw => write!(o, "redraw "),
            Delay(t) => write!(o, "delay {t} "),
            Ended(e) => write!(o, "ended {} ", ending(Some(e))),
        }
        .unwrap();
    }
}

fn state(o: &mut String, w: &World, areas: &[u8], g: &Game, all: bool) {
    let here = g.area(w);
    let gait = match g.gait() {
        Gait::Crawl => 0,
        Gait::Walk => 1,
        Gait::Run => 2,
    };
    write!(
        o,
        "at {here} {} {} {} {} {gait} {} {} {} {} ",
        g.ticks(), g.strength(), g.score(), g.spirits_position(), g.crawling() as u8, g.ready_to_shoot() as u8,
        g.ghost_in_area(w) as u8, ending(g.ending())
    )
    .unwrap();
    for v in g.player().position {
        write!(o, "{v} ").unwrap();
    }
    floats(o, &g.position());
    floats(o, &g.view_angles());
    for k in g.keys() {
        write!(o, "{k} ").unwrap();
    }
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    let mut mix = |v: u64| h = (h ^ v).wrapping_mul(0x100_0000_01B3);
    g.state.bits.iter().for_each(|b| mix(*b as u64));
    (0..=255).for_each(|v| mix(g.var(v) as u32 as u64));
    for area in areas.iter().copied().filter(|a| all || *a == here) {
        for id in 0..=255u8 {
            let Some(s) = g.object_state(w, area, id) else { continue };
            mix(id as u64 * 4 + s.invisible as u64 + s.destroyed as u64 * 2);
            g.origin(w, area, id).unwrap().iter().for_each(|v| mix(*v as u64));
        }
    }
    writeln!(o, "{h}").unwrap();
}

fn pick_number(p: Pick) -> i32 {
    match p {
        Pick::Nothing => -2,
        Pick::Floor => -1,
        Pick::Object(id) => id as i32,
    }
}

pub fn play(o: &mut String, w: &World, round: u64) {
    let mut r = Rng(0x0123_4567_89AB_CDEF + round);
    let areas: Vec<u8> = w.area_ids().collect();
    let gaits = [Gait::Crawl, Gait::Walk, Gait::Run];
    let dirs = [StepDir::Forward, StepDir::Back, StepDir::Left, StepDir::Right];
    let set = |g: &mut Game, v: usize, to: i32| {
        g.state.vars[v] = to;
    };
    for &area in &areas {
        writeln!(o, "area {area} ").unwrap();
        let mut g = Game::new(w, round % 2 == 1);
        events(o, g.events());
        state(o, w, &areas, &g, true);
        for n in 0..STEPS {
            if g.ending().is_some() || n == 0 {
                g = Game::new(w, r.next() % 2 == 1);
                if round > 0 {
                    for b in 1..33 {
                        g.state.bits[b] = (r.next() % 2) as u8;
                    }
                }
                g.goto(w, area, (r.next() % 40) as u8);
                write!(o, "new ").unwrap();
                events(o, g.events());
            }
            if r.next() % 3 == 0 && g.strength() < 10 {
                set(&mut g, 29, 20);
            }
            let act = r.next() % 24;
            write!(o, "{act} ").unwrap();
            match act {
                0..=6 => {
                    let here = g.area(w);
                    let mut id = 0;
                    for _ in 0..60 {
                        let i = (r.next() % 256) as u8;
                        if id == 0 && g.is_present(w, here, i) {
                            id = i;
                        }
                    }
                    let at = g.origin(w, here, id).unwrap_or([64, 8, 64]);
                    let scale = w.scale(here).unwrap();
                    let away = if act < 3 { 40 } else { 200 };
                    let p = at.map(|c| 32.0 * c as f32 / scale as f32 + spread(&mut r, away));
                    g.place(p);
                    write!(o, "{id} ").unwrap();
                    if let Some(v) = g.aim_at(w, id) {
                        write!(o, "aim ").unwrap();
                        floats(o, &v);
                        g.look(v[0], v[1]);
                    }
                    let reach = match g.reach(w, id) {
                        None => -1,
                        Some(Reach::Ok) => 0,
                        Some(Reach::TooFar) => 1,
                        Some(Reach::TooLarge) => 2,
                    };
                    write!(o, "reach {reach} ").unwrap();
                    for e in g.embedded_in(w) {
                        write!(o, "{e} ").unwrap();
                    }
                    match act % 3 {
                        0 => g.activate(w, [0.0; 2]),
                        1 => g.shoot(w, [0.0; 2]),
                        _ => g.pass_ticks(w, 1),
                    };
                }
                7..=12 => {
                    let d = DIRECTIONS[(r.next() % 5) as usize];
                    let seconds = if r.next() % 4 == 0 { 0.1 } else { 0.02 };
                    for _ in 0..1 + r.next() % 40 {
                        if g.ending().is_some() {
                            break;
                        }
                        events(o, g.smooth_move(w, d, seconds));
                        events(o, g.pass_ticks(w, 1));
                    }
                    g.smooth_move(w, [0.0; 2], seconds);
                }
                13..=15 => {
                    let heading = (r.next() % 72) as f32 * 5.0;
                    let dir = dirs[(r.next() % 4) as usize];
                    for _ in 0..r.next() % 6 {
                        g.step(w, heading, dir);
                        if g.ending().is_some() {
                            break;
                        }
                        events(o, g.events());
                    }
                }
                16 => {
                    g.set_gait(w, gaits[(r.next() % 3) as usize]);
                }
                17 | 18 => {
                    let yaw = (r.next() % 3600) as f32 / 10.0;
                    g.look(yaw, (r.next() % 1800) as f32 / 10.0 - 90.0);
                    write!(o, "pick {} ", pick_number(g.pick(w, [0.0; 2]))).unwrap();
                    let from = g.position().map(|v| v + spread(&mut r, 30));
                    let way = [0; 3].map(|_| spread(&mut r, 4));
                    let (p, d) = g.ray(w, from, way);
                    write!(o, "ray {} ", pick_number(p)).unwrap();
                    floats(o, &[d]);
                    if act == 17 {
                        g.shoot(w, [0.0; 2]);
                    } else {
                        g.activate(w, [0.0; 2]);
                    }
                }
                19 | 20 => {
                    g.pass_ticks(w, (r.next() % 120) as u32);
                }
                21 => {
                    g.pass_ticks(w, if r.next() % 20 == 0 { 200000 } else { 510 });
                }
                22 => {
                    let there = if r.next() % 2 == 0 { area } else { areas[(r.next() % areas.len() as u64) as usize] };
                    g.goto(w, there, (r.next() % 40) as u8);
                }
                _ => {
                    let v = VARS[(r.next() % 8) as usize];
                    set(&mut g, v, (r.next() % 30) as i32);
                    let b = (1 + r.next() % 32) as usize;
                    g.state.bits[b] = 1 - g.state.bits[b];
                    g.pass_ticks(w, 1);
                }
            }
            events(o, g.events());
            state(o, w, &areas, &g, n % 25 == 0);
        }
    }
}

pub fn route(o: &mut String, w: &World, text: &str) {
    use freescape_data::route::Route;
    let route = Route::parse(text).expect("route");
    let areas: Vec<u8> = w.area_ids().collect();
    let mut g = Game::new(w, route.princess);
    let mut steps = 0;
    for ((area, id, _), inputs) in &route.stages {
        write!(o, "goal {area} {id} ").unwrap();
        state(o, w, &areas, &g, true);
        for i in inputs {
            let mut log = Vec::new();
            i.apply(w, &mut g, true, &mut log);
            events(o, &log);
            state(o, w, &areas, &g, false);
            steps += 1;
        }
    }
    writeln!(o, "end {} {steps} ", ending(g.ending())).unwrap();
}
