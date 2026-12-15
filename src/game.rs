//! Dirt Town process discovery and stat read/write logic.

use crate::memory;
use anyhow::{bail, Context, Result};
use std::fs;
use std::path::PathBuf;

pub const CRED_OFF: u64 = 0x11A88;
pub const TICK_OFF: u64 = 0x1A24;
pub const PLAYER_NAME_OFF: u64 = 0x1DA0;
pub const BLAST_OFF: u64 = 0x6608;
pub const MAX_CHARGES_OFF: u64 = 0x11BF8;
pub const AVATAR_OFF: u64 = 0x13CE0;

#[derive(Clone, Copy)]
pub struct FieldDef {
    pub name: &'static str,
    pub offset: u64,
}

pub const BLAST_FIELDS: &[FieldDef] = &[
    FieldDef {
        name: "radius",
        offset: 0x00,
    },
    FieldDef {
        name: "throw_speed",
        offset: 0x04,
    },
    FieldDef {
        name: "gravel_share",
        offset: 0x08,
    },
    FieldDef {
        name: "min_volume",
        offset: 0x0C,
    },
    FieldDef {
        name: "piece_volume",
        offset: 0x10,
    },
    FieldDef {
        name: "charge_bias",
        offset: 0x14,
    },
    FieldDef {
        name: "size_spread",
        offset: 0x18,
    },
    FieldDef {
        name: "joint_spread_deg",
        offset: 0x20,
    },
    FieldDef {
        name: "throw_mass",
        offset: 0x24,
    },
    FieldDef {
        name: "crater_radius",
        offset: 0x2C,
    },
    FieldDef {
        name: "crater_depth",
        offset: 0x30,
    },
    FieldDef {
        name: "crater_profile",
        offset: 0x34,
    },
    FieldDef {
        name: "crater_rough",
        offset: 0x38,
    },
    FieldDef {
        name: "crater_budget",
        offset: 0x3C,
    },
    FieldDef {
        name: "land_near",
        offset: 0x40,
    },
    FieldDef {
        name: "land_far",
        offset: 0x44,
    },
    FieldDef {
        name: "land_clear",
        offset: 0x48,
    },
    FieldDef {
        name: "launch_max",
        offset: 0x4C,
    },
    FieldDef {
        name: "release_speed",
        offset: 0x50,
    },
    FieldDef {
        name: "spray_up",
        offset: 0x58,
    },
    FieldDef {
        name: "spray_out",
        offset: 0x5C,
    },
    FieldDef {
        name: "apron_m",
        offset: 0x60,
    },
    FieldDef {
        name: "soil_radius",
        offset: 0x64,
    },
    FieldDef {
        name: "soil_depth",
        offset: 0x68,
    },
    FieldDef {
        name: "soil_reach",
        offset: 0x6C,
    },
    FieldDef {
        name: "rock_soil_radius",
        offset: 0x70,
    },
    FieldDef {
        name: "rock_soil_depth",
        offset: 0x74,
    },
];

pub const WALK_FIELDS: &[FieldDef] = &[
    FieldDef {
        name: "walk_speed",
        offset: 0x0C,
    },
    FieldDef {
        name: "walk_acceleration",
        offset: 0x10,
    },
    FieldDef {
        name: "walk_run",
        offset: 0x14,
    },
    FieldDef {
        name: "walk_sprint",
        offset: 0x18,
    },
    FieldDef {
        name: "walk_turn_rate_deg",
        offset: 0x1C,
    },
    FieldDef {
        name: "walk_turn_half_life_s",
        offset: 0x20,
    },
    FieldDef {
        name: "walk_face_motion_ms",
        offset: 0x24,
    },
    FieldDef {
        name: "walk_jump_speed",
        offset: 0x28,
    },
    FieldDef {
        name: "climb_side_speed",
        offset: 0xCF4,
    },
    FieldDef {
        name: "climb_down_share",
        offset: 0xCF0,
    },
    FieldDef {
        name: "climb_side_blend_s",
        offset: 0xCF8,
    },
    FieldDef {
        name: "climb_steep_half_life_s",
        offset: 0xD04,
    },
    FieldDef {
        name: "climb_standoff_half_life_s",
        offset: 0xD08,
    },
    FieldDef {
        name: "climb_cling_cone_deg",
        offset: 0xD0C,
    },
    FieldDef {
        name: "climb_landing_back_m",
        offset: 0xD10,
    },
    FieldDef {
        name: "climb_landing_edge_m",
        offset: 0xD14,
    },
    FieldDef {
        name: "capsule_height",
        offset: 0x04,
    },
    FieldDef {
        name: "capsule_radius",
        offset: 0x00,
    },
    FieldDef {
        name: "capsule_depth",
        offset: 0x08,
    },
    FieldDef {
        name: "capsule_step_up",
        offset: 0x2C,
    },
    FieldDef {
        name: "capsule_pass_rock_m",
        offset: 0x30,
    },
];

