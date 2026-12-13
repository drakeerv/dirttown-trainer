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
    let mut money: Option<f64> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--money" {
            money = it.next().and_then(|v| v.parse::<f64>().ok());
        }
    }

    println!("=== diagnostics ===");
    for line in game::debug_info() {
        println!("{line}");
    }
    println!("===================");

    let started = std::time::Instant::now();
    let result = match money {
        Some(expected) => game::connect_by_money(expected),
        None => game::connect(),
    };
    let connect_ms = started.elapsed().as_millis();
    match result {
        Ok(connected) => {
            println!("connect ms: {connect_ms}");
            println!("pid: {}", connected.pid);
            println!("game state: {:#x}", connected.game.base);
            println!("money: {:.2}", connected.game.money);
            println!("tick: {}", connected.game.tick);
            println!("max charges: {}", connected.game.max_charges);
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
                    game::scan_vehicles_deep(connected.pid)
                } else {
                    game::scan_vehicles(connected.pid, connected.game.base)
                };
                let scan_ms = started.elapsed().as_millis();
                println!("vehicle scan ms: {scan_ms}");
                match result {
                    Ok(vehicles) => {
                        println!("vehicles found: {}", vehicles.len());
                        for v in &vehicles {
                            println!("vehicle at {:#x}:", v.addr);
                            for (name, value) in &v.fields {
                                println!("  {name}: {value}");
                            }
                            println!("  gears: {:?}", v.gears);
                        }
                    }
                    Err(e) => eprintln!("vehicle scan failed: {e:#}"),
                }
            }
        }
        Err(e) => {
            eprintln!("diagnose failed: {e:#}");
            std::process::exit(1);
        }
    }
}
