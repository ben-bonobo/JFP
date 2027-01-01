//! Gamepads and TV remotes that show up as one: every button becomes a key JFP already knows.
#[cfg(windows)]
pub fn start(send: impl Fn(&'static str) + Send + 'static) {
    use gilrs::{Axis, Button, EventType, Gilrs};
    use std::time::{Duration, Instant};
    std::thread::spawn(move || {
        let Ok(mut g) = Gilrs::new() else { return };
        // Direction currently held, and when it fires again.
        let mut held: Option<(&'static str, Instant)> = None;
        loop {
            let wait = held
                .map_or(Duration::from_millis(250), |(_, t)| t.saturating_duration_since(Instant::now()).min(Duration::from_millis(250)));
            let ev = g.next_event_blocking(Some(wait.max(Duration::from_millis(1))));
            let now = Instant::now();
            if let Some(e) = ev {
                let dir = |b| match b {
                    Button::DPadUp => Some("UP"),
                    Button::DPadDown => Some("DOWN"),
                    Button::DPadLeft => Some("LEFT"),
                    Button::DPadRight => Some("RIGHT"),
                    _ => None,
                };
                match e.event {
                    EventType::ButtonPressed(b, _) => {
                        if let Some(d) = dir(b) {
                            send(d);
                            held = Some((d, now + Duration::from_millis(400)));
                        } else if let Some(k) = match b {
                            Button::South => Some("ENTER"),
                            Button::East => Some("ESC"),
                            Button::West => Some("s"),
                            Button::North => Some("o"),
                            Button::Start => Some("SPACE"),
                            Button::Select => Some("f"),
                            Button::LeftTrigger => Some("PGUP"),
                            Button::RightTrigger => Some("PGDWN"),
                            Button::LeftTrigger2 => Some("-"),
                            Button::RightTrigger2 => Some("+"),
                            _ => None,
                        } {
                            send(k);
                        }
                    }
                    EventType::ButtonReleased(b, _) if dir(b).is_some() => held = None,
                    EventType::AxisChanged(a, v, _) => {
                        let d = match a {
                            Axis::LeftStickX if v > 0.6 => Some("RIGHT"),
                            Axis::LeftStickX if v < -0.6 => Some("LEFT"),
                            Axis::LeftStickY if v > 0.6 => Some("UP"),
                            Axis::LeftStickY if v < -0.6 => Some("DOWN"),
                            _ => None,
                        };
                        match (d, held) {
                            (Some(d), None) => {
                                send(d);
                                held = Some((d, now + Duration::from_millis(400)));
                            }
                            (None, _) if matches!(a, Axis::LeftStickX | Axis::LeftStickY) && v.abs() < 0.4 => held = None,
                            _ => {}
                        }
                    }
                    EventType::Disconnected => held = None,
                    _ => {}
                }
            }
            if let Some((d, t)) = held {
                if now >= t {
                    send(d);
                    held = Some((d, now + Duration::from_millis(110)));
                }
            }
        }
    });
}
#[cfg(not(windows))]
pub fn start(_send: impl Fn(&'static str) + Send + 'static) {}