pub const BIKE_FIELDS: &[FieldDef] = &[
    FieldDef {
        name: "mass",
        offset: 0x350,
    },
    FieldDef {
        name: "wheelbase",
        offset: 0x354,
    },
    FieldDef {
        name: "thrust",
        offset: 0x358,
    },
    FieldDef {
        name: "brake",
        offset: 0x35C,
    },
    FieldDef {
        name: "power",
        offset: 0x3B4,
    },
    FieldDef {
        name: "engine_brake",
        offset: 0x3C0,
    },
    FieldDef {
        name: "cd_area",
        offset: 0x474,
    },
    FieldDef {
        name: "engine_inertia",
        offset: 0x478,
    },
    FieldDef {
        name: "limit_speed",
        offset: 0x59C,
    },
    FieldDef {
        name: "bear_cone_deg",
        offset: 0x5BC,
    },
    FieldDef {
        name: "crash_land",
        offset: 0x5C0,
    },
    FieldDef {
        name: "rider_mass",
        offset: 0x5C4,
    },
    FieldDef {
        name: "hold_dv",
        offset: 0x5D4,
    },
    FieldDef {
        name: "catch_friction",
        offset: 0x5D8,
    },
    FieldDef {
        name: "upturn_deg",
        offset: 0x5DC,
    },
    FieldDef {
        name: "crash_friction",
        offset: 0x610,
    },
];

const GEAR_VEC_OFF: u64 = 0x6A8;
const BIKE_SIG: [u8; 12] = [
    0x00, 0x00, 0x40, 0x40, // 3.0f
    0x00, 0x00, 0xA0, 0x41, // 20.0f
    0x00, 0x00, 0x20, 0x41, // 10.0f
];

pub const STOCK_BLAST: &[(&str, f32)] = &[
    ("radius", 2.0),
    ("throw_speed", 6.0),
    ("gravel_share", 0.0),
    ("min_volume", 0.013),
    ("piece_volume", 0.85),
    ("charge_bias", 0.7),
    ("size_spread", 0.0),
    ("joint_spread_deg", 15.0),
    ("throw_mass", 1000.0),
    ("crater_radius", 3.0),
    ("crater_depth", 3.0),
    ("crater_profile", 1.5),
    ("crater_rough", 0.2),
    ("crater_budget", 45.0),
    ("land_near", 2.0),
    ("land_far", 5.5),
    ("land_clear", 1.0),
    ("launch_max", 20.0),
    ("release_speed", 30.0),
    ("spray_up", 9.0),
    ("spray_out", 6.0),
    ("apron_m", 4.0),
    ("soil_radius", 2.5),
    ("soil_depth", 1.5),
    ("soil_reach", 0.6),
    ("rock_soil_radius", 1.5),
    ("rock_soil_depth", 0.6),
];

pub const STOCK_WALK: &[(&str, f32)] = &[
    ("walk_speed", 4.5),
    ("walk_acceleration", 20.0),
    ("walk_run", 5.0),
    ("walk_sprint", 1.55),
    ("walk_turn_rate_deg", 720.0),
    ("walk_turn_half_life_s", 0.08),
    ("walk_face_motion_ms", 1.0),
    ("walk_jump_speed", 4.2),
    ("climb_side_speed", 0.3),
    ("climb_down_share", 0.8),
    ("climb_side_blend_s", 0.25),
    ("climb_steep_half_life_s", 0.1),
    ("climb_standoff_half_life_s", 0.05),
    ("climb_cling_cone_deg", 60.0),
    ("climb_landing_back_m", 0.25),
    ("climb_landing_edge_m", 0.1),
    ("capsule_height", 1.8),
    ("capsule_radius", 0.3),
    ("capsule_depth", 0.3),
    ("capsule_step_up", 0.4),
    ("capsule_pass_rock_m", 0.45),
];

