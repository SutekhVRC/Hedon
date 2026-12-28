//! Stroker motion: how an incoming value becomes position commands for
//! strokers, toys that move to a position over a given time (The Handy,
//! the Lovense Solace Pro).
//!
//! Each motion is a [`Processor`] with a signal input `in`, an event
//! output `position` and a signal output `out`. Every command is an event
//! on `position` whose value is the position (0 to 1, as the device sees
//! it) and whose duration is how long the move should take. `out` is the
//! last position sent, for anything that wants to show or reuse it. Wire `position` to the toy with
//! [`add_stroke_sink`](crate::GraphBuilder::add_stroke_sink), so the safety
//! layer limits **speed** instead of shrinking the position (see
//! [`SafetyLayer::clamp_stroke`](crate::SafetyLayer::clamp_stroke)).
//!
//! - [`Motion::Stroke`]: the value sets how fast the toy strokes up and down
//!   its zone. 0 (or `false`) stops it where it is.
//! - [`Motion::Follow`]: the value is the position within the zone. The toy
//!   follows it, paced so the device keeps up, and never faster than the
//!   fastest stroke speed.
//!
//! Positions are worked out in the zone between `bottom` and `top`; Swap top
//! and bottom is applied last, to what the device is sent.

use std::sync::Arc;

use crate::event::{EventKind, Value};
use crate::module::{EventOut, PortSpec, Processor};
use crate::signal::Signal;

/// The event port stroker motions send their commands on.
pub const POSITION_PORT: &str = "position";

/// The kind of the events stroker motions emit.
pub const POSITION_EVENT: &str = "Position";

/// The shortest gap between two commands, in seconds. Strokers take about
/// one command per 50 ms; a little more leaves room for Bluetooth.
pub const MIN_GAP: f64 = 0.06;

/// Fastest stroke speed allowed, in full strokes (up and down) per minute.
/// A half stroke then still takes longer than [`MIN_GAP`].
pub const MAX_STROKES_PER_MINUTE: f64 = 300.0;

/// Slowest stroke speed allowed, in full strokes per minute.
pub const MIN_STROKES_PER_MINUTE: f64 = 5.0;

/// Follow: movement smaller than this (as a share of the zone) isn't sent.
const FOLLOW_DEADBAND: f64 = 0.01;

/// Follow: the longest a move may take when the input moves slowly, in
/// seconds, so the toy doesn't trail far behind.
const FOLLOW_MAX_LAG: f64 = 0.25;

/// Zones narrower than this hold still at their bottom instead of stroking.
const MIN_ZONE: f64 = 0.01;

/// How the value moves the stroker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// The value is the stroke speed.
    Stroke,
    /// The value is the position.
    Follow,
}

/// Per-feature stroker settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokerSettings {
    /// Bottom of the stroke zone, 0 to 1.
    pub bottom: f64,
    /// Top of the stroke zone, 0 to 1.
    pub top: f64,
    /// Stroke: full strokes per minute at the lowest value above 0.
    pub slowest: f64,
    /// Stroke: full strokes per minute at 1. Follow never moves faster than
    /// this would.
    pub fastest: f64,
    /// Swap top and bottom, for toys mounted the other way up.
    pub swap: bool,
    /// Idle position: where the toy goes when the value is exactly 0, as a
    /// share of the zone (0 is its bottom). `None`: Stroke stops where it
    /// is, and Follow goes to the bottom like any 0.
    pub idle: Option<f64>,
}

impl Default for StrokerSettings {
    fn default() -> Self {
        Self {
            bottom: 0.0,
            top: 1.0,
            slowest: 30.0,
            fastest: 120.0,
            swap: false,
            idle: None,
        }
    }
}

impl StrokerSettings {
    /// The zone's (bottom, top), each clamped to 0..=1 and in order.
    fn zone(&self) -> (f64, f64) {
        let a = unit(self.bottom);
        let b = unit(self.top);
        (a.min(b), a.max(b))
    }

    /// (slowest, fastest) in strokes per minute, within the allowed range
    /// and in order.
    fn speeds(&self) -> (f64, f64) {
        let speed = |s: f64| {
            if s.is_finite() {
                s.clamp(MIN_STROKES_PER_MINUTE, MAX_STROKES_PER_MINUTE)
            } else {
                MIN_STROKES_PER_MINUTE
            }
        };
        let a = speed(self.slowest);
        let b = speed(self.fastest);
        (a.min(b), a.max(b))
    }

