//! The reference side of src/tools/dump_engine.blood. `original` holds FreescapeBevy's own
//! code (see build.rs); only what it needs of the game's state is made up here.

use crate::{bytes, digest, geom, raster, Rng};
use freescape_data as fd;
use std::fmt::Write;

#[allow(dead_code)]
mod original {
    use crate::palette;
    use freescape_data::*;
    use glam::Vec3;
    use std::collections::{HashMap, HashSet};
    include!(concat!(env!("OUT_DIR"), "/original.rs"));

    #[derive(Default)]
    struct GameState {
        areas: HashMap<u8, AreaData>,
    }
    fn init_group_anims(_: &mut GameState, _: &AreaData) {}

    pub fn game_data(dec: Vec<u8>, strings: Vec<String>) -> GameData {
        let db = parse_dos_db(&dec).expect("CMEDF");
        GameData { dec, db, strings, global_conditions: Vec::new(), riddles: Vec::new() }
    }

    pub fn castle(gd: &GameData) -> &CastleDb {
        &gd.db
    }

    type Boxes = Vec<(u8, [f32; 3], [f32; 3])>;

    /// One area as the original loads it, with its private parts readable from outside.
    pub struct Level<'a> {
        gd: &'a GameData,
        ad: AreaData,
        pub scale: u8,
    }
    impl<'a> Level<'a> {
        pub fn new(gd: &'a GameData, id: u8) -> Self {
            let mut gs = GameState::default();
            area_data(gd, &mut gs, id).expect("area");
            Level { gd, ad: gs.areas.remove(&id).unwrap(), scale: area_scale(gd, id) }
        }
        pub fn head(&self) -> (&str, f32, [[f32; 3]; 3]) {
            (&self.ad.name, self.ad.floor_y, [self.ad.sky, self.ad.usual_bg, self.ad.under_fire_bg])
        }
        pub fn boxes(&self) -> [(&'static str, &Boxes); 3] {
            [("collider", &self.ad.colliders), ("support", &self.ad.supports), ("volume", &self.ad.shot_targets)]
        }
        pub fn targets(&self) -> Vec<([f32; 3], [f32; 3], f32, bool, [u8; 6])> {
            self.ad.ray_targets.iter().map(|t| (t.mn, t.mx, t.size_len, t.doorway, t.face_c)).collect()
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
        pub fn middle(&self) -> [f32; 3] {
            area_start(&self.ad, self.gd).into()
        }
        pub fn arrive(&self, entrance: u8, from: [f32; 3]) -> [f32; 3] {
            entrance_spawn(&self.ad, self.gd, entrance, (from[0], from[2])).into()
        }
        pub fn blocked(&self, p: [f32; 3]) -> [Option<u8>; 2] {
            [
                blocked_by(&self.ad.colliders, p[1], p[0], p[2], 5.0),
                blocked_by_step(&self.ad.colliders, p[1], p[0], p[2], 5.0, p[1]),
            ]
        }
        pub fn push_out(&self, p: [f32; 3]) -> [f32; 3] {
            push_out_of_solids(&self.ad, p.into()).into()
        }
        pub fn separate(&self, p: [f32; 3]) -> [f32; 3] {
            separate_camera_from_wall(&self.ad.colliders, p.into(), 0.094).into()
        }
        pub fn aim(&self, p: [f32; 3], d: [f32; 3]) -> Option<(u8, f32)> {
            pick_ray_target(&self.ad.ray_targets, &self.ad.default_states, p.into(), d.into(), 256.0)
        }
    }
}
pub use original::game_data;

fn floats(o: &mut String, list: &[f32]) {
    for v in list {
        write!(o, "{} ", (v + 0.0).to_bits()).unwrap();
    }
}

fn spread(r: &mut Rng, half: u64) -> f32 {
    (r.next() % (half * 32)) as f32 / 16.0 - half as f32
}

/// Triangles in the order of the objects: the original sorts them by colour.
fn triangles<'a>(
    objects: impl Iterator<Item = &'a fd::FObject>,
    scale: u8,
    map: &[[u8; 4]],
    delta: [f32; 3],
    pairs: Option<&[u8; 16]>,
    remaps: &[(u8, u8)],
) -> Vec<geom::Tri> {
    let mut groups = vec![Vec::new(); 16];
    for x in objects {
        geom::build_area(&mut groups, x, scale, map, delta, pairs, remaps);
    }
    let mut tris: Vec<geom::Tri> = groups.into_iter().flatten().collect();
    // The port winds the near and far face of cubes like all the others; the original does not.
    for t in tris.iter_mut().filter(|t| t.cube && t.v[0][2] == t.v[1][2] && t.v[0][2] == t.v[2][2]) {
        t.v.swap(1, 2);
    }
    tris
}