pub const STOCK_BIKE: &[(&str, f32)] = &[
    ("mass", 190.0),
    ("wheelbase", 1.43),
    ("thrust", 4840.0),
    ("brake", 1500.0),
    ("power", 35000.0),
    ("engine_brake", 220.0),
    ("cd_area", 0.6),
    ("engine_inertia", 0.01),
    ("limit_speed", 5.0),
    ("bear_cone_deg", 72.0),
    ("crash_land", 43.92),
    ("rider_mass", 80.0),
    ("hold_dv", 17.55),
    ("catch_friction", 0.6),
    ("upturn_deg", 65.0),
    ("crash_friction", 0.6),
];

pub const STOCK_BIKE_GEARS: &[f32] = &[11.0, 15.0, 19.5, 24.0, 28.0, 33.0];

#[derive(Debug, Clone)]
pub struct VehicleInfo {
    pub addr: u64,
    pub fields: Vec<(&'static str, f32)>,
    pub gears: Vec<f32>,
    pub gear_begin: u64,
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub base: u64,
    pub money: f64,
    pub tick: u32,
    pub max_charges: i32,
    pub blast: Vec<(&'static str, f32)>,
    pub walk: Vec<(&'static str, f32)>,
}

#[derive(Debug, Clone)]
pub struct Connected {
    pub pid: u32,
    pub game: GameState,
}

pub fn read_u32(pid: u32, addr: u64) -> Result<u32> {
    let b = memory::read(pid, addr, 4)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub fn read_i32(pid: u32, addr: u64) -> Result<i32> {
    Ok(read_u32(pid, addr)? as i32)
}

pub fn read_u64(pid: u32, addr: u64) -> Result<u64> {
    let b = memory::read(pid, addr, 8)?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(&b);
    Ok(u64::from_le_bytes(arr))
}

pub fn read_f32(pid: u32, addr: u64) -> Result<f32> {
    Ok(f32::from_bits(read_u32(pid, addr)?))
}

pub fn read_f64(pid: u32, addr: u64) -> Result<f64> {
    let b = memory::read(pid, addr, 8)?;
    let mut arr = [0u8; 8];
    arr.copy_from_slice(&b);
    Ok(f64::from_le_bytes(arr))
}

pub fn write_i32(pid: u32, addr: u64, value: i32) -> Result<()> {
    memory::write(pid, addr, &value.to_le_bytes())
}

pub fn write_f32(pid: u32, addr: u64, value: f32) -> Result<()> {
    memory::write(pid, addr, &value.to_le_bytes())
}

pub fn write_f64(pid: u32, addr: u64, value: f64) -> Result<()> {
    memory::write(pid, addr, &value.to_le_bytes())
}

pub fn data_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        let mut push = |p: PathBuf| {
            if !dirs.contains(&p) {
                dirs.push(p);
            }
        };
        if let Ok(appdata) = std::env::var("APPDATA") {
            push(PathBuf::from(appdata).join("Dirt Town"));
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            push(PathBuf::from(local).join("Dirt Town"));
        }
        if let Ok(profile) = std::env::var("USERPROFILE") {
            push(PathBuf::from(&profile).join("AppData/Roaming/Dirt Town"));
            push(PathBuf::from(&profile).join("Documents/Dirt Town"));
        }
        if let Ok(users) = fs::read_dir("C:\\Users") {
            for user in users.flatten() {
                push(user.path().join("AppData/Roaming/Dirt Town"));
                push(user.path().join("AppData/Local/Dirt Town"));
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(home) = std::env::var("HOME") {
            let suffix = "steamapps/compatdata/5275590/pfx/drive_c/users/steamuser/AppData/Roaming/Dirt Town";
            dirs.push(PathBuf::from(&home).join(".steam/steam").join(suffix));
            dirs.push(PathBuf::from(&home).join(".local/share/Steam").join(suffix));
        }
    }
    dirs
}

pub fn latest_tick() -> Option<u32> {
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    for dir in data_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let logdir = entry.path().join("log");
            let Ok(logs) = fs::read_dir(&logdir) else {
                continue;
            };
            for log in logs.flatten() {
                let path = log.path();
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if !(name.starts_with("run.") && name.ends_with(".log")) {
                    continue;
                }
                let Ok(meta) = log.metadata() else { continue };
                let Ok(modified) = meta.modified() else {
                    continue;
                };
                if newest.as_ref().is_none_or(|(t, _)| modified > *t) {
                    newest = Some((modified, path));
                }
            }
        }
    }
    let (_, path) = newest?;
    let text = String::from_utf8_lossy(&fs::read(path).ok()?).into_owned();
    let mut max = 0u32;
    let mut rest = text.as_str();
    while let Some(idx) = rest.find("tick ") {
        rest = &rest[idx + 5..];
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(v) = digits.parse::<u32>() {
            max = max.max(v);
        }
        rest = &rest[digits.len()..];
    }
    if max == 0 {
        None
    } else {
        Some(max)
    }
}

pub fn owned_credits() -> Option<f64> {
    for dir in data_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path().join("player/owned.toml");
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            for line in text.lines() {
                let Some(eq) = line.find('=') else { continue };
                if line[..eq].trim() == "credits" {
                    if let Ok(v) = line[eq + 1..].trim().parse::<f64>() {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

/// Small heap regions first. The game-state object is a normal heap
/// allocation, so this normally finds it in the first few MiB instead of
/// walking every large GPU or asset mapping.
fn ordered_regions(pid: u32) -> Result<Vec<(u64, u64)>> {
    let mut regions = memory::writable_regions(pid)?;
    regions.sort_by_key(|(start, end)| (end - start, *start));
    Ok(regions)
}

fn valid_base(pid: u32, base: u64, saved: Option<f64>) -> bool {
    if base < 0x10000 {
        return false;
    }
    let Ok(money) = read_f64(pid, base + CRED_OFF) else {
        return false;
    };
    if !money.is_finite() || !(0.0..=1e12).contains(&money) {
        return false;
    }
    if let Some(saved) = saved {
        if money < saved - 1_000_000.0 || money > saved + 100_000_000.0 {
            return false;
        }
    }
    let Ok(money2) = read_f64(pid, base + CRED_OFF + 8) else {
        return false;
    };
    if !money2.is_finite() || money2.abs() > 1e12 {
        return false;
    }
    let Ok(tick) = read_u32(pid, base + TICK_OFF) else {
        return false;
    };
    if tick == 0 || tick > 100_000_000 {
        return false;
    }

    // The local player record holds a name string at a fixed offset after the
    // update. Its pointer and length are a stable structural signature.
    let Ok(ptr) = read_u64(pid, base + PLAYER_NAME_OFF) else {
        return false;
    };
    let Ok(len) = read_u64(pid, base + PLAYER_NAME_OFF + 8) else {
        return false;
    };
    if ptr < 0x10000 || len == 0 || len > 64 {
        return false;
    }
    let Ok(bytes) = memory::read(pid, ptr, len as usize) else {
        return false;
    };
    let Ok(name) = std::str::from_utf8(&bytes) else {
        return false;
    };
    !name.is_empty() && !name.chars().any(char::is_control)
}

fn scan_for_base(
    pid: u32,
    regions: &[(u64, u64)],
    tmin: u32,
    tmax: u32,
    saved: Option<f64>,
) -> Option<u64> {
    const CHUNK: usize = 8 * 1024 * 1024;
    for &(start, end) in regions {
        let mut pos = start;
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            for (i, chunk) in data.chunks_exact(4).enumerate() {
                let value = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                if value < tmin || value > tmax {
                    continue;
                }
                let addr = pos + (i as u64) * 4;
                if addr < TICK_OFF {
                    continue;
                }
                let base = addr - TICK_OFF;
                if valid_base(pid, base, saved) {
                    return Some(base);
                }
            }
            pos += n as u64;
        }
    }
    None
}

/// Exact f64 byte search with a byte budget. This normally finds the live
/// balance in the small heap region at the front of the list before the more
/// expensive tick walk. The budget keeps a stale balance from turning into a
/// full multi-gigabyte scan.
fn scan_for_money_exact(
    pid: u32,
    regions: &[(u64, u64)],
    expected: f64,
    max_bytes: u64,
) -> Option<u64> {
    let needle = expected.to_le_bytes();
    let mut scanned = 0u64;
    const CHUNK: usize = 8 * 1024 * 1024;
    for &(start, end) in regions {
        if end - start > 16 * 1024 * 1024 {
            continue;
        }
        let mut pos = start;
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            for i in memchr::memmem::find_iter(&data, &needle) {
                let addr = pos + i as u64;
                if addr < CRED_OFF {
                    continue;
                }
                let base = addr - CRED_OFF;
                if valid_base(pid, base, Some(expected)) {
                    return Some(base);
                }
            }
            scanned += n as u64;
            if scanned >= max_bytes {
                return None;
            }
            if pos + n as u64 >= end {
                break;
            }
            pos += n.saturating_sub(7).max(1) as u64;
        }
    }
    None
}

fn scan_for_money(pid: u32, regions: &[(u64, u64)], expected: f64, tolerance: f64) -> Option<u64> {
    const CHUNK: usize = 8 * 1024 * 1024;
    for &(start, end) in regions {
        let mut pos = start;
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            for (i, chunk) in data.chunks_exact(8).enumerate() {
                let value = f64::from_le_bytes([
                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
                ]);
                if !value.is_finite() || (value - expected).abs() > tolerance {
                    continue;
                }
                let addr = pos + (i as u64) * 8;
                if addr < CRED_OFF {
                    continue;
                }
                let base = addr - CRED_OFF;
                if valid_base(pid, base, Some(expected)) {
                    return Some(base);
                }
            }
            pos += n as u64;
        }
    }
    None
}

pub fn locate(pid: u32) -> Result<u64> {
    let saved = owned_credits();
    let regions = ordered_regions(pid)?;

    // Exact balance first, but only over a small prefix of the heap. The live
    // balance normally sits in the first few MiB, so this avoids walking every
    // tick candidate when the saved balance is current.
    if let Some(saved) = saved {
        if let Some(base) = scan_for_money_exact(pid, &regions, saved, 128 * 1024 * 1024) {
            return Ok(base);
        }
    }

    // The newest log tick is normally one or two minutes old. The narrow range
    // finds the state in the first small heap region instead of walking every
    // large mapping. The balance check rejects stale or unrelated ticks.
    if let Some(tick) = latest_tick() {
        let tmin = tick.saturating_sub(600);
        let tmax = tick.saturating_add(12_000);
        if let Some(base) = scan_for_base(pid, &regions, tmin, tmax, saved) {
            return Ok(base);
        }
    }

    // Fallback for a brand-new session whose log is still empty or buffered.
    // This returns on the first structurally valid state, so the small heap
    // regions at the front of the list are enough in practice.
    if let Some(saved) = saved {
        let tolerance = (saved.abs() * 0.05).max(5.0);
        if let Some(base) = scan_for_money(pid, &regions, saved, tolerance) {
            return Ok(base);
        }
    }
    bail!("could not find the game-state object; be in a running session and try again")
}

pub fn connect() -> Result<Connected> {
    let pid = memory::find_pid()?;
    let base = locate(pid)?;
    let game = read_game(pid, base)?;
    Ok(Connected { pid, game })
}

pub fn debug_info() -> Vec<String> {
    let mut out = Vec::new();
    match memory::find_processes() {
        Ok(processes) => {
            out.push(format!("processes seen: {}", processes.len()));
            for p in processes {
                let n = p.name.to_ascii_lowercase();
                if n.contains("dirt")
                    || n.contains("town")
                    || n.contains("trainer")
                    || n.contains("diag")
                {
                    out.push(format!("  {} (pid {})", p.name, p.pid));
                }
            }
        }
        Err(e) => out.push(format!("process enumeration failed: {e:#}")),
    }
    for dir in data_dirs() {
        out.push(format!(
            "data dir: {} exists={}",
            dir.display(),
            dir.exists()
        ));
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let logdir = entry.path().join("log");
            let Ok(logs) = fs::read_dir(&logdir) else {
                continue;
            };
            let mut count = 0;
            for log in logs.flatten() {
                let name = log.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("run.") && name.ends_with(".log") {
                    count += 1;
                }
            }
            if count > 0 {
                out.push(format!(
                    "  {} has {} run log(s)",
                    entry.path().display(),
                    count
                ));
            }
        }
    }
    out.push(format!("latest log tick: {:?}", latest_tick()));
    out.push(format!("owned.toml credits: {:?}", owned_credits()));
    out
}

pub fn read_game(pid: u32, base: u64) -> Result<GameState> {
    let money = read_f64(pid, base + CRED_OFF)?;
    let tick = read_u32(pid, base + TICK_OFF)?;
    let max_charges = read_i32(pid, base + MAX_CHARGES_OFF)?;
    let mut blast = Vec::new();
    for field in BLAST_FIELDS {
        blast.push((field.name, read_f32(pid, base + BLAST_OFF + field.offset)?));
    }
    let mut walk = Vec::new();
    for field in WALK_FIELDS {
        walk.push((field.name, read_f32(pid, base + AVATAR_OFF + field.offset)?));
    }
    Ok(GameState {
        base,
        money,
        tick,
        max_charges,
        blast,
        walk,
    })
}

pub fn field<'a>(defs: &'a [FieldDef], name: &str) -> Option<&'a FieldDef> {
    defs.iter().find(|f| f.name == name)
}

