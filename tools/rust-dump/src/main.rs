//! The reference side of tools/parity.sh: writes the same text as src/tools/dump.blood,
//! from the Rust crate freescape-data. Use:
//! rust-dump DATA_DIR OUT_FILE [ROUND]; with a ROUND, 0 or 1, it writes random play instead.

use freescape_data as fd;
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

mod engine;
mod play;
#[allow(dead_code, unused_mut)]
#[path = "../../../../FreescapeBevy/crates/freescape-engine/src/geom.rs"]
mod geom;
#[allow(dead_code, unused_mut)]
#[path = "../../../../FreescapeBevy/crates/freescape-engine/src/palette.rs"]
mod palette;
#[allow(dead_code, unused_mut)]
#[path = "../../../../FreescapeBevy/crates/freescape-engine/src/raster.rs"]
mod raster;

struct World {
    current: u8,
    known: HashSet<u8>,
    objects: HashMap<(u8, u8), fd::ObjState>,
}

impl fd::AreaView for World {
    fn current_area(&self) -> u8 {
        self.current
    }
    fn object(&self, area: u8, id: u8) -> Option<fd::ObjState> {
        self.objects.get(&(area, id)).copied()
    }
    fn set_object(&mut self, area: u8, id: u8, state: fd::ObjState) {
        self.objects.insert((area, id), state);
    }
    fn has_area(&self, area: u8) -> bool {
        self.known.contains(&area)
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33
    }
}

fn bytes(o: &mut String, name: &str, data: &[u8]) {
    write!(o, "{name} ").unwrap();
    for b in data {
        write!(o, "{b} ").unwrap();
    }
}

fn digest(o: &mut String, name: &str, data: Option<&[u8]>) {
    match data {
        Some(d) => {
            let h = d.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &b| {
                (h ^ b as u64).wrapping_mul(0x100_0000_01B3)
            });
            writeln!(o, "{name} {} {h}", d.len()).unwrap();
        }
        None => writeln!(o, "{name} none ").unwrap(),
    }
}

fn program(o: &mut String, name: &str, p: &[fd::FclInstruction]) {
    for i in p {
        writeln!(
            o,
            "{name} {} {} {} {} {} {} ",
            i.condition.name(), i.token, i.opcode, i.source, i.destination, i.additional
        )
        .unwrap();
    }
}

fn runs(o: &mut String, p: &[fd::FclInstruction], world: &mut World, rng: &mut Rng) {
    use fd::{AreaView, Condition::*};
    for t in [Collided, Timeout, Shot, Activated] {
        let mut s = fd::FclState::default();
        for b in 0..33 {
            s.bits[b] = (rng.next() % 2) as u8;
        }
        for v in 0..256 {
            s.vars[v] = (rng.next() % 300) as i32 - 20;
        }
        s.score = s.vars[61];
        s.energy = (rng.next() % 101) as i32;
        s.shield = (rng.next() % 25) as i32;
        if rng.next() % 2 == 0 {
            for v in 0..256 {
                s.vars[v] %= 3;
            }
        }
        let before = s.vars.clone();
        let fx = fd::execute_stream(p, t, world, &mut s);
        write!(o, "run {} {} {} {} {} ", t.name(), fx.executed as u8, s.score, s.energy, s.shield).unwrap();
        bytes(o, "bits", &s.bits);
        write!(o, "vars ").unwrap();
        for v in 0..s.vars.len() {
            if s.vars[v] != before[v] {
                write!(o, "{v} {} ", s.vars[v]).unwrap();
            }
        }
        bytes(o, "print", &s.printed);
        write!(o, "goto ").unwrap();
        for (a, e) in &s.gotos {
            write!(o, "{a} {e} ").unwrap();
        }
        if let Some(c) = &s.cinematic {
            write!(o, "cinematic {} ", c.trailing_from).unwrap();
            for (a, e) in &c.steps {
                write!(o, "{a} {e} ").unwrap();
            }
        }
        write!(o, "mutated ").unwrap();
        for &(a, id) in &fx.mutated {
            write!(o, "{a} {id} ").unwrap();
            if let Some(x) = world.object(a, id) {
                write!(o, "{} {} ", x.invisible as u8, x.destroyed as u8).unwrap();
            }
        }
        write!(o, "sounds ").unwrap();
        for (id, sync) in &fx.sounds {
            write!(o, "{id} {} ", *sync as u8).unwrap();
        }
        bytes(o, "anims", &fx.anims);
        write!(o, "spfx ").unwrap();
        for (a, b) in &fx.spfx {
            write!(o, "{a} {b} ").unwrap();
        }
        writeln!(o).unwrap();
    }
}

