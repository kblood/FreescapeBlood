//! Copies the named items out of FreescapeBevy's main.rs (target/bevy, see parity.sh), so that the comparison runs the
//! original functions and not a transcript of them.

const LEVEL: [&str; 24] = [
    "const EYE_HEIGHT", "const STEP_UP", "const FACE_TO_CSLOT",
    "struct ShotTarget", "struct GameData", "struct AreaData",
    "fn flip_z", "fn walkable_top_aabb", "fn collider_aabb", "fn polygon_passes_through",
    "fn blocked_by", "fn blocked_by_step", "fn blocked", "fn ray_aabb_face", "fn pick_ray_target",
    "fn area_data", "fn area_scale", "fn separate_camera_from_wall", "fn nudge_out",
    "fn area_start", "fn find_entrance", "fn push_out_of_solids", "fn entrance_spawn",
    "fn merge_globals",
];

const PLAY: [&str; 52] = [
    "const SPEED", "const CRAWL_SPEED_FRAC", "const CRAWL_HEIGHT", "const CRAWL_DROP", "const SENS", "const TIMEOUT_PERIOD",
    "const SHOT_RANGE", "const TRACER_LIFE", "const CINEMATIC_STEP_SECS", "const GROUP_STEP_SECS",
    "const CASTLE_VAR_KEY_COUNT", "const CASTLE_VAR_LAST_KEY", "const CASTLE_VAR_SPIRITS_DESTROYED",
    "const CASTLE_SPIRITS_TO_KILL", "const CASTLE_SPIRITS_METER_MAX", "const CASTLE_COUNTDOWN_INIT",
    "const CASTLE_WIN_BIT", "const CASTLE_WIN_AREA", "const CASTLE_MSG_TIMEOUT", "const CASTLE_MSG_WIN",
    "struct GameState", "struct CinematicState", "struct GroupAnim", "struct EngineView", "struct Player",
    "impl AreaView for EngineView", "impl AreaData",
    "fn visible_colliders", "fn shift_shot_targets", "fn inside_volumes",
    "fn resolve_message", "fn run_stream", "fn run_area_and_global", "fn crushed_by_groups", "fn load_all_areas", "fn restart_game",
    "fn file_origin", "fn resolved_kids", "fn assemble_group", "fn step_group", "fn init_group_anims",
    "fn step_area_groups", "fn group_delta_map", "fn shift_aabbs", "fn sensor_tick", "fn set_hud",
    "fn status_line", "fn castle_rules_tick", "fn apply_goto",
    "fn map_castle_yaw", "fn entrance_yaw", "fn norm180",
];

/// The parts of player_control that are rules and not windows or debugging.
const BODY: [(&str, &str); 2] = [
    ("    // Launch cinematic: pace the hops", "    // TEMP DIAG (FREESCAPE_DIAG=1): one-shot window-state dump"),
    ("    if gs.game_over || gs.game_won {\n        // ScummVM shows", "    // ── Camera transform"),
];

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
    let path = "../../target/bevy/crates/freescape-engine/src/main.rs";
    println!("cargo:rerun-if-changed={path}");
    println!("cargo:rerun-if-changed=build.rs");
    let source = std::fs::read_to_string(path).expect(path).replace("\r\n", "\n");
    let mut level = String::new();
    LEVEL.iter().for_each(|i| take(&source, i, &mut level));

    let mut play = String::new();
    PLAY.iter().for_each(|i| take(&source, i, &mut play));
    play.push_str(
        "#[allow(clippy::all)]\npub fn frame(gd: &GameData, mut gs: &mut GameState, mut player: &mut Player, time: &Time, \
         keys: &Keys<KeyCode>, mouse_btn: &Keys<MouseButton>, motion: &Motion, mut cursor: &mut Cursor, \
         bot: &Bot, mut sfx: &mut Sfx, mut commands: &mut Vec<[f32; 7]>, flash: &mut Flash) {\n\
         let (mut meshes, mut materials) = ((), ());\n",
    );
    for (from, to) in BODY {
        let at = source.find(from).expect(from);
        let end = at + source[at..].find(to).expect(to);
        play.push_str(&source[at..end]);
    }
    play.push_str("}\n");
    let dir = std::env::var("OUT_DIR").unwrap();
    std::fs::write(format!("{dir}/original.rs"), level).unwrap();
    std::fs::write(format!("{dir}/play.rs"), play).unwrap();
}
