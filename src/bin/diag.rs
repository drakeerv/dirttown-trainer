#![allow(dead_code)]
#[path = "../game.rs"]
mod game;
#[path = "../memory.rs"]
mod memory;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scan = args.iter().any(|a| a == "--vehicles");
    let fast_only = args.iter().any(|a| a == "--fast");
    let deep_only = args.iter().any(|a| a == "--deep");
    let write_test = args.iter().any(|a| a == "--write-test");
    let vehicle_write_test = args.iter().any(|a| a == "--vehicle-write-test");
    let vehicle_scale_test = args.iter().any(|a| a == "--vehicle-scale-test");
    let rain_off_test = args.iter().any(|a| a == "--rain-off-test");

    println!("=== diagnostics ===");
    for line in game::debug_info() {
        println!("{line}");
    }
    println!("===================");

    let started = std::time::Instant::now();
    let result = game::connect();
    let connect_ms = started.elapsed().as_millis();
    match result {
        Ok(connected) => {
            println!("connect ms: {connect_ms}");
            println!("pid: {}", connected.pid);
            println!("game state: {:#x}", connected.game.base);
            println!("money: {:.2}", connected.game.money);
            println!("tick: {}", connected.game.tick);
            println!("max charges: {}", connected.game.max_charges);
            let weather = &connected.game.weather;
            println!(
                "weather temp: {:.1} C, rain: {:.1} mm/h, snow: {:.2} m/h, wetness: {:.2}, season: {}",
                weather.temperature_c,
                weather.rain_mm_h,
                weather.snow_m_h,
                weather.wetness,
                weather.season_name()
            );
            println!("weather season rain: {:?}", weather.season_rain);
            if rain_off_test {
                let before = connected.game.weather.clone();
                let target = game::WeatherTarget {
                    season: before.season,
                    temperature_c: before.temperature_c,
                    rain_mm_h: 0.0,
                    snow_m_h: before.snow_m_h,
                    wetness: before.wetness,
                };
                match game::WeatherOverride::start(connected.pid, connected.game.base, target) {
                    Ok(over) => {
                        match game::read_weather(connected.pid, connected.game.base) {
                            Ok(active) => println!(
                                "weather override active: rain={:.1}, season_rain={:?}",
                                active.rain_mm_h, active.season_rain
                            ),
                            Err(e) => eprintln!("weather override active read failed: {e:#}"),
                        }
                        drop(over);
                        match game::read_weather(connected.pid, connected.game.base) {
                            Ok(after) => println!(
                                "weather override restored: rain={:.1} (was {:.1}), season_rain={:?} (was {:?})",
                                after.rain_mm_h, before.rain_mm_h, after.season_rain, before.season_rain
                            ),
                            Err(e) => eprintln!("weather override restored read failed: {e:#}"),
                        }
                    }
                    Err(e) => eprintln!("weather override test failed: {e:#}"),
                }
            }
            if write_test {
                let base = connected.game.base;
                let pid = connected.pid;
                let r1 = game::write_f64(pid, base + game::CRED_OFF, connected.game.money)
                    .and_then(|_| game::read_f64(pid, base + game::CRED_OFF));
                let r2 = game::write_i32(
                    pid,
                    base + game::MAX_CHARGES_OFF,
                    connected.game.max_charges,
                )
                .and_then(|_| game::read_i32(pid, base + game::MAX_CHARGES_OFF));
                println!("write-test money: {r1:?}");
                println!("write-test charges: {r2:?}");
            }
            for (name, value) in &connected.game.blast {
                println!("blast {name}: {value}");
            }
            for (name, value) in &connected.game.walk {
                println!("walk {name}: {value}");
            }
            if scan {
                let started = std::time::Instant::now();
                let result = if fast_only {
                    game::scan_vehicles_fast(connected.pid, connected.game.base)
                } else if deep_only {
                    game::scan_vehicles_deep(connected.pid, connected.game.base)
                } else {
                    game::scan_vehicles(connected.pid, connected.game.base)
                };
                let scan_ms = started.elapsed().as_millis();
                println!("vehicle scan ms: {scan_ms}");
                match result {
                    Ok(vehicles) => {
                        println!("vehicles found: {}", vehicles.len());
                        for v in &vehicles {
                            println!("vehicle {} at {:#x}:", v.name(), v.addr);
                            for (name, value) in &v.fields {
                                println!("  {name}: {value}");
                            }
                            println!("  {}: {:?}", v.gear_label(), v.gears);
                        }
                    }
                    Err(e) => eprintln!("vehicle scan failed: {e:#}"),
                }
            }
            if vehicle_write_test {
                match game::scan_vehicles_fast(connected.pid, connected.game.base) {
                    Ok(vehicles) => {
                        for v in &vehicles {
                            let mut ok = true;
                            if let Some((name, value)) = v.fields.first() {
                                if let Err(e) =
                                    game::write_vehicle_field(connected.pid, v.addr, name, *value)
                                {
                                    eprintln!(
                                        "vehicle write-test {} at {:#x} field {name} failed: {e:#}",
                                        v.name(),
                                        v.addr
                                    );
                                    ok = false;
                                }
                            }
                            if ok && !v.gears.is_empty() {
                                if let Err(e) =
                                    game::write_vehicle_gears(connected.pid, v.addr, &v.gears)
                                {
                                    eprintln!(
                                        "vehicle write-test {} at {:#x} vector failed: {e:#}",
                                        v.name(),
                                        v.addr
                                    );
                                    ok = false;
                                }
                            }
                            if ok {
                                match game::read_vehicle(connected.pid, v.addr) {
                                    Ok(after) => println!(
                                        "vehicle write-test {} at {:#x}: ok",
                                        after.name(),
                                        after.addr
                                    ),
                                    Err(e) => eprintln!(
                                        "vehicle write-test {} at {:#x} reread failed: {e:#}",
                                        v.name(),
                                        v.addr
                                    ),
                                }
                            }
                        }
                    }
                    Err(e) => eprintln!("vehicle write-test scan failed: {e:#}"),
                }
            }
            if vehicle_scale_test {
                match game::scan_vehicles_fast(connected.pid, connected.game.base) {
                    Ok(vehicles) => {
                        for v in &vehicles {
                            if v.name() != "Truck" {
                                continue;
                            }
                            let before_fields = v.fields.clone();
                            let before_gears = v.gears.clone();
                            let run: anyhow::Result<()> = (|| {
                                game::write_scaled_vehicle(connected.pid, v.addr, 2.0)?;
                                let scaled = game::read_vehicle(connected.pid, v.addr)?;
                                let max_speed = scaled
                                    .fields
                                    .iter()
                                    .find(|(name, _)| *name == "max_speed")
                                    .map(|(_, value)| *value);
                                game::write_scaled_vehicle(connected.pid, v.addr, 1.0)?;
                                let restored = game::read_vehicle(connected.pid, v.addr)?;
                                for (name, value) in &before_fields {
                                    let got = restored
                                        .fields
                                        .iter()
                                        .find(|(field, _)| *field == *name)
                                        .map(|(_, value)| *value);
                                    if let Some(got) = got {
                                        if (got - value).abs() > 0.01 * value.abs().max(1.0) {
                                            game::write_vehicle_field(
                                                connected.pid,
                                                v.addr,
                                                name,
                                                *value,
                                            )?;
                                        }
                                    }
                                }
                                if !before_gears.is_empty() {
                                    game::write_vehicle_gears(
                                        connected.pid,
                                        v.addr,
                                        &before_gears,
                                    )?;
                                }
                                println!(
                                    "vehicle scale-test {} at {:#x}: 2x max_speed={max_speed:?}, 1x restored",
                                    v.name(),
                                    v.addr
                                );
                                Ok(())
                            })();
                            if let Err(e) = run {
                                eprintln!("vehicle scale-test failed: {e:#}");
                            }
                            break;
                        }
                    }
                    Err(e) => eprintln!("vehicle scale-test scan failed: {e:#}"),
                }
            }
        }
        Err(e) => {
            eprintln!("diagnose failed: {e:#}");
            std::process::exit(1);
        }
    }
}