fn ids(objects: &[fd::FObject]) -> Vec<u8> {
    objects.iter().map(|x| x.id).collect()
}

fn object(o: &mut String, x: &fd::FObject, scale: u8) {
    write!(o, "object {} {} {} ", x.obj_type, x.flags, x.id).unwrap();
    bytes(o, "pos", &x.pos_units);
    bytes(o, "size", &x.size_units);
    write!(o, "world ").unwrap();
    for v in x.pos_units {
        write!(o, "{} ", (fd::world_coord(v, scale) * 1000.0) as i64).unwrap();
    }
    bytes(o, "colors", &x.colors);
    bytes(o, "ordinates", &x.ordinates);
    bytes(o, "children", &x.child_ids);
    write!(o, "offsets ").unwrap();
    for v in x.offset1.iter().chain(&x.offset2) {
        write!(o, "{v} ").unwrap();
    }
    bytes(o, "fcl", &x.fcl_bytes);
    writeln!(o).unwrap();
    for g in &x.group_ops {
        write!(o, "step {} ", g.opcode).unwrap();
        bytes(o, "pos", &g.position);
        bytes(o, "if", &g.condition);
        writeln!(o).unwrap();
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |name: &str| std::fs::read(format!("{}/{name}", args[1])).expect(name);
    let o = &mut String::new();
    if let Some(round) = args.get(3) {
        let lang = fd::rolling_xor_decrypt(&read("CMLE"), 24);
        let (strings, riddles) = (fd::read_lang_strings(&lang, 0x11, 400), fd::parse_castle_riddles(&lang));
        let db = fd::rolling_xor_decrypt(&read("CMEDF"), 24);
        let areas: Vec<u8> =
            fd::parse_dos_db(&db).expect("CMEDF").areas.iter().map(|a| a.area_id).filter(|a| *a != 255).collect();
        play::dump(o, &play::data(db, strings, riddles), &areas, round.parse().expect("ROUND"));
        std::fs::write(&args[2], o).expect("write");
        return;
    }

    let exe = read("CME.EXE");
    let image = fd::unpack::unpack_exe(&exe);
    if let Some(img) = &image {
        digest(o, "background", fd::bin_img::decode_planar_rows(img, 0x1C700, 18, 504).as_deref());
        for g in fd::unpack::load_font_glyphs(&exe).unwrap_or_default() {
            bytes(o, "glyph", &g);
            writeln!(o).unwrap();
        }
    }
    digest(o, "image", image.as_deref());
    let dat = read("CME.DAT");
    digest(o, "border", fd::bin_img::decode_castle_border(&dat).as_deref());
    digest(o, "border_rgba", fd::bin_img::border_rgba(&dat).map(|b| b.2).as_deref());

    let lang = fd::rolling_xor_decrypt(&read("CMLE"), 24);
    let strings = fd::read_lang_strings(&lang, 0x11, 400);
    for s in &strings {
        writeln!(o, "string {s} ").unwrap();
    }
    let riddles = fd::parse_castle_riddles(&lang);
    for r in &riddles {
        writeln!(o, "riddle {} {} ", r.origin.0, r.origin.1).unwrap();
        for l in &r.lines {
            writeln!(o, "line {} {} {} ", l.dx, l.dy, l.text).unwrap();
        }
    }

    let db = fd::rolling_xor_decrypt(&read("CMEDF"), 24);
    let castle = fd::parse_dos_db(&db).expect("CMEDF");
    write!(o, "castle {} {} {} ", castle.number_of_areas, castle.start_area, castle.start_entrance).unwrap();
    for c in 0..16 {
        write!(o, "{} ", fd::map_ega_color(&castle.color_map, c)).unwrap();
    }
    writeln!(o).unwrap();

    let mut world = World { current: castle.start_area, known: HashSet::new(), objects: HashMap::new() };
    let mut lists = Vec::new();
    let mut pool = Vec::new();
    for a in &castle.areas {
        let objects = fd::parse_area_objects(&db, a.offset, a.object_count, a.scale).expect("objects");
        world.known.insert(a.area_id);
        for x in &objects {
            let state = fd::ObjState { invisible: x.initially_invisible(), destroyed: false };
            world.objects.insert((a.area_id, x.id), state);
        }
        if a.area_id == 255 {
            pool = objects.clone();
        }
        lists.push(objects);
    }

    engine::dump(o, engine::game_data(db.clone(), strings.clone()));

    let mut rng = Rng(0x1234_5678_9ABC_DEF0);
    for (a, list) in castle.areas.iter().zip(&lists) {
        world.current = a.area_id;
        write!(o, "area {} {} ", a.offset, a.c_ptr).unwrap();
        let header = [a.flags, a.object_count, a.area_id, a.scale, a.usual_bg, a.under_fire_bg, a.paper, a.ink, a.name_index];
        bytes(o, "header", &header);
        bytes(o, "extra", &a.extra_colors);
        let name = fd::resolve_area_name(&strings, a.area_id, a.name_index).unwrap_or("(none)".into());
        writeln!(o, "{} {} {name} ", a.sky_color(), a.ground_color()).unwrap();
        for x in list {
            object(o, x, a.scale);
            if x.obj_type != 15 {
                let p = fd::parse_fcl(&x.fcl_bytes);
                program(o, "fcl", &p);
                if !p.is_empty() {
                    runs(o, &p, &mut world, &mut rng);
                }
            }
        }
        for c in fd::object_connections(list) {
            bytes(o, "connection", &[c.object_id, c.target_area, c.target_entrance]);
            writeln!(o).unwrap();
        }
        bytes(o, "apertures", &fd::area_apertures(list));
        writeln!(o).unwrap();
        let wanted = fd::global_structure_ids(list);
        bytes(o, "globals", &wanted);
        writeln!(o).unwrap();
        bytes(o, "merged", &ids(&fd::merge_global_objects(list, &pool, &wanted)));
        writeln!(o).unwrap();
        let mut haunted = list.clone();
        write!(o, "{} ", if fd::has_mapped_sensor(&haunted) { "sensor" } else { "quiet" }).unwrap();
        fd::import_ghost_groups(&mut haunted, &pool);
        bytes(o, "ghosts", &ids(&haunted));
        writeln!(o).unwrap();
        for block in fd::parse_area_conditions(&db, a.offset, a.c_ptr) {
            let p = fd::parse_fcl(&block);
            program(o, "condition", &p);
            runs(o, &p, &mut world, &mut rng);
        }
    }
    for block in fd::parse_global_conditions(&db) {
        let p = fd::parse_fcl(&block);
        program(o, "global", &p);
        runs(o, &p, &mut world, &mut rng);
    }

    for n in 0..3000u64 {
        let mut b = Vec::new();
        for _ in 0..1 + rng.next() % 30 {
            let first = (rng.next() % 4) * 64 * (n % 2) + rng.next() % 50;
            b.push(first as u8);
            for _ in 0..rng.next() % 3 {
                b.push(rng.next() as u8);
            }
        }
        world.current = castle.areas[(rng.next() % castle.areas.len() as u64) as usize].area_id;
        let p = fd::parse_fcl(&b);
        bytes(o, "random", &b);
        writeln!(o).unwrap();
        program(o, "fcl", &p);
        runs(o, &p, &mut world, &mut rng);
    }
    const STRUCTURE: [u8; 20] = [11, 14, 30, 31, 32, 33, 46, 47, 44, 45, 44, 45, 45, 45, 45, 12, 29, 9, 34, 5];
    const STRUCTURE_ARGS: [u8; 20] = [2, 2, 1, 1, 2, 2, 2, 2, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1];
    for _ in 0..3000 {
        let mut b = Vec::new();
        for _ in 0..4 + rng.next() % 24 {
            let pick = (rng.next() % 20) as usize;
            b.push(STRUCTURE[pick]);
            for _ in 0..STRUCTURE_ARGS[pick] {
                b.push((rng.next() % 40) as u8);
            }
        }
        world.current = castle.areas[(rng.next() % castle.areas.len() as u64) as usize].area_id;
        runs(o, &fd::parse_fcl(&b), &mut world, &mut rng);
    }

    let mut remaps = Vec::new();
    for n in 0..2000u64 {
        let c = [0; 4].map(|_| (rng.next() % 16) as u8);
        fd::apply_spfx(&mut remaps, c[0], c[1], c[2], c[3]);
        if n % 8 == 0 {
            fd::apply_spfx(&mut remaps, 5, 9, 0, (n / 8 % 2) as u8);
        }
        write!(o, "remap ").unwrap();
        for c in 0..16 {
            write!(o, "{} ", fd::fcl_vm::spfx_lookup(&remaps, c)).unwrap();
        }
        writeln!(o).unwrap();
    }
    for n in 0..=255u8 {
        write!(o, "message ").unwrap();
        match fd::resolve_print(n, &riddles) {
            Some(fd::PrintTarget::Message(m)) => write!(o, "{m} ").unwrap(),
            Some(fd::PrintTarget::Riddle(r)) => {
                let at = riddles.iter().position(|x| std::ptr::eq(x, r)).unwrap();
                write!(o, "riddle {at} ").unwrap();
            }
            None => {}
        }
        writeln!(o).unwrap();
    }
    std::fs::write(&args[2], o).expect("write");
}
