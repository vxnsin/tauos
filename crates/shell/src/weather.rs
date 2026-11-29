//! The weather, from wttr.in. Only asked for while the setting is on: the service sees
//! the address the machine asks from.

use chrono::Timelike;
use iced::futures::Stream;
use iced::futures::channel::mpsc::unbounded;
use serde_json::Value;

use crate::run::said;

/// One of the next three-hour slots.
#[derive(Clone, Debug, PartialEq)]
pub struct Hour {
    /// The hour of the day it begins.
    pub hour: u32,
    pub icon: &'static str,
    pub temperature: i32,
}

/// What the service said, as far as the desktop shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Report {
    pub location: String,
    /// Degrees Celsius, now and the day's highest and lowest.
    pub temperature: i32,
    pub high: i32,
    pub low: i32,
    pub description: String,
    pub icon: &'static str,
    /// Minutes after midnight.
    pub sunrise: u32,
    pub sunset: u32,
    pub hours: Vec<Hour>,
}

/// The icon for one of the service's weather codes. Clear and half clear skies have a
/// night of their own.
pub fn icon(code: u32, night: bool) -> &'static str {
    match code {
        113 if night => "clear_night",
        113 => "sunny",
        116 if night => "partly_cloudy_night",
        116 => "partly_cloudy_day",
        119 | 122 => "cloud",
        143 | 248 | 260 => "foggy",
        200 | 386 | 389 | 392 | 395 => "thunderstorm",
        179 | 182 | 185 | 281 | 284 | 311 | 314 | 317 | 350 | 362 | 365 | 374 | 377 => "weather_mix",
        227 | 230 | 323 | 326 | 329 | 332 | 335 | 338 | 368 | 371 => "weather_snowy",
        _ => "rainy",
    }
}