fn write_triangles(o: &mut String, name: &str, list: &[geom::Tri]) {
    for t in list {
        write!(o, "{name} ").unwrap();
        for v in &t.v {
            floats(o, v);
        }
        writeln!(o, "{} {} {} ", t.colour, t.colour2, (t.cube || t.pyramid) as u8).unwrap();
    }
}

pub fn dump(o: &mut String, gd: original::GameData) {
    let r = &mut Rng(0x0FED_CBA9_8765_4321);
    let castle = original::castle(&gd);
    for a in &castle.areas {
        let l = original::Level::new(&gd, a.area_id);
        let (name, floor_y, colours) = l.head();
        write!(o, "level {} {name} ", a.area_id).unwrap();
        floats(o, &[floor_y]);
        colours.iter().for_each(|c| floats(o, c));
        writeln!(o).unwrap();
        for (name, list) in l.boxes() {
            for (id, lo, hi) in list {
                write!(o, "{name} {id} ").unwrap();
                floats(o, lo);
                floats(o, hi);
                writeln!(o).unwrap();
            }
        }
        for (lo, hi, size, doorway, faces) in l.targets() {
            write!(o, "target ").unwrap();
            floats(o, &lo);
            floats(o, &hi);
            floats(o, &[size]);
            bytes(o, if doorway { "doorway" } else { "plain" }, &faces);
            writeln!(o).unwrap();
        }
        let map = &castle.color_map;
        let tris = triangles(l.shown(), l.scale, map, [0.0; 3], None, &[]);
        write_triangles(o, "tri", &tris);

        let mut pairs = [0u8; 16];
        for p in &mut pairs[1..] {
            if r.next() % 2 == 0 {
                *p = (r.next() % 256) as u8;
            }
        }
        let mut remaps = Vec::new();
        let c = [0; 4].map(|_| (r.next() % 16) as u8);
        fd::apply_spfx(&mut remaps, c[0], c[1], c[2], c[3]);
        let delta = [0; 3].map(|_| spread(r, 9));
        let moved = triangles(l.objects().iter(), l.scale, map, delta, Some(&pairs), &remaps);
        write_triangles(o, "odd", &moved);

        let middle = l.middle();
        for e in 0..=255 {
            let from = [spread(r, 60), spread(r, 20), spread(r, 60)];
            write!(o, "arrive ").unwrap();
            floats(o, &l.arrive(e, from));
            writeln!(o).unwrap();
        }
        let volumes = l.boxes()[2].1;
        for _ in 0..if volumes.is_empty() { 0 } else { 200 } {
            let mut pick = || volumes[(r.next() % volumes.len() as u64) as usize];
            let (near, there) = (pick(), pick());
            let p = near.1.map(|v| v + spread(r, 3));
            write!(o, "at ").unwrap();
            for id in l.blocked(p) {
                write!(o, "{} ", id.map_or(-1, i32::from)).unwrap();
            }
            floats(o, &l.push_out(p));
            floats(o, &l.separate(p));
            let dir = [0, 1, 2].map(|k| (there.1[k] + there.2[k]) * 0.5 - p[k]);
            if let Some((id, t)) = l.aim(p, dir) {
                write!(o, "hit {id} ").unwrap();
                floats(o, &[t]);
            }
            writeln!(o).unwrap();
        }

        let sky = colours[0].map(|v| (v * 255.0) as u8);
        for n in 0..4 {
            let view = raster::camera_mvp(middle, 25.0 + n as f32 * 90.0, n as f32 * 20.0 - 40.0, 70.0, 1.6, 0.1, 2000.0);
            write!(o, "matrix ").unwrap();
            view.iter().for_each(|row| floats(o, row));
            writeln!(o).unwrap();
            let picture = raster::render(&tris, &view, sky, 160, 100);
            if n == 0 && a.area_id == 1 {
                let file = std::env::temp_dir().join("freescape-parity.bmp");
                picture.save_bmp(file.to_str().unwrap()).unwrap();
                digest(o, "file", Some(&std::fs::read(&file).unwrap()));
            }
            digest(o, "picture", Some(&picture.rgb));
        }
    }
}
