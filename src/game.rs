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
pub const TEMP_OFF: u64 = 0x129C;
pub const RAIN_OFF: u64 = 0x12F0;
const SNOW_OFF: u64 = 0x1294;
const WETNESS_OFF: u64 = 0x12F4;
const SEASON_OFF: u64 = 0x1314;
const SEASON_TABLE_OFF: u64 = 0x132C;
const SEASON_STRIDE: u64 = 0x2C;
const SEASON_TEMP_FIELD: u64 = 0x00;
const SEASON_RAIN_FIELD: u64 = 0x04;
const SEASON_SNOW_FIELD: u64 = 0x08;
const SEASON_WETNESS_FIELD: u64 = 0x20;

fn season_offset(index: usize, field: u64) -> u64 {
    SEASON_TABLE_OFF + index as u64 * SEASON_STRIDE + field
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    None,
    Mul,
    Div,
    Angle,
}

#[derive(Clone, Copy, Debug)]
pub struct VehicleFieldDef {
    pub name: &'static str,
    pub offset: u64,
    pub scale: Scale,
}

#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub offset: u64,
    pub min: f32,
    pub max: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct GearVecDef {
    pub offset: u64,
    pub label: &'static str,
    pub count: usize,
    pub scale: bool,
    pub stock: &'static [f32],
}

#[derive(Debug)]
pub struct VehicleProfile {
    pub name: &'static str,
    pub fields: &'static [VehicleFieldDef],
    pub gear: Option<GearVecDef>,
    pub anchors: &'static [Anchor],
    pub stock: &'static [(&'static str, f32)],
    pub deep_string: Option<(&'static [u8], u64)>,
}

const fn vf(name: &'static str, offset: u64, scale: Scale) -> VehicleFieldDef {
    VehicleFieldDef {
        name,
        offset,
        scale,
    }
}

const fn anchor(offset: u64, min: f32, max: f32) -> Anchor {
    Anchor { offset, min, max }
}

const fn gear(
    offset: u64,
    label: &'static str,
    count: usize,
    scale: bool,
    stock: &'static [f32],
) -> GearVecDef {
    GearVecDef {
        offset,
        label,
        count,
        scale,
        stock,
    }
}

const BIKE_FIELDS: &[VehicleFieldDef] = &[
    vf("mass", 0x350, Scale::None),
    vf("wheelbase", 0x354, Scale::None),
    vf("thrust", 0x358, Scale::Mul),
    vf("brake", 0x35C, Scale::Mul),
    vf("power", 0x3B4, Scale::Mul),
    vf("engine_brake", 0x3C0, Scale::Mul),
    vf("cd_area", 0x474, Scale::Div),
    vf("engine_inertia", 0x478, Scale::None),
    vf("limit_speed", 0x59C, Scale::Mul),
    vf("bear_cone_deg", 0x5BC, Scale::Angle),
    vf("crash_land", 0x5C0, Scale::Mul),
    vf("rider_mass", 0x5C4, Scale::None),
    vf("hold_dv", 0x5D4, Scale::Mul),
    vf("catch_friction", 0x5D8, Scale::Mul),
    vf("upturn_deg", 0x5DC, Scale::Angle),
    vf("crash_friction", 0x610, Scale::Mul),
];

