#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod game;
mod memory;
mod ui;

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--diagnose") {
        return diagnose(args.iter().any(|a| a == "--vehicles"));
    }
    iced::application("Dirt Town Trainer", ui::App::update, ui::App::view)
        .theme(ui::App::theme)
        .window_size(iced::Size::new(1040.0, 740.0))
        .run()
}

fn diagnose(scan_vehicles: bool) -> iced::Result {
    for line in game::debug_info() {
        println!("{line}");
    }
    match game::connect() {
        Ok(connected) => {
            println!("pid: {}", connected.pid);
            println!("game state: {:#x}", connected.game.base);
            println!("money: {:.2}", connected.game.money);
            println!("tick: {}", connected.game.tick);
            println!("max charges: {}", connected.game.max_charges);
            for (name, value) in &connected.game.blast {
                println!("blast {name}: {value}");
            }
            for (name, value) in &connected.game.walk {
                println!("walk {name}: {value}");
            }
            if scan_vehicles {
                match game::scan_vehicles(connected.pid, connected.game.base) {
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
    Ok(())
}