/// "07:52 AM" or "16:22" as minutes after midnight.
pub fn minutes(clock: &str) -> Option<u32> {
    let clock = clock.trim();
    let (time, half) = match clock.split_once(' ') {
        Some((time, half)) => (time, Some(half.trim().to_uppercase())),
        None => (clock, None),
    };
    let (hour, minute) = time.split_once(':')?;
    let (mut hour, minute): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    match half.as_deref() {
        Some("PM") if hour < 12 => hour += 12,
        Some("AM") if hour == 12 => hour = 0,
        _ => {}
    }
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// "14:05" for minutes after midnight.
pub fn clock(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

/// "3 h 20 min", or "20 min" under an hour.
pub fn span(minutes: u32) -> String {
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// Every word with a capital first letter.
fn capitalized(words: &str) -> String {
    words
        .split_whitespace()
        .map(|word| {
            let mut letters = word.chars();
            match letters.next() {
                Some(first) => first.to_uppercase().chain(letters).collect::<String>(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The service's answer (`?format=j1`) as a report. `city` is the place that was asked
/// for, or empty; `now` the minutes after midnight it is.
pub fn parse(json: &str, city: &str, now: u32) -> Option<Report> {
    let all: Value = serde_json::from_str(json).ok()?;
    // every number arrives as text
    let number = |value: &Value| -> Option<i32> { value.as_str()?.trim().parse().ok() };
    let current = all.get("current_condition")?.get(0)?;
    let today = all.get("weather")?.get(0)?;
    let astronomy = today.get("astronomy")?.get(0)?;
    let sunrise = minutes(astronomy.get("sunrise")?.as_str()?)?;
    let sunset = minutes(astronomy.get("sunset")?.as_str()?)?;
    let night = |at: u32| at < sunrise || at >= sunset;

    // the slots of today that are still ahead, then tomorrow's
    let mut hours = Vec::new();
    for (day, ahead) in [(0, true), (1, false)] {
        let Some(slots) = all["weather"][day]["hourly"].as_array() else {
            continue;
        };
        for slot in slots {
            let Some(at) = number(&slot["time"]).map(|time| (time / 100) as u32 * 60) else {
                continue;
            };
            if ahead && at <= now {
                continue;
            }
            if let (Some(temperature), Some(code)) = (number(&slot["tempC"]), number(&slot["weatherCode"])) {
                hours.push(Hour {
                    hour: at / 60,
                    icon: icon(code as u32, night(at)),
                    temperature,
                });
            }
        }
    }
    hours.truncate(3);

    let place = if city.trim().is_empty() {
        all["nearest_area"][0]["areaName"][0]["value"]
            .as_str()
            .unwrap_or("")
    } else {
        city
    };
    Some(Report {
        location: capitalized(place),
        temperature: number(current.get("temp_C")?)?,
        high: number(today.get("maxtempC")?)?,
        low: number(today.get("mintempC")?)?,
        description: current["weatherDesc"][0]["value"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_string(),
        icon: icon(number(current.get("weatherCode")?)? as u32, night(now)),
        sunrise,
        sunset,
        hours,
    })
}

/// A place as part of a web address.
fn encoded(place: &str) -> String {
    place
        .trim()
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (byte as char).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn now() -> u32 {
    let now = chrono::Local::now();
    now.hour() * 60 + now.minute()
}

/// Asks the service once. Not from the thread that draws: it may take seconds.
pub fn ask(city: &str) -> Option<Report> {
    let address = format!("https://wttr.in/{}?format=j1", encoded(city));
    let answer = said("curl", &["-fsS", "--max-time", "10", &address], 12_000)?;
    parse(&answer, city, now())
}

/// What is asked for: the place, and the minutes between two askings.
pub type Asking = (String, u32);

/// The weather of that place, asked now and then again and again for as long as it is
/// listened to. An asking that fails is tried again after a minute.
pub fn watch(asking: &Asking) -> impl Stream<Item = Report> + use<> {
    let (city, every) = asking.clone();
    let (to, from) = unbounded();
    std::thread::spawn(move || {
        loop {
            let wait = match ask(&city) {
                Some(report) => {
                    if to.unbounded_send(report).is_err() {
                        return;
                    }
                    u64::from(every.max(1)) * 60
                }
                None => 60,
            };
            // in short steps, so the thread ends soon after nobody listens any more
            for _ in 0..wait {
                if to.is_closed() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    });
    from
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"{
      "current_condition": [{"FeelsLikeC": "3", "humidity": "87", "temp_C": "5",
        "weatherCode": "116", "weatherDesc": [{"value": "Partly cloudy "}]}],
      "nearest_area": [{"areaName": [{"value": "bad kissingen"}]}],
      "weather": [
        {"astronomy": [{"sunrise": "07:52 AM", "sunset": "04:22 PM"}],
         "maxtempC": "7", "mintempC": "2",
         "hourly": [
           {"time": "0", "tempC": "3", "weatherCode": "113"},
           {"time": "1500", "tempC": "7", "weatherCode": "113"},
           {"time": "1800", "tempC": "5", "weatherCode": "113"},
           {"time": "2100", "tempC": "4", "weatherCode": "296"}]},
        {"hourly": [
           {"time": "0", "tempC": "3", "weatherCode": "338"},
           {"time": "300", "tempC": "2", "weatherCode": "143"}]}
      ]}"#;

    #[test]
    fn the_answer_becomes_a_report() {
        // at 16:00: the 15:00 slot is behind, three are ahead, one of them tomorrow
        let report = parse(ANSWER, "", 16 * 60).unwrap();
        assert_eq!(report.location, "Bad Kissingen");
        assert_eq!((report.temperature, report.high, report.low), (5, 7, 2));
        assert_eq!(report.description, "Partly cloudy");
        assert_eq!(report.icon, "partly_cloudy_day");
        assert_eq!((report.sunrise, report.sunset), (7 * 60 + 52, 16 * 60 + 22));
        let hours: Vec<(u32, &str, i32)> = report
            .hours
            .iter()
            .map(|hour| (hour.hour, hour.icon, hour.temperature))
            .collect();
        assert_eq!(
            hours,
            [(18, "clear_night", 5), (21, "rainy", 4), (0, "weather_snowy", 3)]
        );
        // after dark the sky's icon is the night's; a city that was asked for is the name
        let late = parse(ANSWER, "würzburg", 22 * 60).unwrap();
        assert_eq!(late.icon, "partly_cloudy_night");
        assert_eq!(late.location, "Würzburg");
        assert_eq!(late.hours.len(), 2);
        assert_eq!(parse("{}", "", 0), None);
        assert_eq!(parse("not json", "", 0), None);
    }

    #[test]
    fn clocks_spans_and_addresses() {
        assert_eq!(minutes("07:52 AM"), Some(472));
        assert_eq!(minutes("12:05 AM"), Some(5));
        assert_eq!(minutes("12:05 PM"), Some(725));
        assert_eq!(minutes("16:22"), Some(982));
        assert_eq!(minutes("soon"), None);
        assert_eq!(clock(982), "16:22");
        assert_eq!(span(200), "3 h 20 min");
        assert_eq!(span(20), "20 min");
        assert_eq!(encoded(" Bad Kissingen "), "Bad%20Kissingen");
        assert_eq!(encoded("Würzburg"), "W%C3%BCrzburg");
        assert_eq!(encoded(""), "");
        assert_eq!(icon(113, false), "sunny");
        assert_eq!(icon(999, true), "rainy");
    }
}
