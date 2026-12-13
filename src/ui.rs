use crate::game::{self, Connected, GameState, VehicleInfo};
use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length, Task};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    Money,
    Player,
    Dynamite,
    Vehicles,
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
    ApplyVehicleField(u64, String),
    ApplyVehicleGears(u64),
    ScanVehicles,
    VehiclesScanned(Result<Vec<VehicleInfo>, String>),
    StockBlast,
    ScaleBlast(f32),
    StockWalk,
    ScaleWalkSpeed(f32),
    StockVehicle(u64),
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
        }
        let vehicles = self.vehicles.clone();
        for v in &vehicles {
            for (name, value) in &v.fields {
                self.inputs
                    .insert(vehicle_key(v.addr, name), fmt_f32(*value));
            }
            self.inputs.insert(
                vehicle_gear_key(v.addr),
                v.gears
                    .iter()
                    .map(|g| fmt_f32(*g))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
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

    fn parse_key_f32(&self, key: &str) -> Option<f32> {
        self.inputs.get(key)?.trim().parse::<f32>().ok()
    }

    fn apply_vehicle_reload(&mut self, addr: u64) {
        if let Some(pid) = self.pid {
            match game::read_vehicle(pid, addr) {
                Ok(info) => {
                    if let Some(slot) = self.vehicles.iter_mut().find(|v| v.addr == addr) {
                        *slot = info;
                    }
                    self.load_inputs();
                    self.status = format!("Applied at vehicle {addr:#x}.");
                }
                Err(e) => self.set_error(e),
            }
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Connect => {
                if self.busy {
                    return Task::none();
                }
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
            Message::ApplyVehicleField(addr, name) => {
                if let Some(pid) = self.pid {
                    let key = vehicle_key(addr, &name);
                    if let Some(value) = self.parse_key_f32(&key) {
                        match game::write_vehicle_field(pid, addr, &name, value) {
                            Ok(()) => self.apply_vehicle_reload(addr),
                            Err(e) => self.set_error(e),
                        }
                    } else {
                        self.status = "Enter a valid number.".into();
                    }
                }
                Task::none()
            }
            Message::ApplyVehicleGears(addr) => {
                if let Some(pid) = self.pid {
                    let key = vehicle_gear_key(addr);
                    let parsed: Option<Vec<f32>> = self
                        .inputs
                        .get(&key)
                        .map(|s| {
                            s.split(',')
                                .map(|part| part.trim().parse::<f32>())
                                .collect::<Result<Vec<_>, _>>()
                                .ok()
                        })
                        .flatten();
                    match parsed {
                        Some(values) if !values.is_empty() => {
                            match game::write_vehicle_gears(pid, addr, &values) {
                                Ok(()) => self.apply_vehicle_reload(addr),
                                Err(e) => self.set_error(e),
                            }
                        }
                        _ => self.status = "Enter comma-separated gear speeds.".into(),
                    }
                }
                Task::none()
            }
            Message::ScanVehicles => {
                if let Some(pid) = self.pid {
                    self.busy = true;
                    self.status = "Scanning for vehicle configs (this takes a bit)...".into();
                    return Task::perform(
                        async move { game::scan_vehicles(pid).map_err(|e| format!("{e:#}")) },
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
            Message::StockBlast => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match game::write_stock_blast(pid, g.base, 1.0) {
                        Ok(()) => {
                            self.refresh_game();
                            self.status = "Explosion stats restored to stock.".into();
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::ScaleBlast(mult) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match game::write_stock_blast(pid, g.base, mult) {
                        Ok(()) => {
                            self.refresh_game();
                            self.status = format!("Explosion stats set to {mult}x stock.");
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::StockWalk => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    match game::write_stock_walk(pid, g.base, 1.0) {
                        Ok(()) => {
                            self.refresh_game();
                            self.status = "Player movement restored to stock.".into();
                        }
                        Err(e) => self.set_error(e),
                    }
                }
                Task::none()
            }
            Message::ScaleWalkSpeed(mult) => {
                if let (Some(pid), Some(g)) = (self.pid, self.game.clone()) {
                    if let Some(stock) = game::stock_value(game::STOCK_WALK, "walk_speed") {
                        match game::write_walk_field(pid, g.base, "walk_speed", stock * mult) {
                            Ok(()) => {
                                self.refresh_game();
                                self.status = format!("Walk speed set to {mult}x stock.");
                            }
                            Err(e) => self.set_error(e),
                        }
                    }
                }
                Task::none()
            }
            Message::StockVehicle(addr) => {
                if let Some(pid) = self.pid {
                    match game::write_stock_vehicle(pid, addr) {
                        Ok(()) => self.apply_vehicle_reload(addr),
                        Err(e) => self.set_error(e),
                    }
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
        let mut col = column![text("Money").size(22)].spacing(10);
        if let Some(g) = &self.game {
            col = col.push(text(format!("Balance: {:.2}", g.money)).size(18));
            col = col.push(text(format!("Game state: {:#x}   tick: {}", g.base, g.tick)).size(12));
            col = col.push(
                row![
                    text_input("Amount", self.input("money"))
                        .on_input(|v| Message::Input("money".into(), v))
                        .width(Length::Fixed(180.0)),
                    button("Set").on_press(Message::ApplyMoney(MoneyOp::Set)),
                    button("Add").on_press(Message::ApplyMoney(MoneyOp::Add)),
                    button("Subtract").on_press(Message::ApplyMoney(MoneyOp::Subtract)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            col = col.push(
                text("The game stores the balance as a double; adding works on the live value.")
                    .size(12),
            );
        } else {
            col = col.push(text(
                "Launch Dirt Town, load into a session, then press Connect.",
            ));
        }
        col.into()
    }

    fn player_view(&self) -> Element<'_, Message> {
        let mut col = column![text("Player / On Foot").size(22)].spacing(6);
        if let Some(g) = &self.game {
            col = col.push(
                text(format!(
                    "Avatar config: {:#x}   walk speed {:.2} m/s",
                    g.base + game::AVATAR_OFF,
                    g.walk
                        .iter()
                        .find(|(n, _)| *n == "walk_speed")
                        .map(|(_, v)| *v)
                        .unwrap_or(0.0)
                ))
                .size(12),
            );
            col = col.push(table_header());
            for (name, value) in &g.walk {
                let name = *name;
                let key = format!("walk.{name}");
                col = col.push(field_row(
                    name,
                    &key,
                    *value,
                    self.input(&key),
                    Message::ApplyWalk(name.to_string()),
                ));
            }
            col = col.push(
                row![
                    button("Stock movement").on_press(Message::StockWalk),
                    button("10x walk speed").on_press(Message::ScaleWalkSpeed(10.0)),
                ]
                .spacing(8),
            );
        } else {
            col = col.push(text("Connect to the game first."));
        }
        col.into()
    }

    fn dynamite_view(&self) -> Element<'_, Message> {
        let mut col = column![text("Dynamite / Explosions").size(22)].spacing(6);
        if let Some(g) = &self.game {
            col = col.push(
                row![
                    text("max placed charges").width(Length::Fixed(180.0)),
                    text(g.max_charges.to_string()).width(Length::Fixed(100.0)),
                    text_input("100", self.input("charges"))
                        .on_input(|v| Message::Input("charges".into(), v))
                        .width(Length::Fixed(140.0)),
                    button("Apply")
                        .on_press(Message::ApplyCharges)
                        .width(Length::Fixed(70.0)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            col = col.push(table_header());
            for (name, value) in &g.blast {
                let name = *name;
                let key = format!("blast.{name}");
                col = col.push(field_row(
                    name,
                    &key,
                    *value,
                    self.input(&key),
                    Message::ApplyBlast(name.to_string()),
                ));
            }
            col = col.push(
                row![
                    button("Stock").on_press(Message::StockBlast),
                    button("2x").on_press(Message::ScaleBlast(2.0)),
                    button("10x").on_press(Message::ScaleBlast(10.0)),
                ]
                .spacing(8),
            );
        } else {
            col = col.push(text("Connect to the game first."));
        }
        col.into()
    }

    fn vehicles_view(&self) -> Element<'_, Message> {
        let mut col = column![text("Vehicles").size(22)].spacing(8);
        col = col.push(
            text(
                "Scans writable memory for the mapped vehicle config layout (dirtbike). \
                 Every matching config gets its own editable card.",
            )
            .size(12),
        );
        let scan = if self.busy {
            button(text("Scanning..."))
        } else {
            button(text("Scan vehicle configs")).on_press(Message::ScanVehicles)
        };
        col = col.push(scan);
        if self.vehicles.is_empty() {
            col = col.push(text("No vehicle configs loaded yet."));
        }
        for v in &self.vehicles {
            let mut card =
                column![text(format!("Vehicle config @ {:#x}", v.addr)).size(18),].spacing(5);
            card = card.push(table_header());
            for (name, value) in &v.fields {
                let name = *name;
                let key = vehicle_key(v.addr, name);
                card = card.push(field_row(
                    name,
                    &key,
                    *value,
                    self.input(&key),
                    Message::ApplyVehicleField(v.addr, name.to_string()),
                ));
            }
            let gear_key = vehicle_gear_key(v.addr);
            card = card.push(
                row![
                    text("gear speeds").width(Length::Fixed(180.0)),
                    text_input("11, 15, 19.5, ...", self.input(&gear_key))
                        .on_input({
                            let key = gear_key.clone();
                            move |v| Message::Input(key.clone(), v)
                        })
                        .width(Length::Fixed(360.0)),
                    button("Apply gears").on_press(Message::ApplyVehicleGears(v.addr)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
            card = card
                .push(button("Reset to dirtbike stock").on_press(Message::StockVehicle(v.addr)));
            col = col.push(container(card).padding(12).width(Length::Fill));
        }
        col.into()
    }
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
        text("Stat").size(13).width(Length::Fixed(180.0)),
        text("Current").size(13).width(Length::Fixed(100.0)),
        text("New value").size(13).width(Length::Fixed(140.0)),
        text("Apply").size(13).width(Length::Fixed(70.0)),
    ]
    .spacing(8)
    .into()
}

fn field_row<'a>(
    label: &'a str,
    key: &str,
    current: f32,
    input: &'a str,
    apply: Message,
) -> Element<'a, Message> {
    let key = key.to_string();
    row![
        text(label).width(Length::Fixed(180.0)),
        text(fmt_f32(current)).width(Length::Fixed(100.0)),
        text_input("", input)
            .on_input(move |v| Message::Input(key.clone(), v))
            .width(Length::Fixed(140.0)),
        button("Apply").on_press(apply).width(Length::Fixed(70.0)),
    ]
    .spacing(8)
    .align_y(Alignment::Center)
    .into()
}

fn vehicle_key(addr: u64, name: &str) -> String {
    format!("veh.{addr:x}.{name}")
}

fn vehicle_gear_key(addr: u64) -> String {
    format!("veh.{addr:x}.gears")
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
