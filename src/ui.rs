use crate::game::{self, Connected, GameState, VehicleInfo};
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length, Task};
use std::collections::HashMap;

const LABEL_W: f32 = 200.0;
const VALUE_W: f32 = 120.0;
const INPUT_W: f32 = 150.0;
const APPLY_W: f32 = 240.0;
const JUMP_G: f32 = 9.81;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Money,
    Player,
    Dynamite,
    Vehicles,
    Weather,
}

#[derive(Debug, Clone, Copy)]
pub enum MoneyOp {
    Set,
    Add,
    Subtract,
}

#[derive(Debug, Clone)]
pub enum Message {
    Connect,
    Connected(Result<Connected, String>),
    Refresh,
    Select(Section),
    Input(String, String),
    ApplyMoney(MoneyOp),
    ApplyCharges,
    ApplyBlast(String),
    ApplyWalk(String),
    ApplyJumpHeight,
    ApplyVehicleField(u64, String),
    ApplyVehicleGear(u64, usize),
    ScaleWalk(f32),
    ScaleDynamite(f32),
    ScaleVehicle(u64, f32),
    ScanVehicles,
    DeepScanVehicles,
    VehiclesScanned(Result<Vec<VehicleInfo>, String>),
    SelectWeatherSeason(u8),
    ResetWeatherDefaults,
    ApplyWeather,
    ReleaseWeather,
}

#[derive(Default)]
pub struct App {
    status: String,
    pid: Option<u32>,
    game: Option<GameState>,
    vehicles: Vec<VehicleInfo>,
    section: Section,
    inputs: HashMap<String, String>,
    busy: bool,
    weather_override: Option<game::WeatherOverride>,
    weather_season: u8,
}

impl App {
    pub fn theme(&self) -> iced::Theme {
        iced::Theme::Dark
    }

    fn input(&self, key: &str) -> &str {
        self.inputs.get(key).map(String::as_str).unwrap_or("")
    }

    fn load_inputs(&mut self) {
        if let Some(g) = &self.game {
            self.inputs
                .insert("money".into(), format!("{:.2}", g.money));
            self.inputs
                .insert("charges".into(), g.max_charges.to_string());
            for (name, value) in &g.blast {
                self.inputs.insert(format!("blast.{name}"), fmt_f32(*value));
            }
            for (name, value) in &g.walk {
                self.inputs.insert(format!("walk.{name}"), fmt_f32(*value));
            }
            let jump = g
                .walk
                .iter()
                .find(|(n, _)| *n == "walk_jump_speed")
                .map(|(_, v)| *v)
                .unwrap_or(0.0);
            self.inputs
                .insert("jump_height".into(), fmt_f32(jump * jump / (2.0 * JUMP_G)));
            if self.weather_override.is_none() {
                let weather = &g.weather;
                self.inputs
                    .insert("weather.temp".into(), fmt_f32(weather.temperature_c));
                self.inputs
                    .insert("weather.rain".into(), fmt_f32(weather.rain_mm_h));
                self.inputs
                    .insert("weather.snow".into(), fmt_f32(weather.snow_m_h));
                self.inputs
                    .insert("weather.wetness".into(), fmt_f32(weather.wetness));
                self.weather_season = weather.season.min(3);
            }
        }
        let vehicles = self.vehicles.clone();
        for v in &vehicles {
            for (name, value) in &v.fields {
                self.inputs
                    .insert(vehicle_key(v.addr, name), fmt_f32(*value));
            }
            for (i, gear) in v.gears.iter().enumerate() {
                self.inputs
                    .insert(vehicle_gear_key(v.addr, i), fmt_f32(*gear));
            }
        }
    }

    fn set_error(&mut self, error: impl std::fmt::Display) {
        self.status = format!("Error: {error:#}");
    }

