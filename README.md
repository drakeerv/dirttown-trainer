# Dirt Town Trainer

A small cross-platform memory trainer for **Dirt Town** (Steam App `5275590`), built with [iced](https://iced.rs/).

Works with the game running natively on Windows, or under Proton on Linux.

## Features

- **Money** : set, add to, or subtract from the live account balance.
- **Player / on foot** : walk speed, acceleration, run, sprint, turn rate, jump speed, capsule size, step-up.
- **Dynamite / explosions** : max simultaneously placed charges plus every `[blast]` stat: radius, throw speed, crater radius/depth/budget, launch/release speeds, spray, soil disturbance, etc.
- **Weather** : host-only weather override. Pick a season and set temperature, rain, snow and wetness, then **Apply and hold** to force those values continuously. **Reset to season defaults** fills the inputs with that season's stock values so you can change just one field, such as rain, while keeping the rest. This can start rain, hold constant rain, make it snow, set temperature, or change the season. **Release weather** or closing the trainer restores the original current weather and seasonal values. Snow accumulation works best at or below 0 C. Keep the trainer open while active.
- **Vehicles** : scans for live machine configs and exposes every mapped stat individually per class.
  Mapped classes: **dirtbike**, **dozer**, **large loader**, **hauler**, **compactor**, **truck** and **excavator**.
  Each class lists its own values, including body mass, track or wheelbase, rimpull or engine torque,
  power, top speed, steering, blade, bucket, drum and bed figures, plus gear speeds or drive ranges.
  Only machines currently loaded by the game are listed, so spawn a machine before scanning. Both fast
  scan and deep scan identify the class, so the trainer shows names such as Dozer or Truck instead of a
  bare address. One canonical config is shown per class; duplicate attachment or bucket copies that
  share the same body fields are filtered out of the list, and edits to a class are applied to all of
  its loaded variants so excavator attachments such as bucket, breaker and claw stay consistent.
  Modified values are accepted by the validator, so a config does not disappear from the trainer
  after you apply an extreme stat.

Every stat has its own input and **Apply** button, so nothing is changed unless you ask for it. Preset
buttons (`1x stock`, `2x stock`, `5x stock`, `10x stock`) exist where they make sense.

## Download

Grab the latest `dirttown-trainer-linux-x86_64` or `dirttown-trainer-windows-x86_64.exe` from the
[Releases](https://github.com/drakeerv/dirttown-trainer/releases) page. Every push to `main` builds both and publishes a new release.

## Usage

1. Launch Dirt Town and load into a running session (not the main menu).
2. Start the trainer.
3. Press **Connect**. The trainer finds the `dirttown.exe` process, reads the newest game log to learn the
   current simulation tick, locates the live game-state object and reads the current values.
4. Pick a tab, edit a stat, press **Apply**. **Refresh** re-reads everything from memory.

On Linux the game must be running under the same user as the trainer. On Windows, if `OpenProcess` fails,
run the trainer as administrator.

### Windows troubleshooting

If **Connect** cannot find the running game:

1. Start Dirt Town and load into a session, not the main menu.
2. Run `dirttown-trainer-diag-windows-x86_64.exe` from PowerShell. It prints the matching processes,
   every data directory it checked, the newest log tick and the last `owned.toml` balance. Share that output
   in a GitHub issue if it still fails.
3. Try running the trainer without administrator rights first when Steam and the game run as the same user.

### Notes

- The trainer reads/writes the live process only; it does not edit save files.
- Offsets target the current Dirt Town 0.2.0 build. If Steam updates the game and Connect fails, check the
  build hash at the top of the newest `run.*.log`; the game-state layout can move between builds.
- **Fast scan** follows the live machine registry pointer table in the game-state heap. It finds the
  current config even after the config address moves, and it works for configs you have already
  modified (for example a 100000 gear). It normally takes a second or two.
- **Deep scan** is the fallback. It searches writable memory for the mapped layout signature and can
  take around 20 seconds. If a vehicle class has not been spawned or loaded yet, neither scan can find it.
- The game state address changes on every game launch; the trainer relocates it automatically.
- Some systems restrict `/proc/<pid>/mem`; the trainer needs the usual ptrace/proc-mem access that a
  same-user process normally has.

## Build

```bash
cargo build --release
```

Linux build dependencies (Debian/Ubuntu):

```bash
sudo apt-get install -y libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libvulkan-dev libudev-dev libfontconfig1-dev \
  libxcb1-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libgl1-mesa-dev \
  libegl1-mesa-dev pkg-config
```

Windows: a normal Rust toolchain is enough.

## How it works

The app locates the game state by scanning writable process memory for the current simulation tick
(read from the newest `run.*.log` in the game's AppData folder) and validating the surrounding state
(account doubles, entity vector and readable entity names). All addresses are offsets into that object.
Nothing is hard-coded to one launch.

## Disclaimer

For private, single-player use with your own game. Modifying another process's memory can crash the
game; back up saves and use at your own risk. Not affiliated with the Dirt Town developers.

## License

MIT