pub fn write_blast_field(pid: u32, base: u64, name: &str, value: f32) -> Result<()> {
    let def = field(BLAST_FIELDS, name).context("unknown blast field")?;
    write_f32(pid, base + BLAST_OFF + def.offset, value)
}

pub fn write_walk_field(pid: u32, base: u64, name: &str, value: f32) -> Result<()> {
    let def = field(WALK_FIELDS, name).context("unknown player field")?;
    write_f32(pid, base + AVATAR_OFF + def.offset, value)
}

pub fn stock_value(table: &[(&str, f32)], name: &str) -> Option<f32> {
    table.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

pub fn write_stock_blast(pid: u32, base: u64, mult: f32) -> Result<()> {
    for (name, value) in STOCK_BLAST {
        write_blast_field(pid, base, name, value * mult)?;
    }
    Ok(())
}

pub const WALK_PRESET_FIELDS: &[&str] = &[
    "walk_speed",
    "walk_acceleration",
    "walk_run",
    "walk_sprint",
    "walk_turn_rate_deg",
    "walk_jump_speed",
    "climb_side_speed",
];

pub fn write_scaled_walk(pid: u32, base: u64, mult: f32) -> Result<()> {
    if (mult - 1.0).abs() < 1e-6 {
        for (name, value) in STOCK_WALK {
            write_walk_field(pid, base, name, *value)?;
        }
    } else {
        for name in WALK_PRESET_FIELDS {
            let Some(stock) = stock_value(STOCK_WALK, name) else {
                continue;
            };
            write_walk_field(pid, base, name, stock * mult)?;
        }
    }
    Ok(())
}

pub fn write_scaled_dynamite(pid: u32, base: u64, mult: f32) -> Result<()> {
    write_stock_blast(pid, base, mult)?;
    let charges = (3.0 * mult).round().clamp(1.0, 1_000_000.0) as i32;
    write_i32(pid, base + MAX_CHARGES_OFF, charges)
}

pub fn read_vehicle(pid: u32, addr: u64) -> Result<VehicleInfo> {
    let mut fields = Vec::new();
    for def in BIKE_FIELDS {
        fields.push((def.name, read_f32(pid, addr + def.offset)?));
    }
    let get = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| *v)
            .unwrap_or(0.0)
    };
    // Broad ranges that accept real user modifications (including extreme
    // values like a 100000 gear) and other wheeled machine classes that share
    // this layout. Tracked classes without a gear vector still need their own
    // profile. Structural checks below reject random memory.
    let v = |name: &str| get(name);
    if !(v("mass") >= 50.0 && v("mass") <= 10_000_000.0)
        || !(v("wheelbase") >= 0.5 && v("wheelbase") <= 100.0)
        || !(v("thrust") >= 0.0 && v("thrust") <= 1e9)
        || !(v("brake") >= 0.0 && v("brake") <= 1e9)
        || !(v("power") >= 0.0 && v("power") <= 1e9)
        || !(v("cd_area") >= 0.0 && v("cd_area") <= 1e5)
        || !(v("limit_speed") >= 0.0 && v("limit_speed") <= 1e5)
        || !(v("rider_mass") >= 0.0 && v("rider_mass") <= 1e6)
        || !(v("upturn_deg") >= 0.0 && v("upturn_deg") <= 360.0)
        || !(v("bear_cone_deg") >= 0.0 && v("bear_cone_deg") <= 360.0)
        || !(v("crash_land") >= 0.0 && v("crash_land") <= 1e9)
        || !(v("hold_dv") >= 0.0 && v("hold_dv") <= 1e9)
        || !(v("catch_friction") >= 0.0 && v("catch_friction") <= 1e6)
        || !(v("crash_friction") >= 0.0 && v("crash_friction") <= 1e6)
    {
        bail!("vehicle fields out of range");
    }
    if !(v("thrust") > 0.01 || v("power") > 0.01) {
        bail!("vehicle has no drive force");
    }
    let begin = read_u64(pid, addr + GEAR_VEC_OFF)?;
    let end = read_u64(pid, addr + GEAR_VEC_OFF + 8)?;
    let cap = read_u64(pid, addr + GEAR_VEC_OFF + 16)?;
    if begin < 0x10000 || end <= begin || end > cap {
        bail!("vehicle gear vector invalid");
    }
    let count = ((end - begin) / 4) as usize;
    if !(3..=16).contains(&count) {
        bail!("vehicle gear count invalid");
    }
    let data = memory::read(pid, begin, count * 4)?;
    let gears: Vec<f32> = data
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if gears
        .iter()
        .any(|g| !g.is_finite() || *g <= 0.1 || *g > 1e9)
    {
        bail!("vehicle gear values invalid");
    }
    Ok(VehicleInfo {
        addr,
        fields,
        gears,
        gear_begin: begin,
    })
}