    /// The idle position in zone positions, if set.
    fn idle(&self) -> Option<f64> {
        let (bottom, top) = self.zone();
        self.idle
            .filter(|p| p.is_finite())
            .map(|p| bottom + (top - bottom) * unit(p))
    }

    /// What the device is sent for a position.
    fn device(&self, position: f64) -> f64 {
        if self.swap {
            1.0 - position
        } else {
            position
        }
    }
}

/// Builds the processor for `motion`.
pub fn build(motion: Motion, settings: StrokerSettings) -> Box<dyn Processor> {
    match motion {
        Motion::Stroke => Box::new(StrokeMotion::new(settings)),
        Motion::Follow => Box::new(FollowMotion::new(settings)),
    }
}

fn unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn ports() -> Vec<PortSpec> {
    vec![
        PortSpec::signal_in("in"),
        PortSpec::signal_out("out"),
        PortSpec::event_out(POSITION_PORT),
    ]
}

/// Writes the last position among `events` (if any) to `out`, the
/// processor's signal output.
fn write_last(events: &[EventOut], out: &mut [Option<Signal>]) {
    let last = events
        .iter()
        .rev()
        .find_map(|e| match (&*e.port, &e.value) {
            (POSITION_PORT, Value::Float(p)) => Some(*p),
            _ => None,
        });
    if let (Some(p), Some(slot)) = (last, out.first_mut()) {
        *slot = Some(Signal::Float(p));
    }
}

/// A position command, as an event.
fn command(position: f64, seconds: f64) -> EventOut {
    EventOut::new(
        POSITION_PORT,
        EventKind::Custom(Arc::from(POSITION_EVENT)),
        Value::Float(position),
    )
    .with_duration((seconds * 1000.0).round().max(1.0) as u32)
}

/// A move in progress, to work out where the toy is between commands.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    from: f64,
    to: f64,
    /// Seconds the move takes, and how long it has been going.
    takes: f64,
    elapsed: f64,
}

impl Move {
    /// Where the toy should be now (zone positions, before Swap).
    fn position(&self) -> f64 {
        if self.takes <= 0.0 || self.elapsed >= self.takes {
            self.to
        } else {
            self.from + (self.to - self.from) * self.elapsed / self.takes
        }
    }
}

/// [`Motion::Stroke`]: strokes the whole zone, faster the higher the value.
///
/// - Each half stroke (bottom to top, or back) is one command. The next one
///   is sent when the toy should have arrived, so a speed change takes
///   effect at the next end of the zone.
/// - From rest it heads for the end of the zone furthest from where it is,
///   taking the time that part of a stroke would.
/// - 0 or `false` stops the toy where it should be by now, with one last
///   command.
/// - The safety layer may make a command take longer (lower intensity); it
///   says so through [`command_sent`](Processor::command_sent), and the
///   stroke waits for the longer move, so strokes keep their length and only
///   get slower.
pub struct StrokeMotion {
    settings: StrokerSettings,
    /// Where it's heading, or still at, in zone positions.
    current: Option<Move>,
    stroking: bool,
    /// Heading for the top (rather than the bottom).
    up: bool,
    /// Seconds until the next command is due.
    due: f64,
}

impl StrokeMotion {
    /// A stopped stroker with `settings`.
    pub fn new(settings: StrokerSettings) -> Self {
        Self {
            settings,
            current: None,
            stroking: false,
            up: true,
            due: 0.0,
        }
    }

    /// Changes its settings while it runs: the move under way finishes,
    /// the next one uses them.
    pub fn set_settings(&mut self, settings: StrokerSettings) {
        self.settings = settings;
    }

    fn speed(&self, value: f64) -> f64 {
        let (slowest, fastest) = self.settings.speeds();
        slowest + (fastest - slowest) * unit(value)
    }

    /// Where the toy should be now. Before the first command it's
    /// unknown; the bottom of the zone is the best guess.
    fn here(&self) -> f64 {
        let (bottom, top) = self.settings.zone();
        self.current
            .map_or(bottom, |m| m.position())
            .clamp(bottom, top)
    }

