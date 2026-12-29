//! Copies the named items out of FreescapeBevy's main.rs, so that the comparison runs the
//! original functions and not a transcript of them.

const ITEMS: [&str; 24] = [
    "const EYE_HEIGHT", "const STEP_UP", "const FACE_TO_CSLOT",
    "struct ShotTarget", "struct GameData", "struct AreaData",
    "fn flip_z", "fn walkable_top_aabb", "fn collider_aabb", "fn polygon_passes_through",
    "fn blocked_by", "fn blocked_by_step", "fn blocked", "fn ray_aabb_face", "fn pick_ray_target",
    "fn area_data", "fn area_scale", "fn separate_camera_from_wall", "fn nudge_out",
    "fn area_start", "fn find_entrance", "fn push_out_of_solids", "fn entrance_spawn",
    "fn merge_globals",
];

fn main() {
    let path = "../../../FreescapeBevy/crates/freescape-engine/src/main.rs";
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed=build.rs");
    let source = std::fs::read_to_string(path).expect(path);
    let mut out = String::new();
    for item in ITEMS {
        let mut taken = false;
        for line in source.lines() {
            let named = line.strip_prefix(item).is_some_and(|r| r.starts_with(['(', ':', ' ']));
            if named || taken {
                if named && item.starts_with("struct") {
                    out.push_str("pub ");
                }
                out.push_str(line);
                out.push('\n');
                let ends = if item.starts_with("const") { line.ends_with(';') } else { line == "}" };
                if ends {
                    taken = true;
                    break;
                }
                taken = true;
            }
        }
        assert!(taken, "{item} is not in {path}");
    }
    let dir = std::env::var("OUT_DIR").unwrap();
    std::fs::write(format!("{dir}/original.rs"), out).unwrap();
}
