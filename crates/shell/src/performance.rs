//! The performance pane of the dashboard: four gauges for processor, graphics and memory,
//! and the list of what runs, with a way to close or kill each.

use std::collections::HashMap;
use std::time::Instant;

use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use iced::widget::{Column, button, column, container, row, scrollable, space, text};
use iced::{Alignment, Background, Border, Color, Fill, Padding};
use tau_ui::gauge::{Level, gauge};
use tau_ui::widget::{app_tile, field, icon};
use tau_ui::{Element, Look, font, radius, size, style};

use crate::stats::{self, Stats, Ticks, gigabytes};
use crate::tasks::{self, Process, Task, Window};

/// How long a row stays armed for the second click that kills, in milliseconds.
pub const ARMED_FOR: u64 = 3000;
/// How many background rows show while nothing is searched, and how many matches.
const BACKGROUND: usize = 20;
const MATCHES: usize = 40;

/// One reading, as the thread that reads sends it.
#[derive(Clone, Debug)]
pub struct Sample {
    pub stats: Stats,
    /// Every other reading has the processes and windows too.
    pub running: Option<(Vec<Process>, Vec<Window>)>,
}

/// Reads the machine once a second for as long as it is listened to.
pub fn samples() -> impl Stream<Item = Sample> {
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        // the processes of whoever runs the desktop
        let uid = std::env::var("XDG_RUNTIME_DIR")
            .ok()
            .and_then(|dir| dir.rsplit('/').next()?.parse().ok())
            .unwrap_or(1000);
        let mut ticks = Ticks::default();
        for round in 0u64.. {
            let (stats, now) = stats::read(ticks);
            ticks = now;
            let running = (round % 2 == 0).then(|| {
                let windows = tau_hypr::Instance::from_env()
                    .and_then(|hyprland| hyprland.clients())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|client| client.pid > 0)
                    .map(|client| Window {
                        address: client.address,
                        pid: client.pid as u32,
                        class: client.class,
                        title: client.title,
                    })
                    .collect();
                (tasks::processes_in(std::path::Path::new("/proc"), uid), windows)
            });
            if to.unbounded_send(Sample { stats, running }).is_err() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
    from
}

#[derive(Clone, Debug)]
pub enum Message {
    Sample(Sample),
    /// The list of programs with a window, or of what works in the background.
    Windowed(bool),
    Query(String),
    /// Ask a window to close.
    Close(String),
    /// The red button: the first click arms, the second kills.
    Kill(u32),
    /// An armed row's time is over, if it is still that arming.
    Lapsed(u64),
}

/// What whoever holds the pane does after it was told something.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    /// Come back with [`Message::Lapsed`] of that number after [`ARMED_FOR`].
    Wait(u64),
    /// Ask the window at that address to close.
    Close(String),
    /// End these processes for good.
    Kill(Vec<u32>),
}

pub struct Performance {
    stats: Stats,
    /// The first reading has nothing to compare the processor's time with.
    read: bool,
    processes: Vec<Process>,
    tasks: Vec<Task>,
    /// Each process's time at the last reading, and when that was.
    before: HashMap<u32, u64>,
    at: Instant,
    windowed: bool,
    query: String,
    /// The row whose next click kills, and a count of the armings.
    armed: Option<u32>,
    arming: u64,
}

impl Default for Performance {
    fn default() -> Performance {
        Performance {
            stats: Stats::default(),
            read: false,
            processes: Vec::new(),
            tasks: Vec::new(),
            before: HashMap::new(),
            at: Instant::now(),
            windowed: true,
            query: String::new(),
            armed: None,
            arming: 0,
        }
    }
}

