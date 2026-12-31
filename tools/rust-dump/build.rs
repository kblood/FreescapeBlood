//! Copies the named items out of FreescapeBevy's main.rs (target/bevy, see parity.sh), so that the comparison runs the
//! original functions and not a transcript of them.

const ITEMS: [&str; 24] = [
    "const SENS", "const SHOT_RANGE", "const TRACER_LIFE", "const BUMP_REST",
    "struct GameData", "struct AreaData", "struct GameState", "struct Player", "struct Spot",
    "impl GameState",
    "fn flip_z", "fn group_delta_map", "fn entrance_of", "fn entrance_heading", "fn map_castle_yaw",
    "fn area_data", "fn separate_camera_from_wall", "fn resolve_message", "fn status_line", "fn norm180",
    "fn ending_text", "fn report", "fn follow", "fn play_frame",
];
const MORE: [&str; 2] = ["fn restart_game", "fn aim_distance"];

/// The parts of systems that are no windows: where they begin and end, and their new head and foot.
const BODIES: [(&str, &str, &str, &str); 2] = [
    (
        "    let again = [KeyCode::KeyR",
        "}\n\n/// Puts the desktop camera at the player's eyes.",
        "#[allow(clippy::all)]\npub fn frame(gd: &GameData, mut play: &mut Play, mut gs: &mut GameState, \
         mut player: &mut Player, mut sfx: &mut Sfx, flash: &mut Flash, intent: &mut control::ControlIntent, time: &Time, \
         keys: &Keys<KeyCode>, mouse_btn: &Keys<MouseButton>, motion: &Motion, cursor: &mut Cursor, \
         standing: &mut Option<Gait>, mut commands: &mut Vec<[f32; 7]>) {\n\
         let (mut meshes, mut materials) = ((), ());\n",
        "}\n",
    ),
    (
        "    // Render-only eye separation (ScummVM area.cpp:749): the eye keeps",
        "    t.rotation = Quat::from_euler",
        "pub fn camera(gs: &GameState, player: &Player) -> Vec3 {\n\
         struct T { translation: Vec3 }\nlet mut t = T { translation: Vec3::ZERO };\n\
         let ad = &gs.areas[&gs.current_area];\n",
        "t.translation\n}\n",
    ),
];

/// Whole modules, with what they take from Bevy replaced.
const MODULES: [&str; 3] = ["play", "messages", "control"];

fn take(source: &str, item: &str, out: &mut String) {
    let mut taken = false;
    let mut before = "";
    for line in source.lines() {
        let named = line.strip_prefix(item).is_some_and(|r| r.starts_with(['(', ':', ' ', '<']));
        if named || taken {
            if named && before.starts_with("#[derive(Clone") {
                out.push_str(before);
                out.push('\n');
            }
            if named && item.starts_with("struct") {
                out.push_str("pub ");
            }
            out.push_str(line);
            out.push('\n');
            let ends = if item.starts_with("const") { line.contains(';') } else { line == "}" };
            taken = true;
            if ends {
                return;
            }
        }
        before = line;
    }
    panic!("{item} is not in the original");
}

fn main() {
    let dir = std::env::var("OUT_DIR").unwrap();
    let sources = "../../target/bevy/crates/freescape-engine/src";
    println!("cargo:rerun-if-changed=build.rs");
    let read = |name: &str| {
        let path = format!("{sources}/{name}.rs");
        println!("cargo:rerun-if-changed={path}");
        std::fs::read_to_string(&path).expect(&path).replace("\r\n", "\n")
    };
    let source = read("main");
    let mut out = String::new();
    ITEMS.iter().chain(&MORE).for_each(|i| take(&source, i, &mut out));
    for (from, to, head, foot) in BODIES {
        let at = source.find(from).expect(from);
        let end = at + source[at..].find(to).expect(to);
        out.push_str(head);
        out.push_str(&source[at..end]);
        out.push_str(foot);
    }
    std::fs::write(format!("{dir}/original.rs"), out).unwrap();
    for name in MODULES {
        let text: String = read(name).lines().filter(|l| !l.starts_with("//!")).map(|l| format!("{l}\n")).collect();
        let text = text
            .replace("use bevy::prelude::*;", "use glam::*;\nuse super::Exact;")
            .replace("#[derive(Resource)]\n", "")
            .replace("Resource, ", "")
            .replace("Res<ControlIntent>", "&ControlIntent")
            .replace("crate::", "super::")
            // Blood rounds sines to the nearest number, Windows does not always.
            .replace(".sin_cos()", ".exact_sin_cos()");
        std::fs::write(format!("{dir}/{name}.rs"), text).unwrap();
    }
}
