//! The reference side of tools/parity.sh: writes the same text as src/tools/dump.blood,
//! from the Rust crate freescape-data. Use:
//! rust-dump DATA_DIR OUT_FILE [PART...], with the same PARTs.

use freescape_data as fd;
use std::fmt::Write;

mod engine;
mod play;
mod rules;
#[allow(dead_code, unused_mut)]
#[path = "../../../target/bevy/crates/freescape-engine/src/geom.rs"]
mod geom;
#[allow(dead_code, unused_mut)]
#[path = "../../../target/bevy/crates/freescape-engine/src/palette.rs"]
mod palette;
#[allow(dead_code, unused_mut)]
#[path = "../../../target/bevy/crates/freescape-engine/src/raster.rs"]
mod raster;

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
    if let Some(part) = args.get(3) {
        let db = fd::rolling_xor_decrypt(&read("CMEDF"), 24);
        if part.starts_with('r') {
            let w = fd::rules::World::from_decrypted(&db).expect("CMEDF");
            if part == "route" {
                for file in &args[4..] {
                    rules::route(o, &w, &std::fs::read_to_string(file).expect("route"));
                }
            } else {
                rules::play(o, &w, part[1..].parse().expect("round"));
            }
        } else {
            let lang = fd::rolling_xor_decrypt(&read("CMLE"), 24);
            let (strings, riddles) = (fd::read_lang_strings(&lang, 0x11, 400), fd::parse_castle_riddles(&lang));
            play::dump(o, &play::data(db, strings, riddles), part.parse().expect("round"));
        }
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

    let mut lists = Vec::new();
    let mut pool = Vec::new();
    for a in &castle.areas {
        let objects = fd::parse_area_objects(&db, a.offset, a.object_count, a.scale).expect("objects");
        if a.area_id == 255 {
            pool = objects.clone();
        }
        lists.push(objects);
    }

    engine::dump(o, &play::data(db.clone(), strings.clone(), Vec::new()));

    let mut rng = Rng(0x1234_5678_9ABC_DEF0);
    for (a, list) in castle.areas.iter().zip(&lists) {
        write!(o, "area {} {} ", a.offset, a.c_ptr).unwrap();
        let header = [a.flags, a.object_count, a.area_id, a.scale, a.usual_bg, a.under_fire_bg, a.paper, a.ink, a.name_index];
        bytes(o, "header", &header);
        bytes(o, "extra", &a.extra_colors);
        let name = fd::resolve_area_name(&strings, a.area_id, a.name_index).unwrap_or("(none)".into());
        writeln!(o, "{} {} {name} ", a.sky_color(), a.ground_color()).unwrap();
        for x in list {
            object(o, x, a.scale);
            if x.obj_type != 15 {
                program(o, "fcl", &fd::parse_fcl(&x.fcl_bytes));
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
            program(o, "condition", &fd::parse_fcl(&block));
        }
    }
    for block in fd::parse_global_conditions(&db) {
        program(o, "global", &fd::parse_fcl(&block));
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
        bytes(o, "random", &b);
        writeln!(o).unwrap();
        program(o, "fcl", &fd::parse_fcl(&b));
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