pub fn scan_vehicles_fast(pid: u32, base: u64) -> Result<Vec<VehicleInfo>> {
    let regions = memory::writable_regions(pid)?;
    let mut scan_regions = Vec::new();
    if let Some(region) = regions.iter().find(|(s, e)| *s <= base && base < *e) {
        scan_regions.push(*region);
    }
    for &region in &regions {
        let small_low = region.0 < 0x1000_0000 && region.1 - region.0 <= 8 * 1024 * 1024;
        if small_low && !scan_regions.contains(&region) {
            scan_regions.push(region);
        }
    }
    Ok(sort_vehicles(scan_vehicle_pointers(
        pid,
        &scan_regions,
        &regions,
    )))
}

pub fn scan_vehicles_deep(pid: u32) -> Result<Vec<VehicleInfo>> {
    let regions = memory::writable_regions(pid)?;
    let mut found: Vec<VehicleInfo> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    const CHUNK: usize = 16 * 1024 * 1024;
    const OVERLAP: usize = BIKE_SIG.len() - 1;
    for (start, end) in regions {
        let mut pos = start;
        let mut carry: Vec<u8> = Vec::new();
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            if !carry.is_empty() {
                let take = data.len().min(OVERLAP);
                let mut combined = carry.clone();
                combined.extend_from_slice(&data[..take]);
                for off in memchr::memmem::find_iter(&combined, &BIKE_SIG) {
                    let candidate = pos - (carry.len() as u64) + off as u64;
                    collect_candidate(pid, candidate, start, end, &mut found, &mut seen);
                }
            }
            for off in memchr::memmem::find_iter(&data, &BIKE_SIG) {
                let candidate = pos + off as u64;
                collect_candidate(pid, candidate, start, end, &mut found, &mut seen);
            }
            carry = data[data.len().saturating_sub(OVERLAP)..].to_vec();
            pos += n as u64;
        }
    }
    Ok(sort_vehicles(found))
}