    fn send(&mut self, to: f64, seconds: f64, events: &mut Vec<EventOut>) {
        let from = self.here();
        let seconds = seconds.max(MIN_GAP);
        self.current = Some(Move {
            from,
            to,
            takes: seconds,
            elapsed: 0.0,
        });
        self.due += seconds;
        events.push(command(self.settings.device(to), seconds));
    }

    fn step(&mut self, value: f64, dt: f64, events: &mut Vec<EventOut>) {
        if let Some(m) = &mut self.current {
            m.elapsed += dt;
        }
        self.due -= dt;

        if value <= 0.0 {
            if let Some(idle) = self.settings.idle() {
                // Off to the idle position, at the slowest stroke speed
                if self.stroking || self.current.map_or(true, |m| m.to != idle) {
                    self.stroking = false;
                    self.due = 0.0;
                    let (bottom, top) = self.settings.zone();
                    let zone = (top - bottom).max(MIN_ZONE);
                    let half = 30.0 / self.settings.speeds().0;
                    let distance = (idle - self.here()).abs();
                    self.send(idle, half * distance / zone, events);
                }
            } else if self.stroking {
                // Stop where it should be by now
                self.stroking = false;
                let here = self.here();
                self.due = 0.0;
                self.send(here, MIN_GAP, events);
            }
            return;
        }

        let (bottom, top) = self.settings.zone();
        let zone = top - bottom;
        let half = 30.0 / self.speed(value);

        if zone < MIN_ZONE {
            // No room to stroke: hold at the zone
            let held = self.current.is_some_and(|m| m.to == bottom);
            if !self.stroking || !held {
                self.stroking = true;
                self.due = 0.0;
                self.send(bottom, half, events);
            }
            return;
        }

        if !self.stroking {
            self.stroking = true;
            self.due = 0.0;
            let here = self.here();
            // Head for the further end, so the first move is a real stroke
            self.up = top - here >= here - bottom;
            let to = if self.up { top } else { bottom };
            self.send(to, half * (to - here).abs() / zone, events);
            return;
        }

        // A little slack for f32 ticks adding up
        if self.due <= 1e-6 {
            self.up = !self.up;
            let to = if self.up { top } else { bottom };
            let here = self.here();
            self.send(to, half * (to - here).abs() / zone, events);
        }
    }
}

impl Processor for StrokeMotion {
    fn kind(&self) -> String {
        "Stroke".into()
    }

    fn ports(&self) -> Vec<PortSpec> {
        ports()
    }

    fn tick(
        &mut self,
        ins: &[Signal],
        dt: f32,
        out: &mut [Option<Signal>],
        events: &mut Vec<EventOut>,
    ) {
        self.step(ins[0].as_level(), dt as f64, events);
        write_last(events, out);
    }

    fn command_sent(&mut self, port: &str, duration_ms: Option<u32>) {
        if port != POSITION_PORT {
            return;
        }
        let (Some(m), Some(ms)) = (&mut self.current, duration_ms) else {
            return;
        };
        // The safety layer stretched the move: wait for it
        let actual = ms as f64 / 1000.0;
        if actual > m.takes {
            self.due += actual - m.takes;
            m.takes = actual;
        }
    }

    fn reset(&mut self) {
        let settings = self.settings;
        *self = Self::new(settings);
    }
}

/// [`Motion::Follow`]: the value is the position within the zone (`true` is
/// the top, `false` the bottom).
///
/// - A command goes out once the position has moved, no sooner than
///   [`MIN_GAP`] after the last one.
/// - Each move takes as long as the input took to get there (up to
///   [`FOLLOW_MAX_LAG`]), so steady movement comes out smooth, but no less
///   than the fastest stroke speed allows for the distance.
pub struct FollowMotion {
    settings: StrokerSettings,
    /// The last position sent, in zone positions.
    sent: Option<f64>,
    /// Seconds since the last command.
    since: f64,
}

impl FollowMotion {
    /// A follower with `settings` that hasn't sent anything yet.
    pub fn new(settings: StrokerSettings) -> Self {
        Self {
            settings,
            sent: None,
            since: f64::INFINITY,
        }
    }

