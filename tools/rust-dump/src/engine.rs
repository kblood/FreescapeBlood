//! The reference side of src/tools/dump_engine.blood, with FreescapeBevy's own code (see build.rs).

use crate::play::original::{castle, GameData, Level};
use crate::{digest, geom, raster, Rng};
use freescape_data as fd;
use std::fmt::Write;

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
    groups.into_iter().flatten().collect()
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

pub fn dump(o: &mut String, gd: &GameData) {
    let r = &mut Rng(0x0FED_CBA9_8765_4321);
    let castle = castle(gd);
    for a in &castle.areas {
        let l = Level::new(gd, a.area_id);
        let (name, colours) = l.head();
        write!(o, "level {} {name} ", a.area_id).unwrap();
        colours.iter().for_each(|c| floats(o, c));
        writeln!(o).unwrap();
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (id, lo, hi) in l.volumes() {
            write!(o, "volume {id} ").unwrap();
            floats(o, lo);
            floats(o, hi);
            writeln!(o).unwrap();
            for k in 0..3 {
                min[k] = min[k].min(lo[k]);
                max[k] = max[k].max(hi[k]);
            }
        }
        let map = &castle.color_map;
        let tris = triangles(l.shown(), a.scale, map, [0.0; 3], None, &[]);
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
        let moved = triangles(l.objects().iter(), a.scale, map, delta, Some(&pairs), &remaps);
        write_triangles(o, "odd", &moved);

        let middle = [0, 1, 2].map(|k| (min[k] + max[k]) * 0.5);
        let volumes = l.volumes();
        for _ in 0..if volumes.is_empty() { 0 } else { 200 } {
            let near = volumes[(r.next() % volumes.len() as u64) as usize];
            write!(o, "at ").unwrap();
            floats(o, &l.separate(near.1.map(|v| v + spread(r, 3))));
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