pub fn scan_vehicles(pid: u32, base: u64) -> Result<Vec<VehicleInfo>> {
    let fast = scan_vehicles_fast(pid, base)?;
    if fast.is_empty() {
        scan_vehicles_deep(pid)
    } else {
        Ok(fast)
    }
}

fn sort_vehicles(mut found: Vec<VehicleInfo>) -> Vec<VehicleInfo> {
    found.sort_by(|a, b| {
        let pa = a
            .fields
            .iter()
            .find(|(n, _)| *n == "power")
            .map(|(_, v)| *v)
            .unwrap_or(0.0);
        let pb = b
            .fields
            .iter()
            .find(|(n, _)| *n == "power")
            .map(|(_, v)| *v)
            .unwrap_or(0.0);
        pb.partial_cmp(&pa).unwrap_or(std::cmp::Ordering::Equal)
    });
    found
}

/// Fast path: the live machine registry holds pointers to the class configs near
/// the game-state object. Scanning those few MiB for config pointers avoids a
/// 4+ GiB signature scan.
fn scan_vehicle_pointers(
    pid: u32,
    scan_regions: &[(u64, u64)],
    all_regions: &[(u64, u64)],
) -> Vec<VehicleInfo> {
    let mut pointers = std::collections::HashSet::new();
    const CHUNK: usize = 8 * 1024 * 1024;
    for &(start, end) in scan_regions {
        let mut pos = start;
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            for chunk in data.chunks_exact(8) {
                let ptr = u64::from_le_bytes([
                    chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
                ]);
                if (0x10000..=0x0000_7FFF_FFFF_FFFF).contains(&ptr)
                    && contains_addr(all_regions, ptr)
                {
                    pointers.insert(ptr);
                }
            }
            pos += n as u64;
        }
    }
    let mut found = Vec::new();
    for ptr in pointers {
        if let Ok(info) = read_vehicle(pid, ptr) {
            found.push(info);
        }
    }
    found
}