    /// Changes its settings while it runs: the next command uses them.
    pub fn set_settings(&mut self, settings: StrokerSettings) {
        self.settings = settings;
    }

    fn step(&mut self, value: f64, dt: f64, events: &mut Vec<EventOut>) {
        self.since += dt;
        let (bottom, top) = self.settings.zone();
        let zone = top - bottom;
        let to = match self.settings.idle() {
            Some(idle) if value == 0.0 => idle,
            _ => bottom + zone * unit(value),
        };

        if let Some(sent) = self.sent {
            if (to - sent).abs() < FOLLOW_DEADBAND.max(zone * FOLLOW_DEADBAND) {
                return;
            }
        }
        if self.since < MIN_GAP {
            return; // The latest value goes out on a later tick
        }

        // Full strokes per minute to zone lengths per second
        let (_, fastest) = self.settings.speeds();
        let max_speed = (fastest * 2.0 / 60.0) * zone.max(MIN_ZONE);
        let distance = self.sent.map_or(0.0, |s| (to - s).abs());
        let seconds = self
            .since
            .min(FOLLOW_MAX_LAG)
            .max(distance / max_speed)
            .max(MIN_GAP);
        self.sent = Some(to);
        self.since = 0.0;
        events.push(command(self.settings.device(to), seconds));
    }
}

impl Processor for FollowMotion {
    fn kind(&self) -> String {
        "Follow".into()
    }

    fn ports(&self) -> Vec<PortSpec> {
        ports()
    }

    fn tick(
        &mut self,
        ins: &[Signal],
        dt: f32,
        out: &mut [Option<Signal>],
        events: &mut Vec<EventOut>,
    ) {
        self.step(ins[0].as_level(), dt as f64, events);
        write_last(events, out);
    }