const BIKE_STOCK: &[(&str, f32)] = &[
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

const BIKE_GEARS: &[f32] = &[11.0, 15.0, 19.5, 24.0, 28.0, 33.0];
const BIKE_ANCHORS: &[Anchor] = &[
    anchor(0x000, 0.01, 1.0e6),
    anchor(0x004, 0.01, 1.0e6),
    anchor(0x350, 1.0, 1.0e9),
    anchor(0x354, 0.01, 1.0e6),
    anchor(0x3B4, 0.0, 1.0e12),
];

const DOZER_FIELDS: &[VehicleFieldDef] = &[
    vf("mass", 0x3D4, Scale::None),
    vf("com_y", 0x3D8, Scale::None),
    vf("track_x", 0x420, Scale::None),
    vf("rimpull", 0x0D8, Scale::Mul),
    vf("power", 0x0DC, Scale::Mul),
    vf("top_speed", 0x0E0, Scale::Mul),
    vf("pivot_speed", 0x0F8, Scale::Mul),
    vf("turn_speed", 0x0FC, Scale::Mul),
    vf("brake_rise_s", 0x0EC, Scale::Div),
    vf("track_friction", 0x3C0, Scale::None),
    vf("arm_mass", 0x474, Scale::None),
    vf("arm_length", 0x450, Scale::None),
    vf("blade_mass", 0x510, Scale::None),
    vf("blade_width", 0x504, Scale::None),
    vf("blade_height", 0x508, Scale::None),
    vf("lift_force", 0x4F0, Scale::Mul),
    vf("tilt_force", 0x4F8, Scale::Mul),
    vf("pitch_force", 0x4F4, Scale::Mul),
];

const DOZER_STOCK: &[(&str, f32)] = &[
    ("mass", 16714.0),
    ("com_y", -0.48),
    ("track_x", 1.08),
    ("rimpull", 390000.0),
    ("power", 150000.0),
    ("top_speed", 2.6),
    ("pivot_speed", 0.44),
    ("turn_speed", 0.28),
    ("brake_rise_s", 0.1),
    ("track_friction", 2.25),
    ("arm_mass", 1200.0),
    ("arm_length", 2.04),
    ("blade_mass", 1256.0),
    ("blade_width", 4.08),
    ("blade_height", 1.263),
    ("lift_force", 180000.0),
    ("tilt_force", 120000.0),
    ("pitch_force", 140000.0),
];

const DOZER_GEARS: &[f32] = &[0.4, 0.7, 1.0];
const DOZER_ANCHORS: &[Anchor] = &[
    anchor(0x3D4, 1.0, 1.0e9),
    anchor(0x420, 0.01, 1.0e6),
    anchor(0x3C0, 0.0, 1.0e9),
    anchor(0x070, 0.01, 1.0e6),
    anchor(0x474, 1.0, 1.0e9),
    anchor(0x450, 0.01, 1.0e6),
];

const LOADER_FIELDS: &[VehicleFieldDef] = &[
    vf("mass_front", 0x7A0, Scale::None),
    vf("mass_rear", 0x7A4, Scale::None),
    vf("track", 0x008, Scale::None),
    vf("rimpull", 0x068, Scale::Mul),
    vf("power", 0x06C, Scale::Mul),
    vf("top_speed", 0x070, Scale::Mul),
    vf("engine_drag", 0x14C, Scale::Div),
    vf("arm_mass", 0x860, Scale::None),
    vf("arm_length", 0x850, Scale::None),
    vf("bucket_half_width", 0x8C0, Scale::None),
    vf("bucket_depth", 0x8C4, Scale::None),
    vf("steer_max_deg", 0x810, Scale::None),
    vf("steer_torque", 0x818, Scale::Mul),
];

const LOADER_STOCK: &[(&str, f32)] = &[
    ("mass_front", 6390.0),
    ("mass_rear", 15280.0),
    ("track", 2.266),
    ("rimpull", 243000.0),
    ("power", 194000.0),
    ("top_speed", 14.0),
    ("engine_drag", 62500.0),
    ("arm_mass", 2430.0),
    ("arm_length", 3.14056),
    ("bucket_half_width", 1.3599),
    ("bucket_depth", 1.457),
    ("steer_max_deg", 40.0),
    ("steer_torque", 245000.0),
];

const LOADER_GEARS: &[f32] = &[0.15, 0.3, 0.55, 1.0];
const LOADER_ANCHORS: &[Anchor] = &[
    anchor(0x7A0, 1.0, 1.0e9),
    anchor(0x7A4, 1.0, 1.0e9),
    anchor(0x008, 0.01, 1.0e6),
    anchor(0x068, 0.0, 1.0e12),
    anchor(0x850, 0.01, 1.0e6),
    anchor(0x000, 0.01, 1.0e6),
];

const HAULER_FIELDS: &[VehicleFieldDef] = &[
    vf("mass_front", 0x760, Scale::None),
    vf("mass_rear", 0x764, Scale::None),
    vf("track", 0x3D8, Scale::None),
    vf("rimpull", 0x438, Scale::Mul),
    vf("power", 0x43C, Scale::Mul),
    vf("top_speed", 0x440, Scale::Mul),
    vf("engine_drag", 0x51C, Scale::Div),
    vf("bed_mass", 0x88C, Scale::None),
    vf("bed_tip_force", 0x530, Scale::Mul),
    vf("bed_tip_max_deg", 0x890, Scale::None),
    vf("steer_max_deg", 0x814, Scale::None),
    vf("steer_torque", 0x81C, Scale::Mul),
];

const HAULER_STOCK: &[(&str, f32)] = &[
    ("mass_front", 9000.0),
    ("mass_rear", 5500.0),
    ("track", 2.18),
    ("rimpull", 150000.0),
    ("power", 170000.0),
    ("top_speed", 14.0),
    ("engine_drag", 35000.0),
    ("bed_mass", 3000.0),
    ("bed_tip_force", 300000.0),
    ("bed_tip_max_deg", 56.0),
    ("steer_max_deg", 45.0),
    ("steer_torque", 250000.0),
];

const HAULER_GEARS: &[f32] = &[0.15, 0.3, 0.55, 1.0];
const HAULER_ANCHORS: &[Anchor] = &[
    anchor(0x760, 1.0, 1.0e9),
    anchor(0x764, 1.0, 1.0e9),
    anchor(0x3D8, 0.01, 1.0e6),
    anchor(0x438, 0.0, 1.0e12),
    anchor(0x88C, 1.0, 1.0e9),
    anchor(0x3D0, 0.01, 1.0e6),
];

const COMPACTOR_FIELDS: &[VehicleFieldDef] = &[
    vf("mass_front", 0x370, Scale::None),
    vf("mass_rear", 0x374, Scale::None),
    vf("track", 0x008, Scale::None),
    vf("rimpull", 0x068, Scale::Mul),
    vf("power", 0x06C, Scale::Mul),
    vf("top_speed", 0x070, Scale::Mul),
    vf("engine_drag", 0x14C, Scale::Div),
    vf("drum_radius", 0x390, Scale::None),
    vf("drum_width", 0x3E8, Scale::None),
    vf("steer_max_deg", 0x3F0, Scale::None),
    vf("steer_torque", 0x3F8, Scale::Mul),
];

const COMPACTOR_STOCK: &[(&str, f32)] = &[
    ("mass_front", 6450.0),
    ("mass_rear", 5175.0),
    ("track", 1.67),
    ("rimpull", 80000.0),
    ("power", 70000.0),
    ("top_speed", 3.33),
    ("engine_drag", 40000.0),
    ("drum_radius", 0.75),
    ("drum_width", 2.13),
    ("steer_max_deg", 36.0),
    ("steer_torque", 150000.0),
];

const COMPACTOR_GEARS: &[f32] = &[0.21, 0.31, 0.42, 0.63, 1.0];
const COMPACTOR_ANCHORS: &[Anchor] = &[
    anchor(0x370, 1.0, 1.0e9),
    anchor(0x374, 1.0, 1.0e9),
    anchor(0x008, 0.01, 1.0e6),
    anchor(0x390, 0.01, 1.0e6),
    anchor(0x3E8, 0.01, 1.0e6),
    anchor(0x068, 0.0, 1.0e12),
];

const TRUCK_FIELDS: &[VehicleFieldDef] = &[
    vf("mass", 0x370, Scale::None),
    vf("track", 0x008, Scale::None),
    vf("engine_torque", 0x05C, Scale::Mul),
    vf("brake_torque", 0x450, Scale::Mul),
    vf("max_speed", 0x454, Scale::Mul),
    vf("engine_inertia", 0x47C, Scale::None),
    vf("steer_max_deg", 0x448, Scale::None),
    vf("steer_rate", 0x150, Scale::Mul),
    vf("differential_ratio", 0x140, Scale::None),
];

const TRUCK_STOCK: &[(&str, f32)] = &[
    ("mass", 2600.0),
    ("track", 1.67),
    ("engine_torque", 650.0),
    ("brake_torque", 5000.0),
    ("max_speed", 28.0),
    ("engine_inertia", 0.6),
    ("steer_max_deg", 35.0),
    ("steer_rate", 2.0),
    ("differential_ratio", 5.5),
];

const TRUCK_GEARS: &[f32] = &[4.0, 2.4, 1.5];
const TRUCK_ANCHORS: &[Anchor] = &[
    anchor(0x370, 1.0, 1.0e9),
    anchor(0x008, 0.01, 1.0e6),
    anchor(0x05C, 0.01, 1.0e12),
    anchor(0x450, 0.01, 1.0e12),
    anchor(0x454, 0.01, 1.0e9),
];

const EXCAVATOR_FIELDS: &[VehicleFieldDef] = &[
    vf("mass", 0x3C8, Scale::None),
    vf("com_y", 0x3CC, Scale::None),
    vf("track_x", 0x3E0, Scale::None),
    vf("rimpull", 0x068, Scale::Mul),
    vf("power", 0x06C, Scale::Mul),
    vf("top_speed", 0x070, Scale::Mul),
    vf("turn_speed", 0x08C, Scale::Mul),
    vf("stroke_s", 0x080, Scale::Div),
    vf("slew_rate", 0x8AC, Scale::Mul),
    vf("slew_torque", 0x8D4, Scale::Mul),
    vf("slew_brake", 0x8D8, Scale::Mul),
    vf("pump_power", 0x8B4, Scale::Mul),
    vf("boom_force", 0x8F4, Scale::Mul),
    vf("stick_force", 0x8F8, Scale::Mul),
    vf("bucket_force", 0x8FC, Scale::Mul),
    vf("house_half_x", 0x3F0, Scale::None),
    vf("house_half_y", 0x3F4, Scale::None),
    vf("house_half_z", 0x3F8, Scale::None),
];

const EXCAVATOR_STOCK: &[(&str, f32)] = &[
    ("mass", 31500.0),
    ("com_y", -0.279),
    ("track_x", 1.2741),
    ("rimpull", 1230000.0),
    ("power", 299000.0),
    ("top_speed", 3.675),
    ("turn_speed", 0.65),
    ("stroke_s", 0.52),
    ("slew_rate", 0.67625),
    ("slew_torque", 373957.5),
    ("slew_brake", 2_000_000.0),
    ("pump_power", 161000.0),
    ("boom_force", 131440.0),
    ("stick_force", 97648.0),
    ("bucket_force", 191700.0),
    ("house_half_x", 1.3904),
    ("house_half_y", 0.9626),
    ("house_half_z", 2.3018),
];

const EXCAVATOR_GEARS: &[f32] = &[0.5, 0.75];
const EXCAVATOR_ANCHORS: &[Anchor] = &[
    anchor(0x3C8, 1.0, 1.0e9),
    anchor(0x3E0, 0.01, 1.0e6),
    anchor(0x068, 0.0, 1.0e12),
    anchor(0x06C, 0.0, 1.0e12),
    anchor(0x3F0, 0.01, 1.0e6),
];

pub const VEHICLE_PROFILES: &[VehicleProfile] = &[
    VehicleProfile {
        name: "Dirtbike",
        fields: BIKE_FIELDS,
        gear: Some(gear(0x6A8, "gear", 6, true, BIKE_GEARS)),
        anchors: BIKE_ANCHORS,
        stock: BIKE_STOCK,
        deep_string: None,
    },
    VehicleProfile {
        name: "Dozer",
        fields: DOZER_FIELDS,
        gear: Some(gear(0x100, "range", 3, true, DOZER_GEARS)),
        anchors: DOZER_ANCHORS,
        stock: DOZER_STOCK,
        deep_string: Some((b"Drive_Dozer", 0x8E0)),
    },
    VehicleProfile {
        name: "Large loader",
        fields: LOADER_FIELDS,
        gear: Some(gear(0x090, "range", 4, true, LOADER_GEARS)),
        anchors: LOADER_ANCHORS,
        stock: LOADER_STOCK,
        deep_string: Some((b"large_loader", 0x390)),
    },
    VehicleProfile {
        name: "Hauler",
        fields: HAULER_FIELDS,
        gear: Some(gear(0x460, "range", 4, true, HAULER_GEARS)),
        anchors: HAULER_ANCHORS,
        stock: HAULER_STOCK,
        deep_string: Some((b"Drive_Hauler", 0x3C0)),
    },
    VehicleProfile {
        name: "Compactor",
        fields: COMPACTOR_FIELDS,
        gear: Some(gear(0x090, "range", 5, true, COMPACTOR_GEARS)),
        anchors: COMPACTOR_ANCHORS,
        stock: COMPACTOR_STOCK,
        deep_string: Some((b"Drive_Compactor", 0x820)),
    },
    VehicleProfile {
        name: "Truck",
        fields: TRUCK_FIELDS,
        gear: Some(gear(0x110, "gear ratio", 3, false, TRUCK_GEARS)),
        anchors: TRUCK_ANCHORS,
        stock: TRUCK_STOCK,
        deep_string: Some((b"Drive_Truck", 0x840)),
    },
    VehicleProfile {
        name: "Excavator",
        fields: EXCAVATOR_FIELDS,
        gear: Some(gear(0x090, "range", 2, true, EXCAVATOR_GEARS)),
        anchors: EXCAVATOR_ANCHORS,
        stock: EXCAVATOR_STOCK,
        deep_string: Some((b"Drive_Excavator", 0x860)),
    },
];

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

#[derive(Debug, Clone)]
pub struct VehicleInfo {
    pub addr: u64,
    pub profile: &'static VehicleProfile,
    pub fields: Vec<(&'static str, f32)>,
    pub gears: Vec<f32>,
    pub gear_begin: u64,
    pub variants: Vec<u64>,
}

impl VehicleInfo {
    pub fn name(&self) -> &'static str {
        self.profile.name
    }

    pub fn gear_label(&self) -> &'static str {
        self.profile.gear.map(|g| g.label).unwrap_or("gear")
    }

    pub fn total_mass(&self) -> Option<f32> {
        let front = self
            .fields
            .iter()
            .find(|(name, _)| *name == "mass_front")
            .map(|(_, value)| *value);
        let rear = self
            .fields
            .iter()
            .find(|(name, _)| *name == "mass_rear")
            .map(|(_, value)| *value);
        match (front, rear) {
            (Some(a), Some(b)) => Some(a + b),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => self
                .fields
                .iter()
                .find(|(name, _)| *name == "mass")
                .map(|(_, value)| *value),
        }
    }
}