fn contains_addr(regions: &[(u64, u64)], addr: u64) -> bool {
    let idx = regions.partition_point(|(start, _)| *start <= addr);
    idx > 0 && addr < regions[idx - 1].1
}
fn collect_candidate(
    pid: u32,
    sig_addr: u64,
    region_start: u64,
    region_end: u64,
    found: &mut Vec<VehicleInfo>,
    seen: &mut std::collections::HashSet<u64>,
) {
    if sig_addr < 0x100 {
        return;
    }
    let candidate = sig_addr - 0x100;
    if candidate < region_start || candidate + 0x6C0 > region_end || !seen.insert(candidate) {
        return;
    }
    if let Ok(info) = read_vehicle(pid, candidate) {
        found.push(info);
    }
}

pub fn write_vehicle_field(pid: u32, addr: u64, name: &str, value: f32) -> Result<()> {
    let def = field(BIKE_FIELDS, name).context("unknown vehicle field")?;
    write_f32(pid, addr + def.offset, value)
}

pub fn write_vehicle_gears(pid: u32, addr: u64, gears: &[f32]) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    if gears.len() != info.gears.len() {
        bail!("expected {} gear speeds", info.gears.len());
    }
    let mut bytes = Vec::with_capacity(gears.len() * 4);
    for g in gears {
        bytes.extend_from_slice(&g.to_le_bytes());
    }
    memory::write(pid, info.gear_begin, &bytes)
}