    fn reset(&mut self) {
        let settings = self.settings;
        *self = Self::new(settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 100 Hz
    const TICK: f64 = 0.01;

    /// (position, seconds) of each command
    fn commands(events: &[EventOut]) -> Vec<(f64, f64)> {
        events
            .iter()
            .map(|e| match e.value {
                Value::Float(p) => (p, e.duration_ms.unwrap() as f64 / 1000.0),
                _ => panic!("not a position"),
            })
            .collect()
    }

    /// Runs `seconds` of ticks at `value`, returning every command with the
    /// time it was sent.
    fn run_stroke(p: &mut StrokeMotion, value: f64, seconds: f64) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        let ticks = (seconds / TICK).round() as usize;
        for i in 0..ticks {
            let mut events = Vec::new();
            p.step(value, TICK, &mut events);
            for (pos, secs) in commands(&events) {
                out.push((i as f64 * TICK, pos, secs));
            }
        }
        out
    }

    fn settings() -> StrokerSettings {
        StrokerSettings {
            bottom: 0.2,
            top: 0.8,
            slowest: 30.0,
            fastest: 120.0,
            swap: false,
            idle: None,
        }
    }

    #[test]
    fn stroke_goes_end_to_end_at_its_speed() {
        let mut p = StrokeMotion::new(settings());
        // Full value: 120 strokes a minute, a half stroke every 0.25 s
        let sent = run_stroke(&mut p, 1.0, 2.0);
        // From rest at the bottom, the first move is a full half stroke up
        assert_eq!(sent[0], (0.0, 0.8, 0.25));
        for pair in sent.windows(2) {
            let (t0, p0, s0) = pair[0];
            let (t1, p1, _) = pair[1];
            assert_ne!(p0, p1, "should alternate ends");
            assert!(p1 == 0.2 || p1 == 0.8);
            // The next command goes when the toy should have arrived
            assert!((t1 - t0 - s0).abs() < TICK + 1e-9, "{t0} {s0} {t1}");
        }
        assert!((7..=9).contains(&sent.len()), "{}", sent.len());
    }

    #[test]
    fn stroke_value_sets_speed_between_slowest_and_fastest() {
        let half = |value| {
            let mut p = StrokeMotion::new(settings());
            run_stroke(&mut p, value, 3.0)[1].2
        };
        assert_eq!(half(1.0), 0.25); // 120 a minute
        assert_eq!(half(0.01), 0.971); // just above 30 a minute
        assert_eq!(half(0.5), 0.4); // 75 a minute
    }

    #[test]
    fn stroke_stops_where_it_is() {
        let mut p = StrokeMotion::new(settings());
        run_stroke(&mut p, 1.0, 0.13);
        // About half way up the first stroke
        let stop = run_stroke(&mut p, 0.0, 1.0);
        assert_eq!(stop.len(), 1, "one stop command, then nothing");
        let (_, at, secs) = stop[0];
        assert!((0.45..0.6).contains(&at), "stopped at {at}");
        assert_eq!(secs, MIN_GAP);
    }

    #[test]
    fn stroke_restarts_towards_the_further_end() {
        let mut p = StrokeMotion::new(settings());
        // Up to the top, then a little way down, then stop
        run_stroke(&mut p, 1.0, 0.3);
        run_stroke(&mut p, 0.0, 0.1);
        let restart = run_stroke(&mut p, 1.0, 0.01);
        let (_, to, secs) = restart[0];
        assert_eq!(to, 0.2, "the bottom is further");
        assert!(secs < 0.25 && secs > 0.15, "part of a half stroke: {secs}");
    }

    #[test]
    fn stroke_waits_for_moves_the_safety_layer_slowed() {
        let mut p = StrokeMotion::new(settings());
        let mut events = Vec::new();
        p.step(1.0, TICK, &mut events);
        assert_eq!(commands(&events), vec![(0.8, 0.25)]);
        // Half intensity: the move takes twice as long
        p.command_sent(POSITION_PORT, Some(500));
        let next = run_stroke(&mut p, 1.0, 0.6);
        assert!(
            (next[0].0 - 0.49).abs() < TICK + 1e-9,
            "sent at {}",
            next[0].0
        );
        assert_eq!(next[0].1, 0.2);
    }

    #[test]
    fn stroke_swap_flips_what_the_device_gets() {
        let mut p = StrokeMotion::new(StrokerSettings {
            swap: true,
            ..settings()
        });
        let sent = run_stroke(&mut p, 1.0, 0.3);
        assert!((sent[0].1 - 0.2).abs() < 1e-9, "the top is 1 - 0.8");
        assert!((sent[1].1 - 0.8).abs() < 1e-9);
    }

    #[test]
    fn stroke_takes_new_settings_on_its_next_move() {
        let mut p = StrokeMotion::new(settings());
        let first = run_stroke(&mut p, 1.0, 0.1);
        p.set_settings(StrokerSettings {
            top: 0.6,
            ..settings()
        });
        let rest = run_stroke(&mut p, 1.0, 0.5);
        let to: Vec<f64> = first.iter().chain(&rest).map(|c| c.1).collect();
        // The move under way finishes, then it strokes the new zone
        assert_eq!(to, vec![0.8, 0.2, 0.6]);
    }

    #[test]
    fn follow_takes_new_settings_on_its_next_command() {
        let mut p = FollowMotion::new(settings());
        let mut events = Vec::new();
        p.step(1.0, TICK, &mut events);
        p.set_settings(StrokerSettings {
            top: 0.6,
            ..settings()
        });
        for _ in 0..30 {
            p.step(1.0, TICK, &mut events);
        }
        let to: Vec<f64> = commands(&events).iter().map(|c| c.0).collect();
        assert_eq!(to, vec![0.8, 0.6]);
    }

    #[test]
    fn stroke_narrow_zone_holds_still() {
        let mut p = StrokeMotion::new(StrokerSettings {
            bottom: 0.5,
            top: 0.5,
            ..settings()
        });
        let sent = run_stroke(&mut p, 1.0, 2.0);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].1, 0.5);
    }

    #[test]
    fn stroke_goes_to_the_idle_position_at_rest() {
        let mut p = StrokeMotion::new(StrokerSettings {
            idle: Some(0.5),
            ..settings()
        });
        // Before anything else, 0 sends it to the idle position once
        let sent = run_stroke(&mut p, 0.0, 1.0);
        assert_eq!(sent.len(), 1);
        assert!((sent[0].1 - 0.5).abs() < 1e-9);
        // After stroking, 0 heads back there at the slowest speed
        run_stroke(&mut p, 1.0, 0.3);
        let back = run_stroke(&mut p, 0.0, 2.0);
        assert_eq!(back.len(), 1);
        assert!((back[0].1 - 0.5).abs() < 1e-9);
        // About 0.12 of the 0.6 zone, at 1 s a half stroke (30 a minute)
        assert!((0.15..0.22).contains(&back[0].2), "{}", back[0].2);
    }

    #[test]
    fn stroke_reset_forgets_the_motion() {
        let mut p = StrokeMotion::new(settings());
        run_stroke(&mut p, 1.0, 0.3);
        p.reset();
        assert_eq!(run_stroke(&mut p, 1.0, 0.01)[0].1, 0.8);
    }

    fn run_follow(p: &mut FollowMotion, values: &[f64]) -> Vec<(f64, f64, f64)> {
        let mut out = Vec::new();
        for (i, v) in values.iter().enumerate() {
            let mut events = Vec::new();
            p.step(*v, TICK, &mut events);
            for (pos, secs) in commands(&events) {
                out.push((i as f64 * TICK, pos, secs));
            }
        }
        out
    }

    #[test]
    fn follow_maps_the_value_into_the_zone() {
        let mut p = FollowMotion::new(settings());
        let sent = run_follow(&mut p, &[0.5]);
        assert_eq!(sent.len(), 1);
        assert!((sent[0].1 - 0.5).abs() < 1e-9);
        let mut p = FollowMotion::new(StrokerSettings {
            swap: true,
            ..settings()
        });
        let sent = run_follow(&mut p, &[1.0]);
        assert!((sent[0].1 - 0.2).abs() < 1e-9, "top, swapped");
    }

    #[test]
    fn follow_never_sends_faster_than_the_device_takes() {
        let mut p = FollowMotion::new(settings());
        // A new value every tick for a second, sweeping up
        let values: Vec<f64> = (0..100).map(|i| i as f64 / 100.0).collect();
        let sent = run_follow(&mut p, &values);
        for pair in sent.windows(2) {
            assert!(pair[1].0 - pair[0].0 >= MIN_GAP - 1e-9);
        }
        // Steady movement: each move takes about the time since the last
        for (_, _, secs) in &sent[1..] {
            assert!((MIN_GAP..0.08).contains(secs), "{secs}");
        }
    }

    #[test]
    fn follow_caps_the_speed_of_jumps() {
        let mut p = FollowMotion::new(settings());
        run_follow(&mut p, &[0.0]);
        let mut values = vec![0.0; 50];
        values.push(1.0);
        let sent = run_follow(&mut p, &values);
        // The whole zone at 120 strokes a minute: 4 zone lengths a second
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].2, 0.25);
    }

    #[test]
    fn follow_goes_to_the_idle_position_at_zero() {
        let mut p = FollowMotion::new(StrokerSettings {
            idle: Some(1.0),
            ..settings()
        });
        let sent = run_follow(&mut p, &[0.0]);
        assert!((sent[0].1 - 0.8).abs() < 1e-9, "idle at the top");
        let mut values = vec![0.0; 10];
        values.push(0.01);
        let sent = run_follow(&mut p, &values);
        assert!(
            (sent[0].1 - 0.206).abs() < 1e-9,
            "just above 0 is a position"
        );
    }

    #[test]
    fn follow_ignores_tiny_changes() {
        let mut p = FollowMotion::new(settings());
        let mut values = vec![0.5; 10];
        values.extend([0.505, 0.495, 0.5, 0.505]);
        assert_eq!(run_follow(&mut p, &values).len(), 1);
    }

    #[test]
    fn processors_emit_on_the_position_port() {
        let mut p = build(Motion::Stroke, settings());
        let mut events = Vec::new();
        let mut out = [None];
        p.tick(&[Signal::Bool(true)], 0.01, &mut out, &mut events);
        assert_eq!(events.len(), 1);
        assert_eq!(&*events[0].port, POSITION_PORT);
        // The last position sent is the signal output too
        assert_eq!(out, [Some(Signal::Float(0.8))]);
        let mut p = build(Motion::Follow, settings());
        events.clear();
        p.tick(&[Signal::Bool(true)], 0.01, &mut [None], &mut events);
        assert_eq!(events[0].value, Value::Float(0.8));
    }
}