#[derive(Debug, Clone)]
pub struct WeatherState {
    pub temperature_c: f32,
    pub rain_mm_h: f32,
    pub snow_m_h: f32,
    pub wetness: f32,
    pub season: u8,
    pub season_temp: [f32; 4],
    pub season_rain: [f32; 4],
    pub season_snow: [f32; 4],
    pub season_wetness: [f32; 4],
}

#[derive(Debug, Clone, Copy)]
pub struct WeatherTarget {
    pub season: u8,
    pub temperature_c: f32,
    pub rain_mm_h: f32,
    pub snow_m_h: f32,
    pub wetness: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct SeasonDefaults {
    pub temperature_c: f32,
    pub rain_mm_h: f32,
    pub snow_m_h: f32,
    pub wetness: f32,
}

impl SeasonDefaults {
    pub fn stock(season: u8) -> Self {
        match season.min(3) {
            0 => Self {
                temperature_c: 15.0,
                rain_mm_h: 10.0,
                snow_m_h: 0.0,
                wetness: 0.0,
            },
            1 => Self {
                temperature_c: 6.0,
                rain_mm_h: 20.0,
                snow_m_h: 0.0,
                wetness: 0.0,
            },
            2 => Self {
                temperature_c: -5.0,
                rain_mm_h: 0.0,
                snow_m_h: 0.3,
                wetness: 1.0,
            },
            _ => Self {
                temperature_c: 8.0,
                rain_mm_h: 8.0,
                snow_m_h: 0.0,
                wetness: 0.9,
            },
        }
    }
}

impl WeatherState {
    pub fn season_name(&self) -> &'static str {
        match self.season {
            0 => "Summer",
            1 => "Fall",
            2 => "Winter",
            3 => "Spring",
            _ => "Unknown",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GameState {
    pub base: u64,
    pub money: f64,
    pub tick: u32,
    pub max_charges: i32,
    pub blast: Vec<(&'static str, f32)>,
    pub walk: Vec<(&'static str, f32)>,
    pub weather: WeatherState,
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

pub fn read_weather(pid: u32, base: u64) -> Result<WeatherState> {
    let mut season_temp = [0.0f32; 4];
    let mut season_rain = [0.0f32; 4];
    let mut season_snow = [0.0f32; 4];
    let mut season_wetness = [0.0f32; 4];
    for index in 0..4 {
        season_temp[index] = read_f32(pid, base + season_offset(index, SEASON_TEMP_FIELD))?;
        season_rain[index] = read_f32(pid, base + season_offset(index, SEASON_RAIN_FIELD))?;
        season_snow[index] = read_f32(pid, base + season_offset(index, SEASON_SNOW_FIELD))?;
        season_wetness[index] = read_f32(pid, base + season_offset(index, SEASON_WETNESS_FIELD))?;
    }
    let season = memory::read(pid, base + SEASON_OFF, 1)?[0];
    Ok(WeatherState {
        temperature_c: read_f32(pid, base + TEMP_OFF)?,
        rain_mm_h: read_f32(pid, base + RAIN_OFF)?,
        snow_m_h: read_f32(pid, base + SNOW_OFF)?,
        wetness: read_f32(pid, base + WETNESS_OFF)?,
        season,
        season_temp,
        season_rain,
        season_snow,
        season_wetness,
    })
}

#[derive(Clone, Copy)]
struct WeatherSaved {
    season: u8,
    temperature_c: f32,
    rain_mm_h: f32,
    snow_m_h: f32,
    wetness: f32,
    season_temp: [f32; 4],
    season_rain: [f32; 4],
    season_snow: [f32; 4],
    season_wetness: [f32; 4],
}

fn saved_weather(state: &WeatherState) -> WeatherSaved {
    WeatherSaved {
        season: state.season,
        temperature_c: state.temperature_c,
        rain_mm_h: state.rain_mm_h,
        snow_m_h: state.snow_m_h,
        wetness: state.wetness,
        season_temp: state.season_temp,
        season_rain: state.season_rain,
        season_snow: state.season_snow,
        season_wetness: state.season_wetness,
    }
}

fn write_weather_target(pid: u32, base: u64, target: WeatherTarget) -> Result<()> {
    write_f32(pid, base + TEMP_OFF, target.temperature_c)?;
    write_f32(pid, base + RAIN_OFF, target.rain_mm_h)?;
    write_f32(pid, base + SNOW_OFF, target.snow_m_h)?;
    write_f32(pid, base + WETNESS_OFF, target.wetness)?;
    memory::write(pid, base + SEASON_OFF, &[target.season])?;
    for index in 0..4 {
        write_f32(
            pid,
            base + season_offset(index, SEASON_TEMP_FIELD),
            target.temperature_c,
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_RAIN_FIELD),
            target.rain_mm_h,
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_SNOW_FIELD),
            target.snow_m_h,
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_WETNESS_FIELD),
            target.wetness,
        )?;
    }
    Ok(())
}

fn restore_weather_saved(pid: u32, base: u64, saved: &WeatherSaved) -> Result<()> {
    write_f32(pid, base + TEMP_OFF, saved.temperature_c)?;
    write_f32(pid, base + RAIN_OFF, saved.rain_mm_h)?;
    write_f32(pid, base + SNOW_OFF, saved.snow_m_h)?;
    write_f32(pid, base + WETNESS_OFF, saved.wetness)?;
    memory::write(pid, base + SEASON_OFF, &[saved.season])?;
    for index in 0..4 {
        write_f32(
            pid,
            base + season_offset(index, SEASON_TEMP_FIELD),
            saved.season_temp[index],
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_RAIN_FIELD),
            saved.season_rain[index],
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_SNOW_FIELD),
            saved.season_snow[index],
        )?;
        write_f32(
            pid,
            base + season_offset(index, SEASON_WETNESS_FIELD),
            saved.season_wetness[index],
        )?;
    }
    Ok(())
}

pub struct WeatherOverride {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    pid: u32,
    base: u64,
    saved: WeatherSaved,
}

impl WeatherOverride {
    pub fn start(pid: u32, base: u64, target: WeatherTarget) -> Result<Self> {
        let state = read_weather(pid, base)?;
        let saved = saved_weather(&state);
        if let Err(error) = write_weather_target(pid, base, target) {
            let _ = restore_weather_saved(pid, base, &saved);
            return Err(error);
        }
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_thread = stop.clone();
        let handle = std::thread::spawn(move || {
            while !stop_thread.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = write_weather_target(pid, base, target);
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        });
        Ok(Self {
            stop,
            handle: Some(handle),
            pid,
            base,
            saved,
        })
    }
}

impl Drop for WeatherOverride {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        let _ = restore_weather_saved(self.pid, self.base, &self.saved);
    }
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
    let weather = read_weather(pid, base)?;
    Ok(GameState {
        base,
        money,
        tick,
        max_charges,
        blast,
        walk,
        weather,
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

const MAX_GEAR_COUNT: usize = 32;

fn read_gear_vec(pid: u32, ptr_addr: u64, def: GearVecDef) -> Result<(u64, Vec<f32>)> {
    let begin = read_u64(pid, ptr_addr)?;
    let end = read_u64(pid, ptr_addr + 8)?;
    let cap = read_u64(pid, ptr_addr + 16)?;
    if begin < 0x10000 || end <= begin || end > cap {
        bail!("{} vector invalid", def.label);
    }
    let len = end - begin;
    if len % 4 != 0 {
        bail!("{} vector length invalid", def.label);
    }
    let count = (len / 4) as usize;
    if count > MAX_GEAR_COUNT {
        bail!("{} count invalid", def.label);
    }
    let data = memory::read(pid, begin, len as usize)?;
    let values: Vec<f32> = data
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if values
        .iter()
        .any(|value| !value.is_finite() || *value < 0.0 || *value > 1e9)
    {
        bail!("{} values invalid", def.label);
    }
    Ok((begin, values))
}

fn profile_matches(pid: u32, addr: u64, profile: &VehicleProfile) -> Result<bool> {
    for anchor in profile.anchors {
        let Ok(value) = read_f32(pid, addr + anchor.offset) else {
            return Ok(false);
        };
        if !value.is_finite() || value < anchor.min || value > anchor.max {
            return Ok(false);
        }
    }
    if let Some(gear) = profile.gear {
        let Ok((_, values)) = read_gear_vec(pid, addr + gear.offset, gear) else {
            return Ok(false);
        };
        if values.len() != gear.count || !values.iter().any(|value| *value > 0.1) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn read_vehicle(pid: u32, addr: u64) -> Result<VehicleInfo> {
    let mut matched = None;
    for profile in VEHICLE_PROFILES {
        if profile_matches(pid, addr, profile)? {
            matched = Some(profile);
            break;
        }
    }
    let profile = matched.context("no vehicle profile matched")?;
    let mut fields = Vec::new();
    for def in profile.fields {
        fields.push((def.name, read_f32(pid, addr + def.offset)?));
    }
    let (gear_begin, gears) = match profile.gear {
        Some(gear) => read_gear_vec(pid, addr + gear.offset, gear)?,
        None => (0, Vec::new()),
    };
    Ok(VehicleInfo {
        addr,
        profile,
        fields,
        gears,
        gear_begin,
        variants: vec![addr],
    })
}

pub fn scan_vehicles_fast(pid: u32, base: u64) -> Result<Vec<VehicleInfo>> {
    let regions = memory::writable_regions(pid)?;
    let mut scan_regions = Vec::new();
    let base_region = regions
        .iter()
        .find(|(s, e)| *s <= base && base < *e)
        .copied();
    if let Some(region) = base_region {
        scan_regions.push(region);
    }
    for &region in &regions {
        let small_low = region.0 < 0x1000_0000 && region.1 - region.0 <= 8 * 1024 * 1024;
        if small_low && !scan_regions.contains(&region) {
            scan_regions.push(region);
        }
    }
    let mut found = scan_vehicle_pointers(pid, &scan_regions, &regions);
    if let Some(region) = base_region {
        let canonical = find_canonical_vehicle_addrs(pid, region, &found);
        found = one_per_class(found, &canonical);
    } else {
        found = one_per_class(found, &std::collections::HashSet::new());
    }
    Ok(sort_vehicles(found))
}

pub fn scan_vehicles_deep(pid: u32, base: u64) -> Result<Vec<VehicleInfo>> {
    let regions = memory::writable_regions(pid)?;
    let base_region = regions
        .iter()
        .find(|(s, e)| *s <= base && base < *e)
        .copied();
    let mut found: Vec<VehicleInfo> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut needles: Vec<(&[u8], u64)> = vec![(&BIKE_SIG, 0x100)];
    for profile in VEHICLE_PROFILES {
        if let Some((needle, offset)) = profile.deep_string {
            needles.push((needle, offset));
        }
    }
    const CHUNK: usize = 16 * 1024 * 1024;
    let overlap = needles
        .iter()
        .map(|(needle, _)| needle.len())
        .max()
        .unwrap_or(0)
        .saturating_sub(1);
    for (start, end) in regions {
        let mut pos = start;
        let mut carry: Vec<u8> = Vec::new();
        while pos < end {
            let n = ((end - pos) as usize).min(CHUNK);
            let Ok(data) = memory::read(pid, pos, n) else {
                break;
            };
            if !carry.is_empty() {
                let take = data.len().min(overlap);
                let mut combined = carry.clone();
                combined.extend_from_slice(&data[..take]);
                let base = pos - carry.len() as u64;
                for (needle, offset) in &needles {
                    for off in memchr::memmem::find_iter(&combined, *needle) {
                        let Some(candidate) = (base + off as u64).checked_sub(*offset) else {
                            continue;
                        };
                        collect_vehicle_at(pid, candidate, start, end, &mut found, &mut seen);
                    }
                }
            }
            for (needle, offset) in &needles {
                for off in memchr::memmem::find_iter(&data, *needle) {
                    let Some(candidate) = (pos + off as u64).checked_sub(*offset) else {
                        continue;
                    };
                    collect_vehicle_at(pid, candidate, start, end, &mut found, &mut seen);
                }
            }
            carry = data[data.len().saturating_sub(overlap)..].to_vec();
            pos += n as u64;
        }
    }
    if let Some(region) = base_region {
        let canonical = find_canonical_vehicle_addrs(pid, region, &found);
        found = one_per_class(found, &canonical);
    } else {
        found = one_per_class(found, &std::collections::HashSet::new());
    }
    Ok(sort_vehicles(found))
}

pub fn scan_vehicles(pid: u32, base: u64) -> Result<Vec<VehicleInfo>> {
    let fast = scan_vehicles_fast(pid, base)?;
    if fast.is_empty() {
        scan_vehicles_deep(pid, base)
    } else {
        Ok(fast)
    }
}

fn find_canonical_vehicle_addrs(
    pid: u32,
    base_region: (u64, u64),
    vehicles: &[VehicleInfo],
) -> std::collections::HashSet<u64> {
    let addresses: std::collections::HashSet<u64> =
        vehicles.iter().map(|vehicle| vehicle.addr).collect();
    let names: std::collections::HashMap<u64, &'static str> = vehicles
        .iter()
        .map(|vehicle| (vehicle.addr, vehicle.name()))
        .collect();
    if addresses.is_empty() {
        return std::collections::HashSet::new();
    }
    let (start, end) = base_region;
    let mut positions = Vec::new();
    const CHUNK: usize = 8 * 1024 * 1024;
    let mut pos = start;
    while pos < end {
        let n = ((end - pos) as usize).min(CHUNK);
        let Ok(data) = memory::read(pid, pos, n) else {
            break;
        };
        for (index, chunk) in data.chunks_exact(8).enumerate() {
            let ptr = u64::from_le_bytes([
                chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
            ]);
            if addresses.contains(&ptr) {
                positions.push((pos + (index * 8) as u64, ptr));
            }
        }
        pos += n as u64;
    }
    const SLOTS: u64 = 10;
    let mut best: Option<(usize, usize, usize, Vec<u64>)> = None;
    for (position, _) in positions {
        for slot in 0..SLOTS {
            let Some(window) = position.checked_sub(slot * 0x10) else {
                continue;
            };
            if window < start || window + SLOTS * 0x10 > end {
                continue;
            }
            let mut valid = 0;
            let mut invalid = 0;
            let mut classes = std::collections::HashSet::new();
            let mut canonical = Vec::new();
            for index in 0..SLOTS {
                let slot_addr = window + index * 0x10;
                let Ok(ptr) = read_u64(pid, slot_addr) else {
                    invalid += 1;
                    continue;
                };
                if ptr == 0 {
                    continue;
                }
                let Ok(meta) = read_u64(pid, slot_addr + 8) else {
                    invalid += 1;
                    continue;
                };
                if meta != ptr.wrapping_sub(0x10) {
                    invalid += 1;
                    continue;
                }
                if let Some(name) = names.get(&ptr) {
                    valid += 1;
                    classes.insert(*name);
                    canonical.push(ptr);
                } else if read_u64(pid, ptr).is_ok() {
                    // The registry also holds machine classes that are not
                    // mapped yet. They are still valid slots in the same
                    // table, so do not reject the whole registry window.
                    valid += 1;
                } else {
                    invalid += 1;
                }
            }
            if valid == 0 || invalid != 0 {
                continue;
            }
            let distinct = classes.len();
            let better = match &best {
                None => true,
                Some((best_distinct, best_valid, best_invalid, _)) => {
                    distinct > *best_distinct
                        || (distinct == *best_distinct && valid > *best_valid)
                        || (distinct == *best_distinct
                            && valid == *best_valid
                            && invalid < *best_invalid)
                }
            };
            if better {
                best = Some((distinct, valid, invalid, canonical));
            }
        }
    }
    best.map(|(_, _, _, canonical)| canonical.into_iter().collect())
        .unwrap_or_default()
}

fn one_per_class(
    found: Vec<VehicleInfo>,
    canonical: &std::collections::HashSet<u64>,
) -> Vec<VehicleInfo> {
    let mut grouped: std::collections::HashMap<&'static str, Vec<VehicleInfo>> =
        std::collections::HashMap::new();
    for vehicle in found {
        grouped.entry(vehicle.name()).or_default().push(vehicle);
    }
    let mut selected = Vec::new();
    for (_, mut group) in grouped {
        group.sort_by_key(|vehicle| (!canonical.contains(&vehicle.addr), vehicle.addr));
        let mut iter = group.into_iter();
        let Some(mut best) = iter.next() else {
            continue;
        };
        let mut variants: Vec<u64> = iter.map(|vehicle| vehicle.addr).collect();
        variants.push(best.addr);
        variants.sort_unstable();
        variants.dedup();
        best.variants = variants;
        selected.push(best);
    }
    selected
}

fn sort_vehicles(mut found: Vec<VehicleInfo>) -> Vec<VehicleInfo> {
    found.sort_by_key(|vehicle| vehicle.addr);
    found.dedup_by_key(|vehicle| vehicle.addr);
    found.sort_by(|a, b| {
        a.name().cmp(b.name()).then_with(|| {
            let ma = a.total_mass().unwrap_or(0.0);
            let mb = b.total_mass().unwrap_or(0.0);
            mb.partial_cmp(&ma).unwrap_or(std::cmp::Ordering::Equal)
        })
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
    let mut seen = std::collections::HashSet::new();
    for ptr in pointers {
        if let Ok(info) = read_vehicle(pid, ptr) {
            if seen.insert(info.addr) {
                found.push(info);
            }
        }
    }
    found
}

fn contains_addr(regions: &[(u64, u64)], addr: u64) -> bool {
    let idx = regions.partition_point(|(start, _)| *start <= addr);
    idx > 0 && addr < regions[idx - 1].1
}
fn collect_vehicle_at(
    pid: u32,
    candidate: u64,
    region_start: u64,
    region_end: u64,
    found: &mut Vec<VehicleInfo>,
    seen: &mut std::collections::HashSet<u64>,
) {
    if candidate < region_start
        || candidate >= region_end
        || !candidate.is_multiple_of(8)
        || !seen.insert(candidate)
    {
        return;
    }
    if let Ok(info) = read_vehicle(pid, candidate) {
        found.push(info);
    }
}

pub fn write_vehicle_field(pid: u32, addr: u64, name: &str, value: f32) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    let def = info
        .profile
        .fields
        .iter()
        .find(|def| def.name == name)
        .with_context(|| format!("unknown vehicle field {name}"))?;
    write_f32(pid, addr + def.offset, value)
}

pub fn write_vehicle_gears(pid: u32, addr: u64, gears: &[f32]) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    if gears.len() != info.gears.len() {
        bail!("expected {} {} values", info.gears.len(), info.gear_label());
    }
    let mut bytes = Vec::with_capacity(gears.len() * 4);
    for gear in gears {
        bytes.extend_from_slice(&gear.to_le_bytes());
    }
    memory::write(pid, info.gear_begin, &bytes)
}

pub fn write_vehicle_gear(pid: u32, addr: u64, index: usize, value: f32) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    if index >= info.gears.len() {
        bail!("{} index out of range", info.gear_label());
    }
    let mut gears = info.gears.clone();
    gears[index] = value;
    write_vehicle_gears(pid, addr, &gears)
}

pub fn write_scaled_vehicle(pid: u32, addr: u64, mult: f32) -> Result<()> {
    let info = read_vehicle(pid, addr)?;
    let profile = info.profile;
    let stock = |name: &str| stock_value(profile.stock, name);
    if (mult - 1.0).abs() < 1e-6 {
        for (name, value) in profile.stock {
            write_vehicle_field(pid, addr, name, *value)?;
        }
    } else {
        for def in profile.fields {
            let Some(stock) = stock(def.name) else {
                continue;
            };
            let value = match def.scale {
                Scale::None => continue,
                Scale::Mul => stock * mult,
                Scale::Div => (stock / mult).max(0.0001),
                Scale::Angle => (stock * mult).min(89.0),
            };
            write_vehicle_field(pid, addr, def.name, value)?;
        }
    }
    if let Some(gear) = profile.gear {
        if gear.scale {
            let values: Vec<f32> = gear
                .stock
                .iter()
                .map(|value| (value * mult).min(500.0))
                .collect();
            write_vehicle_gears(pid, addr, &values)?;
        } else if (mult - 1.0).abs() < 1e-6 {
            write_vehicle_gears(pid, addr, gear.stock)?;
        }
    }
    Ok(())
}

pub fn write_vehicle_field_variants(pid: u32, addrs: &[u64], name: &str, value: f32) -> Result<()> {
    for &addr in addrs {
        write_vehicle_field(pid, addr, name, value)?;
    }
    Ok(())
}

pub fn write_vehicle_gear_variants(
    pid: u32,
    addrs: &[u64],
    index: usize,
    value: f32,
) -> Result<()> {
    for &addr in addrs {
        write_vehicle_gear(pid, addr, index, value)?;
    }
    Ok(())
}

pub fn write_scaled_vehicle_variants(pid: u32, addrs: &[u64], mult: f32) -> Result<()> {
    for &addr in addrs {
        write_scaled_vehicle(pid, addr, mult)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_per_class_keeps_canonical_and_variants() {
        let profile = &VEHICLE_PROFILES[0];
        let make = |addr| VehicleInfo {
            addr,
            profile,
            fields: Vec::new(),
            gears: Vec::new(),
            gear_begin: 0,
            variants: vec![addr],
        };
        let found = vec![make(0x100), make(0x300), make(0x200)];
        let canonical = std::collections::HashSet::from([0x300]);
        let selected = one_per_class(found, &canonical);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].addr, 0x300);
        assert_eq!(selected[0].variants, vec![0x100, 0x200, 0x300]);
    }

    #[test]
    fn every_field_has_a_stock_value() {
        for profile in VEHICLE_PROFILES {
            for field in profile.fields {
                assert!(
                    profile.stock.iter().any(|(name, _)| *name == field.name),
                    "{} has no stock value for {}",
                    profile.name,
                    field.name
                );
            }
            if let Some(gear) = profile.gear {
                assert_eq!(
                    gear.stock.len(),
                    gear.count,
                    "{} has a gear stock mismatch",
                    profile.name
                );
            }
        }
    }
}