pub fn write_vehicle_gear(pid: u32, addr: u64, index: usize, value: f32) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    if index >= info.gears.len() {
        bail!("gear index out of range");
    }
    let mut gears = info.gears.clone();
    gears[index] = value;
    write_vehicle_gears(pid, addr, &gears)
}

pub fn write_scaled_vehicle(pid: u32, addr: u64, mult: f32) -> Result<()> {
    let stock = |name: &str| stock_value(STOCK_BIKE, name).unwrap_or(0.0);
    if (mult - 1.0).abs() < 1e-6 {
        for (name, value) in STOCK_BIKE {
            write_vehicle_field(pid, addr, name, *value)?;
        }
    } else {
        for name in [
            "power",
            "thrust",
            "brake",
            "engine_brake",
            "hold_dv",
            "catch_friction",
            "crash_land",
            "crash_friction",
        ] {
            write_vehicle_field(pid, addr, name, stock(name) * mult)?;
        }
        write_vehicle_field(pid, addr, "cd_area", (stock("cd_area") / mult).max(0.01))?;
        write_vehicle_field(
            pid,
            addr,
            "upturn_deg",
            (stock("upturn_deg") * mult).min(89.0),
        )?;
        write_vehicle_field(
            pid,
            addr,
            "bear_cone_deg",
            (stock("bear_cone_deg") * mult).min(89.0),
        )?;
    }
    let gears: Vec<f32> = STOCK_BIKE_GEARS
        .iter()
        .map(|g| (g * mult).min(500.0))
        .collect();
    write_vehicle_gears(pid, addr, &gears)
}