impl Performance {
    /// With made-up readings, for pictures and tests.
    pub fn made_up(stats: Stats, tasks: Vec<Task>) -> Performance {
        Performance {
            stats,
            read: true,
            tasks,
            ..Performance::default()
        }
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Sample(sample) => {
                self.stats = sample.stats;
                if !self.read {
                    // nothing to compare with yet: not busy at all is nearer the truth
                    self.stats.cpu = 0.0;
                    self.read = true;
                }
                if let Some((processes, windows)) = sample.running {
                    let seconds = self.at.elapsed().as_secs_f32();
                    self.tasks = tasks::list(&processes, &windows, &self.before, seconds);
                    self.before = processes
                        .iter()
                        .map(|process| (process.pid, process.ticks))
                        .collect();
                    self.at = Instant::now();
                    self.processes = processes;
                }
            }
            Message::Windowed(windowed) => self.windowed = windowed,
            Message::Query(query) => self.query = query,
            Message::Close(address) => return Action::Close(address),
            Message::Kill(pid) => {
                if self.armed == Some(pid) {
                    self.armed = None;
                    self.arming += 1;
                    self.tasks.retain(|task| task.pid != pid);
                    return Action::Kill(tasks::tree(&self.processes, pid));
                }
                self.armed = Some(pid);
                self.arming += 1;
                return Action::Wait(self.arming);
            }
            Message::Lapsed(arming) => {
                if arming == self.arming {
                    self.armed = None;
                }
            }
        }
        Action::None
    }

    /// The rows that show: of the picked kind, matching what is searched.
    fn shown(&self) -> Vec<&Task> {
        let query = self.query.trim().to_lowercase();
        let rows = self
            .tasks
            .iter()
            .filter(|task| task.window.is_some() == self.windowed)
            .filter(|task| {
                query.is_empty()
                    || task.name.to_lowercase().contains(&query)
                    || task.detail.to_lowercase().contains(&query)
                    || task.pid.to_string() == query
            });
        match (self.windowed, query.is_empty()) {
            (true, _) => rows.collect(),
            (false, true) => rows.take(BACKGROUND).collect(),
            (false, false) => rows.take(MATCHES).collect(),
        }
    }

    fn count(&self, windowed: bool) -> usize {
        self.tasks
            .iter()
            .filter(|task| task.window.is_some() == windowed)
            .count()
    }

    pub fn view(&self) -> Element<'_, Message> {
        let stats = &self.stats;
        let gauge_card = |value: f32, level: Level, number: String, label: String, detail: String| {
            container(
                column![
                    gauge(
                        value,
                        110.0,
                        level,
                        text(number).size(size::LARGE).font(font::semibold())
                    ),
                    text(label).size(size::SMALL).style(style::text::dim),
                    text(detail).size(size::TINY).style(|look: &Look| text::Style {
                        color: Some(Color { a: 0.7, ..look.dim }),
                    }),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .padding(16)
            .center_x(Fill)
            .style(style::container::card)
        };
        let percent = |value: f32| format!("{}%", (value * 100.0).round() as u32);
        let degrees = |value: Option<f32>| {
            value.map_or("–".to_string(), |value| format!("{}°", value.round() as i32))
        };
        let (used, total) = stats.memory;
        let memory = if total > 0 {
            used as f32 / total as f32
        } else {
            0.0
        };
        let gpu = stats.gpu.unwrap_or(0.0);
        let gpu_heat = stats.gpu_temperature.map_or(0.0, |degrees| degrees / 100.0);
        let gauges = row![
            gauge_card(
                stats.cpu,
                Level::of(stats.cpu, 0.85, 0.95),
                percent(stats.cpu),
                "CPU".to_string(),
                degrees(stats.cpu_temperature),
            ),
            gauge_card(
                gpu,
                Level::of(gpu, 0.85, 0.95),
                stats.gpu.map_or("–".to_string(), percent),
                "GPU".to_string(),
                stats.gpu_memory.map_or(String::new(), |(used, total)| {
                    format!("VRAM {} of {} GB", gigabytes(used), gigabytes(total))
                }),
            ),
            gauge_card(
                memory,
                Level::of(memory, 0.85, 0.95),
                percent(memory),
                format!("RAM · {} of {} GB", gigabytes(used), gigabytes(total)),
                String::new(),
            ),
            gauge_card(
                gpu_heat,
                Level::of(gpu_heat, 0.80, 0.90),
                degrees(stats.gpu_temperature),
                "GPU temp".to_string(),
                String::new(),
            ),
        ]
        .spacing(12);

        let shown = self.shown();
        let searching = !self.query.trim().is_empty();
        let kinds = [
            (true, "", format!("With a window · {}", self.count(true))),
            (false, "", format!("Background · {}", self.count(false))),
        ];
        let kinds: Vec<(bool, &str, &str)> = kinds
            .iter()
            .map(|(key, name, label)| (*key, *name, label.as_str()))
            .collect();
        let search = container(
            row![
                icon("search").size(18).style(style::text::dim),
                field("Search apps", &self.query)
                    .padding(0)
                    .size(size::SMALL)
                    .style(|look: &Look, status| {
                        let mut field = style::text_input::field(look, status);
                        field.background = Background::Color(Color::TRANSPARENT);
                        field
                    })
                    .on_input(Message::Query),
            ]
            .push(searching.then(|| {
                text(shown.len().to_string())
                    .size(size::TINY)
                    .style(style::text::dim)
            }))
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .center_y(40)
        .width(240)
        .padding(Padding::ZERO.left(14).right(14))
        .style(style::container::pill);
        let tools = row![
            // the labels live as long as this call: the row is built from copies
            owned_tabs(&kinds, self.windowed),
            search,
            container(
                text("the cross asks an app to quit · red kills it, on the second click")
                    .size(size::TINY)
                    .style(style::text::dim)
                    .wrapping(text::Wrapping::None),
            )
            .align_right(Fill)
            .clip(true),
        ]
        .spacing(12)
        .align_y(Alignment::Center);

        let heads = row![
            space().width(30),
            text("app").size(size::TINY).style(style::text::dim).width(Fill),
            container(text("CPU").size(size::TINY).style(style::text::dim)).align_right(80),
            container(text("memory").size(size::TINY).style(style::text::dim)).align_right(90),
            space().width(82),
        ]
        .spacing(10)
        .padding(Padding::ZERO.left(10).right(6));

        let list: Element<'_, Message> = if shown.is_empty() {
            let says = if !self.read {
                "Reading /proc …".to_string()
            } else if searching {
                format!("Nothing matches “{}”", self.query.trim())
            } else if self.windowed {
                "No windows open".to_string()
            } else {
                "Nothing in the background".to_string()
            };
            container(text(says).size(size::SMALL).style(style::text::dim))
                .center(Fill)
                .into()
        } else {
            let rows = shown.into_iter().map(|task| self.row(task));
            scrollable(Column::with_children(rows).spacing(4))
                .height(Fill)
                .into()
        };
        column![
            gauges,
            container(tools).padding(Padding::ZERO.top(4)),
            heads,
            container(list).height(LIST),
        ]
        .spacing(12)
        .into()
    }

    fn row<'a>(&'a self, task: &'a Task) -> Element<'a, Message> {
        let armed = self.armed == Some(task.pid);
        let small = |name: &'static str| container(icon(name).size(18)).center(Fill);
        let mut close = button(small("close"))
            .padding(0)
            .width(36)
            .height(36)
            .style(style::button::icon(false));
        if let Some(address) = &task.window {
            close = close.on_press(Message::Close(address.clone()));
        }
        let kill = button(
            small(if armed { "priority_high" } else { "dangerous" }).style(|look: &Look| container::Style {
                text_color: Some(look.error),
                ..container::Style::default()
            }),
        )
        .padding(0)
        .width(36)
        .height(36)
        .style(style::button::icon(armed))
        .on_press(Message::Kill(task.pid));
        let cpu = task.cpu;
        container(
            row![
                app_tile(&task.name, 30.0),
                column![
                    container(text(&task.name).size(14).wrapping(text::Wrapping::None))
                        .height(18)
                        .clip(true),
                    container(
                        text(&task.detail)
                            .size(size::TINY)
                            .style(style::text::dim)
                            .wrapping(text::Wrapping::None)
                    )
                    .height(16)
                    .clip(true),
                ]
                .width(Fill),
                container(
                    text(format!("{cpu:.1} %"))
                        .size(size::SMALL)
                        .style(move |look: &Look| {
                            text::Style {
                                color: Some(if cpu >= 50.0 { look.warn } else { look.dim }),
                            }
                        })
                )
                .align_right(80),
                container(
                    text(tasks::size(task.memory))
                        .size(size::SMALL)
                        .style(style::text::dim)
                )
                .align_right(90),
                row![close, kill].spacing(2).width(82),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding(Padding::new(7.0).left(10).right(6))
        .style(move |look: &Look| container::Style {
            background: Some(Background::Color(if armed {
                Color {
                    a: 0.6,
                    ..look.error_container
                }
            } else {
                look.container
            })),
            text_color: Some(look.text),
            border: Border {
                radius: radius::NORMAL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
    }
}

/// How tall the list is: it scrolls beyond that.
const LIST: f32 = 330.0;

/// The pane's height, for the drawer around it.
pub const HEIGHT: f32 = 198.0 + 12.0 + 44.0 + 12.0 + 16.0 + 12.0 + LIST;

/// The two kinds of rows as a segmented choice.
fn owned_tabs<'a>(kinds: &[(bool, &str, &str)], current: bool) -> Element<'a, Message> {
    let entries = kinds.iter().map(|(key, _, label)| {
        button(container(text(label.to_string()).size(size::SMALL)).center_y(Fill))
            .height(28)
            .padding([0, 12])
            .style(style::button::tab(*key == current))
            .on_press(Message::Windowed(*key))
            .into()
    });
    container(iced::widget::Row::with_children(entries))
        .padding(3)
        .style(style::container::chip)
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(pid: u32, name: &str, window: bool) -> Task {
        Task {
            pid,
            name: name.to_string(),
            detail: format!("pid {pid}"),
            cpu: 1.0,
            memory: 1024,
            window: window.then(|| format!("0x{pid}")),
        }
    }

    #[test]
    fn killing_takes_two_clicks_in_time() {
        let mut pane = Performance::made_up(Stats::default(), vec![task(7, "game", true)]);
        pane.processes = vec![Process {
            pid: 7,
            parent: 1,
            name: "game".to_string(),
            ticks: 0,
            memory: 1,
        }];
        assert_eq!(pane.update(Message::Kill(7)), Action::Wait(1));
        // too late: the arming lapsed, the next click only arms again
        assert_eq!(pane.update(Message::Lapsed(1)), Action::None);
        assert_eq!(pane.update(Message::Kill(7)), Action::Wait(2));
        // an old wait that comes in now changes nothing
        assert_eq!(pane.update(Message::Lapsed(1)), Action::None);
        assert_eq!(pane.update(Message::Kill(7)), Action::Kill(vec![7]));
        assert!(pane.tasks.is_empty());
        assert_eq!(
            pane.update(Message::Close("0x7".to_string())),
            Action::Close("0x7".to_string())
        );
    }

    #[test]
    fn the_list_shows_one_kind_and_what_is_searched() {
        let mut tasks = vec![task(1, "Firefox", true), task(2, "kitty", true)];
        tasks.extend((10..40).map(|pid| task(pid, "worker", false)));
        let mut pane = Performance::made_up(Stats::default(), tasks);
        assert_eq!(pane.shown().len(), 2);
        pane.update(Message::Query("fire".to_string()));
        assert_eq!(pane.shown().len(), 1);
        pane.update(Message::Windowed(false));
        assert_eq!(pane.shown().len(), 0);
        pane.update(Message::Query(String::new()));
        assert_eq!(pane.shown().len(), BACKGROUND, "the rest is found by searching");
        pane.update(Message::Query("work".to_string()));
        assert_eq!(pane.shown().len(), 30);
        pane.update(Message::Query("12".to_string()));
        assert_eq!(pane.shown().len(), 1, "a number finds the process");
        assert_eq!((pane.count(true), pane.count(false)), (2, 30));
    }
}