    fn refresh_game(&mut self) {
        if let (Some(pid), Some(game)) = (self.pid, self.game.clone()) {
            match game::read_game(pid, game.base) {
                Ok(new_game) => {
                    self.game = Some(new_game);
                    self.load_inputs();
                    self.status = "Refreshed from game memory.".into();
                }
                Err(e) => self.set_error(e),
            }
        }
    }

    fn stop_weather(&mut self) {
        self.weather_override = None;
    }

    fn parse_key_f32(&self, key: &str) -> Option<f32> {
        self.inputs.get(key)?.trim().parse::<f32>().ok()
    }

    fn reload_vehicle(&mut self, addr: u64) {
        if let Some(pid) = self.pid {
            match game::read_vehicle(pid, addr) {
                Ok(info) => {
                    if let Some(slot) = self.vehicles.iter_mut().find(|v| v.addr == addr) {
                        let variants = slot.variants.clone();
                        *slot = info;
                        slot.variants = variants;
                    }
                    self.load_inputs();
                    self.status = format!("Updated vehicle {addr:#x}.");
                }
                Err(e) => self.set_error(e),
            }
        }
    }

    fn vehicle_variants(&self, addr: u64) -> Vec<u64> {
        self.vehicles
            .iter()
            .find(|v| v.addr == addr)
            .map(|v| v.variants.clone())
            .unwrap_or_else(|| vec![addr])
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Connect => {
                if self.busy {
                    return Task::none();
                }
                self.stop_weather();
                self.busy = true;
                self.status = "Scanning for Dirt Town...".into();
                Task::perform(
                    async { game::connect().map_err(|e| format!("{e:#}")) },
                    Message::Connected,
                )
            }
            Message::Connected(result) => {
                self.busy = false;
                match result {
                    Ok(connected) => {
                        self.stop_weather();
                        self.pid = Some(connected.pid);
                        self.status = format!(
                            "Connected to pid {} (game state {:#x}).",
                            connected.pid, connected.game.base
                        );
                        self.game = Some(connected.game);
                        self.vehicles.clear();
                        self.load_inputs();
                    }
                    Err(e) => self.set_error(e),
                }
                Task::none()
            }
            Message::Refresh => {
                self.refresh_game();
                Task::none()
            }
            Message::Select(section) => {
                self.section = section;
                Task::none()
            }
            Message::Input(key, value) => {
                self.inputs.insert(key, value);
                Task::none()
            }
            Message::ApplyMoney(op) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    let parsed = self
                        .inputs
                        .get("money")
                        .and_then(|s| s.trim().parse::<f64>().ok());
                    match parsed {
                        Some(amount) => {
                            let value = match op {
                                MoneyOp::Set => amount,
                                MoneyOp::Add => g.money + amount,
                                MoneyOp::Subtract => g.money - amount,
                            };
                            match game::write_f64(pid, g.base + game::CRED_OFF, value) {
                                Ok(()) => {
                                    self.refresh_game();
                                    self.status = format!("Money set to {value:.2}.");
                                }
                                Err(e) => self.set_error(e),
                            }
                        }
                        None => self.status = "Enter a valid money amount.".into(),
                    }
                }
                Task::none()
            }
            Message::ApplyCharges => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match self
                        .inputs
                        .get("charges")
                        .and_then(|s| s.trim().parse::<i32>().ok())
                    {
                        Some(value) => {
                            match game::write_i32(pid, g.base + game::MAX_CHARGES_OFF, value) {
                                Ok(()) => {
                                    self.refresh_game();
                                    self.status = format!("Max placed charges set to {value}.");
                                }
                                Err(e) => self.set_error(e),
                            }
                        }
                        None => self.status = "Enter a whole number for max charges.".into(),
                    }
                }
                Task::none()
            }
            Message::ApplyBlast(name) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    let key = format!("blast.{name}");
                    if let Some(value) = self.parse_key_f32(&key) {
                        match game::write_blast_field(pid, g.base, &name, value) {
                            Ok(()) => {
                                self.refresh_game();
                                self.status = format!("Explosion {name} set to {value}.");
                            }
                            Err(e) => self.set_error(e),
                        }
                    } else {
                        self.status = "Enter a valid number.".into();
                    }
                }
                Task::none()
            }
            Message::ApplyWalk(name) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    let key = format!("walk.{name}");
                    if let Some(value) = self.parse_key_f32(&key) {
                        match game::write_walk_field(pid, g.base, &name, value) {
                            Ok(()) => {
                                self.refresh_game();
                                self.status = format!("Player {name} set to {value}.");
                            }
                            Err(e) => self.set_error(e),
                        }
                    } else {
                        self.status = "Enter a valid number.".into();
                    }
                }
                Task::none()
            }
            Message::ApplyJumpHeight => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    if let Some(height) = self
                        .inputs
                        .get("jump_height")
                        .and_then(|s| s.trim().parse::<f32>().ok())
                    {
                        if height >= 0.0 {
                            let speed = (2.0 * JUMP_G * height).sqrt();
                            match game::write_walk_field(pid, g.base, "walk_jump_speed", speed) {
                                Ok(()) => {
                                    self.refresh_game();
                                    self.status = format!("Jump height set to {height} m.");
                                }
                                Err(e) => self.set_error(e),
                            }
                        } else {
                            self.status = "Jump height cannot be negative.".into();
                        }
                    } else {
                        self.status = "Enter a valid jump height in metres.".into();
                    }
                }
                Task::none()
            }
            Message::ApplyVehicleField(addr, name) => {
                if let Some(pid) = self.pid {
                    let key = vehicle_key(addr, &name);
                    if let Some(value) = self.parse_key_f32(&key) {
                        let variants = self.vehicle_variants(addr);
                        match game::write_vehicle_field_variants(pid, &variants, &name, value) {
                            Ok(()) => self.reload_vehicle(addr),
                            Err(e) => self.set_error(e),
                        }
                    } else {
                        self.status = "Enter a valid number.".into();
                    }
                }
                Task::none()
            }
            Message::ApplyVehicleGear(addr, index) => {
                if let Some(pid) = self.pid {
                    let key = vehicle_gear_key(addr, index);
                    if let Some(value) = self.parse_key_f32(&key) {
                        let variants = self.vehicle_variants(addr);
                        match game::write_vehicle_gear_variants(pid, &variants, index, value) {
                            Ok(()) => self.reload_vehicle(addr),
                            Err(e) => self.set_error(e),
                        }
                    } else {
                        self.status = "Enter a valid gear speed.".into();
                    }
                }
                Task::none()
            }
            Message::ScaleWalk(mult) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match game::write_scaled_walk(pid, g.base, mult) {
                        Ok(()) => {
                            self.refresh_game();
                            self.status = format!("Player movement set to {mult}x stock.");
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::ScaleDynamite(mult) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match game::write_scaled_dynamite(pid, g.base, mult) {
                        Ok(()) => {
                            self.refresh_game();
                            self.status = format!("Dynamite set to {mult}x stock.");
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::ScaleVehicle(addr, mult) => {
                if let Some(pid) = self.pid {
                    let variants = self.vehicle_variants(addr);
                    match game::write_scaled_vehicle_variants(pid, &variants, mult) {
                        Ok(()) => self.reload_vehicle(addr),
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::ScanVehicles => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    self.busy = true;
                    self.status = "Fast vehicle scan...".into();
                    return Task::perform(
                        async move {
                            game::scan_vehicles_fast(pid, g.base).map_err(|e| format!("{e:#}"))
                        },
                        Message::VehiclesScanned,
                    );
                }
                self.status = "Connect to the game first.".into();
                Task::none()
            }
            Message::DeepScanVehicles => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    self.busy = true;
                    self.status = "Deep vehicle scan (this can take a minute)...".into();
                    return Task::perform(
                        async move {
                            game::scan_vehicles_deep(pid, g.base).map_err(|e| format!("{e:#}"))
                        },
                        Message::VehiclesScanned,
                    );
                }
                self.status = "Connect to the game first.".into();
                Task::none()
            }
            Message::VehiclesScanned(result) => {
                self.busy = false;
                match result {
                    Ok(vehicles) => {
                        self.status = format!("Found {} vehicle config(s).", vehicles.len());
                        self.vehicles = vehicles;
                        self.load_inputs();
                    }
                    Err(e) => self.set_error(e),
                }
                Task::none()
            }
            Message::SelectWeatherSeason(season) => {
                self.weather_season = season.min(3);
                Task::none()
            }
            Message::ResetWeatherDefaults => {
                let defaults = game::SeasonDefaults::stock(self.weather_season);
                self.inputs
                    .insert("weather.temp".into(), fmt_f32(defaults.temperature_c));
                self.inputs
                    .insert("weather.rain".into(), fmt_f32(defaults.rain_mm_h));
                self.inputs
                    .insert("weather.snow".into(), fmt_f32(defaults.snow_m_h));
                self.inputs
                    .insert("weather.wetness".into(), fmt_f32(defaults.wetness));
                self.status =
                    "Loaded season defaults. Edit values, then press Apply and hold.".into();
                Task::none()
            }
            Message::ApplyWeather => {
                let Some(pid) = self.pid else {
                    self.status = "Connect to the game first.".into();
                    return Task::none();
                };
                let Some(g) = self.game.clone() else {
                    self.status = "Connect to the game first.".into();
                    return Task::none();
                };
                let parse = |key: &str| {
                    self.inputs
                        .get(key)
                        .and_then(|value| value.trim().parse::<f32>().ok())
                };
                let (Some(temperature), Some(rain), Some(snow), Some(wetness)) = (
                    parse("weather.temp"),
                    parse("weather.rain"),
                    parse("weather.snow"),
                    parse("weather.wetness"),
                ) else {
                    self.status =
                        "Enter valid numbers for temperature, rain, snow and wetness.".into();
                    return Task::none();
                };
                if !temperature.is_finite()
                    || !rain.is_finite()
                    || !snow.is_finite()
                    || !wetness.is_finite()
                {
                    self.status = "Weather values must be finite numbers.".into();
                    return Task::none();
                }
                if rain < 0.0 || snow < 0.0 || !(0.0..=1.0).contains(&wetness) {
                    self.status =
                        "Rain and snow cannot be negative, and wetness must be 0 to 1.".into();
                    return Task::none();
                }
                let target = game::WeatherTarget {
                    season: self.weather_season.min(3),
                    temperature_c: temperature,
                    rain_mm_h: rain,
                    snow_m_h: snow,
                    wetness,
                };
                self.weather_override = None;
                match game::WeatherOverride::start(pid, g.base, target) {
                    Ok(over) => {
                        self.weather_override = Some(over);
                        self.refresh_game();
                        self.status = "Weather override applied and held on the host.".into();
                    }
                    Err(e) => self.set_error(e),
                }
                Task::none()
            }
            Message::ReleaseWeather => {
                let was_active = self.weather_override.take().is_some();
                if was_active {
                    self.refresh_game();
                    self.status = "Weather override released. Original weather restored.".into();
                } else {
                    self.status = "No weather override active.".into();
                }
                Task::none()
            }
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let header = row![
            text("Dirt Town Trainer").size(26),
            horizontal_space(),
            text(&self.status).size(13),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let connect_button: Element<'_, Message> = if self.busy {
            button(text("Working...")).into()
        } else {
            button(text("Connect")).on_press(Message::Connect).into()
        };
        let refresh_button: Element<'_, Message> =
            button(text("Refresh")).on_press(Message::Refresh).into();
        let tabs = row![
            section_button("Money", Section::Money, self.section),
            section_button("Player", Section::Player, self.section),
            section_button("Dynamite", Section::Dynamite, self.section),
            section_button("Vehicles", Section::Vehicles, self.section),
            section_button("Weather", Section::Weather, self.section),
            horizontal_space(),
            connect_button,
            refresh_button,
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let content = match self.section {
            Section::Money => self.money_view(),
            Section::Player => self.player_view(),
            Section::Dynamite => self.dynamite_view(),
            Section::Vehicles => self.vehicles_view(),
            Section::Weather => self.weather_view(),
        };

        let body = column![header, tabs, scrollable(content).height(Length::Fill),]
            .spacing(14)
            .padding(18);

        container(body)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn money_view(&self) -> Element<'_, Message> {
        let Some(g) = &self.game else {
            return container(
                column![
                    text("Money").size(22),
                    text("Launch Dirt Town, load into a session, then press Connect.").size(12),
                ]
                .spacing(8),
            )
            .padding(12)
            .into();
        };
        let money_row = row![
            text("balance").width(Length::Fixed(LABEL_W)),
            text(format!("{:.2}", g.money)).width(Length::Fixed(VALUE_W)),
            text_input("Amount", self.input("money"))
                .on_input(|v| Message::Input("money".into(), v))
                .width(Length::Fixed(INPUT_W)),
            container(
                row![
                    button("Set").on_press(Message::ApplyMoney(MoneyOp::Set)),
                    button("Add").on_press(Message::ApplyMoney(MoneyOp::Add)),
                    button("Subtract").on_press(Message::ApplyMoney(MoneyOp::Subtract)),
                ]
                .spacing(4)
            )
            .width(Length::Fixed(APPLY_W)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let table = column![table_header(), money_row,].spacing(5);

        section(
            "Money",
            "Live account balance. Set uses the entered amount; Add and Subtract treat it as a delta.",
            None,
            table.into(),
        )
    }

    fn player_view(&self) -> Element<'_, Message> {
        let Some(g) = &self.game else {
            return text("Connect to the game first.").into();
        };
        let mut table = column![table_header()].spacing(5);
        for (name, value) in &g.walk {
            let name = *name;
            let key = format!("walk.{name}");
            table = table.push(field_row(
                pretty(name),
                &key,
                *value,
                self.input(&key),
                Message::ApplyWalk(name.to_string()),
            ));
        }
        let jump = g
            .walk
            .iter()
            .find(|(n, _)| *n == "walk_jump_speed")
            .map(|(_, v)| *v)
            .unwrap_or(0.0);
        table = table.push(
            row![
                text("jump height (m)").width(Length::Fixed(LABEL_W)),
                text(fmt_f32(jump * jump / (2.0 * JUMP_G))).width(Length::Fixed(VALUE_W)),
                text_input("", self.input("jump_height"))
                    .on_input(|v| Message::Input("jump_height".into(), v))
                    .width(Length::Fixed(INPUT_W)),
                container(
                    button("Apply")
                        .on_press(Message::ApplyJumpHeight)
                        .width(Length::Fixed(90.0))
                )
                .width(Length::Fixed(APPLY_W)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );

        let preset = presets(
            ["1x stock", "2x stock", "5x stock", "10x stock"],
            [
                Message::ScaleWalk(1.0),
                Message::ScaleWalk(2.0),
                Message::ScaleWalk(5.0),
                Message::ScaleWalk(10.0),
            ],
        );
        section(
            "Player / on foot",
            "Movement, jump and climbing. Presets scale stock performance; 1x restores stock.",
            Some(preset),
            table.into(),
        )
    }

    fn dynamite_view(&self) -> Element<'_, Message> {
        let Some(g) = &self.game else {
            return text("Connect to the game first.").into();
        };
        let charges_row = row![
            text("max placed charges").width(Length::Fixed(LABEL_W)),
            text(g.max_charges.to_string()).width(Length::Fixed(VALUE_W)),
            text_input("", self.input("charges"))
                .on_input(|v| Message::Input("charges".into(), v))
                .width(Length::Fixed(INPUT_W)),
            container(
                button("Apply")
                    .on_press(Message::ApplyCharges)
                    .width(Length::Fixed(90.0))
            )
            .width(Length::Fixed(APPLY_W)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut table = column![table_header(), charges_row].spacing(5);
        for (name, value) in &g.blast {
            let name = *name;
            let key = format!("blast.{name}");
            table = table.push(field_row(
                pretty(name),
                &key,
                *value,
                self.input(&key),
                Message::ApplyBlast(name.to_string()),
            ));
        }
        let preset = presets(
            ["1x stock", "2x stock", "5x stock", "10x stock"],
            [
                Message::ScaleDynamite(1.0),
                Message::ScaleDynamite(2.0),
                Message::ScaleDynamite(5.0),
                Message::ScaleDynamite(10.0),
            ],
        );
        section(
            "Dynamite / explosions",
            "Placed charges and blast behaviour. Presets scale stock values; 1x also restores the charge count.",
            Some(preset),
            table.into(),
        )
    }

    fn vehicles_view(&self) -> Element<'_, Message> {
        let mut col = column![
            text("Vehicles").size(22),
            text(
                "Every live machine config matching a mapped profile. Presets scale stock \
                 performance; 1x restores that class's stock values."
            )
            .size(12),
        ]
        .spacing(8);
        let fast: Element<'_, Message> = if self.busy {
            button(text("Scanning...")).into()
        } else {
            button(text("Fast scan"))
                .on_press(Message::ScanVehicles)
                .into()
        };
        let deep: Element<'_, Message> = if self.busy {
            button(text("Working...")).into()
        } else {
            button(text("Deep scan (slow)"))
                .on_press(Message::DeepScanVehicles)
                .into()
        };
        col = col.push(row![fast, deep].spacing(8));
        col = col.push(
            text("Fast scan follows live config pointers. Deep scan searches all writable memory.")
                .size(12),
        );
        col = col.push(
            text("Only machines currently loaded by the game are listed. Spawn a machine, then scan again.")
                .size(12),
        );
        if self.vehicles.is_empty() {
            col = col.push(text("No vehicle configs loaded yet."));
        }
        for v in &self.vehicles {
            let mut table = column![table_header()].spacing(5);
            for (name, value) in &v.fields {
                let name = *name;
                let key = vehicle_key(v.addr, name);
                table = table.push(field_row(
                    pretty(name),
                    &key,
                    *value,
                    self.input(&key),
                    Message::ApplyVehicleField(v.addr, name.to_string()),
                ));
            }
            for (i, value) in v.gears.iter().enumerate() {
                let key = vehicle_gear_key(v.addr, i);
                table = table.push(field_row(
                    format!("{} {}", v.gear_label(), i + 1),
                    &key,
                    *value,
                    self.input(&key),
                    Message::ApplyVehicleGear(v.addr, i),
                ));
            }
            let preset = presets(
                ["1x stock", "2x stock", "5x stock", "10x stock"],
                [
                    Message::ScaleVehicle(v.addr, 1.0),
                    Message::ScaleVehicle(v.addr, 2.0),
                    Message::ScaleVehicle(v.addr, 5.0),
                    Message::ScaleVehicle(v.addr, 10.0),
                ],
            );
            let mut details = Vec::new();
            if let Some(mass) = v.total_mass() {
                details.push(format!("{mass:.0} kg"));
            }
            if !v.gears.is_empty() {
                let label = v.gear_label();
                let label = if v.gears.len() == 1 {
                    label.to_string()
                } else {
                    format!("{label}s")
                };
                details.push(format!("{} {label}", v.gears.len()));
            }
            let details = if details.is_empty() {
                String::new()
            } else {
                format!(" ({})", details.join(", "))
            };
            let same_class: Vec<&VehicleInfo> = self
                .vehicles
                .iter()
                .filter(|other| other.name() == v.name())
                .collect();
            let display_name = if same_class.len() > 1 {
                let ordinal = same_class
                    .iter()
                    .position(|other| other.addr == v.addr)
                    .unwrap_or(0)
                    + 1;
                format!("{} #{ordinal}", v.name())
            } else {
                v.name().to_string()
            };
            let title = format!("{display_name} @ {:#x}{details}", v.addr);
            col = col.push(section(
                title,
                "Live machine profile. Every mapped value is editable individually below.",
                Some(preset),
                table.into(),
            ));
        }
        col.into()
    }

    fn weather_view(&self) -> Element<'_, Message> {
        let Some(g) = &self.game else {
            return container(
                column![
                    text("Weather").size(22),
                    text("Launch Dirt Town, load into a session, then press Connect.").size(12),
                ]
                .spacing(8),
            )
            .padding(12)
            .into();
        };
        let weather = &g.weather;
        let active = self.weather_override.is_some();
        let state = if active {
            "Override active: values are held continuously. Release restores the original weather."
        } else {
            "No override active. Inputs show the current host weather."
        };
        let release: Element<'_, Message> = if active {
            button(text("Release weather"))
                .on_press(Message::ReleaseWeather)
                .into()
        } else {
            button(text("Release weather")).into()
        };
        let row = |label: &'static str, key: &'static str, unit: &'static str| {
            row![
                text(label).width(Length::Fixed(LABEL_W)),
                text_input("", self.input(key))
                    .on_input(move |value| Message::Input(key.into(), value))
                    .width(Length::Fixed(INPUT_W)),
                text(unit).size(12),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        };
        let season_row = row![
            text("season").width(Length::Fixed(LABEL_W)),
            season_choice("Summer", 0, self.weather_season),
            season_choice("Fall", 1, self.weather_season),
            season_choice("Winter", 2, self.weather_season),
            season_choice("Spring", 3, self.weather_season),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let actions = row![
            button(text("Reset to season defaults")).on_press(Message::ResetWeatherDefaults),
            button(text("Apply and hold")).on_press(Message::ApplyWeather),
            release,
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let table = column![
            text(format!("Current season: {}", weather.season_name())).size(13),
            text(format!(
                "Current temperature: {:.1} C",
                weather.temperature_c
            ))
            .size(13),
            text(format!(
                "Current rain: {:.1} mm/h   snow: {:.2} m/h   wetness: {:.2}",
                weather.rain_mm_h, weather.snow_m_h, weather.wetness
            ))
            .size(13),
            text(format!(
                "Season rain rates (Summer / Fall / Winter / Spring): {:.1} / {:.1} / {:.1} / {:.1} mm/h",
                weather.season_rain[0],
                weather.season_rain[1],
                weather.season_rain[2],
                weather.season_rain[3]
            ))
            .size(13),
            text(state).size(12),
            season_row,
            row("temperature (C)", "weather.temp", "C"),
            row("rain", "weather.rain", "mm/h"),
            row("snow", "weather.snow", "m/h"),
            row("wetness", "weather.wetness", "0 to 1"),
            actions,
        ]
        .spacing(6);
        section(
            "Weather",
            "Host-only weather override. Apply and hold forces the selected season, temperature, rain, snow and wetness continuously. Release restores the original weather and season values. Snow works best at or below 0 C. Keep the trainer open while active.",
            None,
            table.into(),
        )
    }
}

fn section<'a>(
    title: impl Into<String>,
    subtitle: impl Into<String>,
    preset: Option<Element<'a, Message>>,
    table: Element<'a, Message>,
) -> Element<'a, Message> {
    let mut col = column![text(title.into()).size(22), text(subtitle.into()).size(12)].spacing(8);
    if let Some(preset) = preset {
        col = col.push(preset);
    }
    col = col.push(table);
    container(col).padding(12).width(Length::Fill).into()
}

fn presets(labels: [&'static str; 4], messages: [Message; 4]) -> Element<'static, Message> {
    let [l1, l2, l3, l4] = labels;
    let [m1, m2, m3, m4] = messages;
    row![
        text("Presets").size(13).width(Length::Fixed(LABEL_W)),
        button(l1).on_press(m1),
        button(l2).on_press(m2),
        button(l3).on_press(m3),
        button(l4).on_press(m4),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn season_choice(label: &str, season: u8, current: u8) -> Element<'_, Message> {
    let label = if season == current {
        format!("• {label}")
    } else {
        label.to_string()
    };
    button(text(label))
        .on_press(Message::SelectWeatherSeason(season))
        .into()
}

fn section_button(label: &str, section: Section, current: Section) -> Element<'_, Message> {
    let label = if section == current {
        format!("• {label}")
    } else {
        label.to_string()
    };
    button(text(label))
        .on_press(Message::Select(section))
        .into()
}

fn table_header() -> Element<'static, Message> {
    row![
        text("Stat").size(13).width(Length::Fixed(LABEL_W)),
        text("Current").size(13).width(Length::Fixed(VALUE_W)),
        text("New value").size(13).width(Length::Fixed(INPUT_W)),
        text("Apply").size(13).width(Length::Fixed(APPLY_W)),
    ]
    .spacing(8)
    .into()
}

fn field_row<'a>(
    label: String,
    key: &str,
    current: f32,
    input: &'a str,
    apply: Message,
) -> Element<'a, Message> {
    let key = key.to_string();
    row![
        text(label).width(Length::Fixed(LABEL_W)),
        text(fmt_f32(current)).width(Length::Fixed(VALUE_W)),
        text_input("", input)
            .on_input(move |v| Message::Input(key.clone(), v))
            .width(Length::Fixed(INPUT_W)),
        container(button("Apply").on_press(apply).width(Length::Fixed(90.0)))
            .width(Length::Fixed(APPLY_W)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn vehicle_key(addr: u64, name: &str) -> String {
    format!("veh.{addr:x}.{name}")
}

fn vehicle_gear_key(addr: u64, index: usize) -> String {
    format!("veh.{addr:x}.gear_{index}")
}

fn pretty(name: &str) -> String {
    match name {
        "walk_speed" => "walk speed".into(),
        "walk_acceleration" => "acceleration".into(),
        "walk_run" => "run".into(),
        "walk_sprint" => "sprint".into(),
        "walk_turn_rate_deg" => "turn rate (deg/s)".into(),
        "walk_turn_half_life_s" => "turn smoothing (s)".into(),
        "walk_face_motion_ms" => "face motion (ms)".into(),
        "walk_jump_speed" => "jump speed".into(),
        "climb_side_speed" => "climb speed".into(),
        "climb_down_share" => "climb down share".into(),
        "climb_side_blend_s" => "climb blend (s)".into(),
        "climb_steep_half_life_s" => "climb steep smoothing".into(),
        "climb_standoff_half_life_s" => "climb standoff smoothing".into(),
        "climb_cling_cone_deg" => "cling cone (deg)".into(),
        "climb_landing_back_m" => "climb landing back (m)".into(),
        "climb_landing_edge_m" => "climb landing edge (m)".into(),
        "capsule_height" => "capsule height".into(),
        "capsule_radius" => "capsule radius".into(),
        "capsule_depth" => "capsule depth".into(),
        "capsule_step_up" => "step up".into(),
        "capsule_pass_rock_m" => "pass rock (m)".into(),
        _ => name.replace('_', " "),
    }
}

fn fmt_f32(v: f32) -> String {
    if !v.is_finite() {
        return "?".into();
    }
    if v.fract() == 0.0 {
        return format!("{v:.1}");
    }
    let s = format!("{v:.4}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}
