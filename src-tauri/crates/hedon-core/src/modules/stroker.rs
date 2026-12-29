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
//! - [`Motion::Rhythm`]: the value is the position too, but back-and-forth
//!   movement is played as whole strokes in time with it, so the toy
//!   doesn't chase every value. Slow movement is followed.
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

/// Follow: the shortest gap between its commands, in seconds. Toys are
/// sent the newest command at their update rate, 10 a second by default,
/// so sending more often only drops commands.
const FOLLOW_GAP: f64 = 0.1;

/// Follow: each move takes this much longer than the gap to the next
/// command, so the toy is still moving when that command arrives instead
/// of stopping and starting (stutter). A new command takes over from
/// where the toy is.
const FOLLOW_OVERLAP: f64 = 1.5;

/// Zones narrower than this hold still at their bottom instead of stroking.
const MIN_ZONE: f64 = 0.01;

/// How long a hold takes, in milliseconds: the most the safety layer
/// allows for one command. See [`Hold`].
pub const HOLD_MS: u32 = 10_000;

/// Seconds between holds while nothing else is sent.
const HOLD_AGAIN: f64 = 2.0;

/// How long after a move should have ended its hold goes out, in seconds,
/// so a next move that's due at the same moment comes first.
const HOLD_SLACK: f64 = 0.05;

/// Keeps a stroker where it was last sent once the move is over.
///
/// Some strokers (The Handy 2, the way Buttplug drives it) don't stop at
/// the position they were sent: they keep going at the same speed until
/// the next command, all the way to the end. So once a move should be
/// done and nothing new has been sent, the same position goes out again
/// over [`HOLD_MS`]: the toy's speed drops to almost nothing and it stays.
/// It's sent again every [`HOLD_AGAIN`] seconds while nothing else is, so
/// it never creeps away. Strokers that do stop are already there, and
/// stay.
///
/// A command to the position the toy is already heading for may be
/// ignored (and Buttplug drops one that repeats the last exactly), so the
/// hold aims [`HOLD_STEP`] back the way the toy came, and repeats swap
/// between that and the position itself.
#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    /// The position last sent (as the device gets it), if any.
    at: Option<f64>,
    /// Which way the last move went: 1 up, -1 down (as the device gets it).
    way: f64,
    /// The next hold aims back by a step (else at the position itself).
    back: bool,
    /// Seconds until the next hold.
    due: f64,
}

/// How far back a hold aims, as a share of the toy's whole range: one of
/// the 100 steps Buttplug sends positions in.
const HOLD_STEP: f64 = 0.01;

impl Hold {
    /// A move to `device` taking `seconds` was sent.
    fn moved(&mut self, device: f64, seconds: f64) {
        if let Some(from) = self.at {
            if device != from {
                self.way = (device - from).signum();
            }
        }
        self.at = Some(device);
        self.back = true;
        self.due = seconds + HOLD_SLACK;
    }

    /// A tick with nothing else sent. True if a hold went out.
    fn tick(&mut self, dt: f64, events: &mut Vec<EventOut>) -> bool {
        let Some(at) = self.at else {
            return false;
        };
        self.due -= dt;
        if self.due > 0.0 {
            return false;
        }
        self.due = HOLD_AGAIN;
        let to = if self.back {
            // Back the way it came; at an end, away from it
            let way = if self.way == 0.0 { 1.0 } else { self.way };
            let back = at - way * HOLD_STEP;
            if (0.0..=1.0).contains(&back) {
                back
            } else {
                at + way * HOLD_STEP
            }
        } else {
            at
        };
        self.back = !self.back;
        events.push(command(to, HOLD_MS as f64 / 1000.0));
        true
    }
}

/// How the value moves the stroker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    /// The value is the stroke speed.
    Stroke,
    /// The value is the position.
    Follow,
    /// The value is the position; back-and-forth movement is played as
    /// whole strokes in time with it.
    Rhythm,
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
        Motion::Rhythm => Box::new(RhythmMotion::new(settings)),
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
    hold: Hold,
    /// The last command was a hold, not a move.
    held: bool,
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
            hold: Hold::default(),
            held: false,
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
        self.hold.moved(self.settings.device(to), seconds);
        self.held = false;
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
                // Stop where it should be by now: a hold there straight
                // away, so a toy that isn't quite there doesn't rush to it
                self.stroking = false;
                let here = self.here();
                self.due = 0.0;
                self.current = Some(Move {
                    from: here,
                    to: here,
                    takes: 0.0,
                    elapsed: 0.0,
                });
                self.hold.moved(self.settings.device(here), 0.0);
                self.hold.due = 0.0;
                self.held = self.hold.tick(0.0, events);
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
        if events.is_empty() {
            self.held = self.hold.tick(dt as f64, events);
        }
        write_last(events, out);
    }

    fn command_sent(&mut self, port: &str, duration_ms: Option<u32>) {
        if port != POSITION_PORT || self.held {
            return;
        }
        let (Some(m), Some(ms)) = (&mut self.current, duration_ms) else {
            return;
        };
        // The safety layer stretched the move: wait for it
        let actual = ms as f64 / 1000.0;
        if actual > m.takes {
            self.due += actual - m.takes;
            self.hold.due += actual - m.takes;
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
///   [`FOLLOW_GAP`] after the last one.
/// - Each move takes a little longer than the input took to get there
///   (see [`FOLLOW_OVERLAP`], up to [`FOLLOW_MAX_LAG`]), so steady
///   movement comes out smooth, but no less than the fastest stroke speed
///   allows for the distance.
pub struct FollowMotion {
    settings: StrokerSettings,
    /// The last position sent, in zone positions.
    sent: Option<f64>,
    /// Seconds since the last command.
    since: f64,
    hold: Hold,
}

impl FollowMotion {
    /// A follower with `settings` that hasn't sent anything yet.
    pub fn new(settings: StrokerSettings) -> Self {
        Self {
            settings,
            sent: None,
            since: f64::INFINITY,
            hold: Hold::default(),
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
            // Not started yet: 0 is no reason to move
            None if value == 0.0 && self.sent.is_none() => return,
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
        let seconds = (self.since.max(FOLLOW_GAP) * FOLLOW_OVERLAP)
            .min(FOLLOW_MAX_LAG)
            .max(distance / max_speed)
            .max(MIN_GAP);
        self.sent = Some(to);
        self.since = 0.0;
        self.hold.moved(self.settings.device(to), seconds);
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
        if events.is_empty() {
            self.hold.tick(dt as f64, events);
        }
        write_last(events, out);
    }

    fn reset(&mut self) {
        let settings = self.settings;
        *self = Self::new(settings);
    }
}

/// Rhythm: input movement smaller than this (0 to 1) doesn't count as
/// turning around, so noise isn't taken for strokes.
const RHYTHM_TURN: f64 = 0.05;

/// Rhythm: how many of the last half strokes set the tempo.
const RHYTHM_AVERAGE: usize = 3;

/// [`Motion::Rhythm`]: the value is the position, like Follow, but when it
/// goes back and forth the toy plays whole strokes in time with it instead
/// of chasing every value.
///
/// - Each time the input turns around, one command sends the toy to the
///   far end of the stroke (where the input turned last time on that side),
///   timed to the tempo of the last few half strokes. About two commands a
///   stroke, so Bluetooth hiccups shift the rhythm a little instead of
///   making the toy stutter.
/// - Too fast for the toy's fastest speed: it keeps the tempo and strokes
///   shorter, around the middle.
/// - Until there's a rhythm (a few turns), and once the input stops turning
///   for a while, it follows the value as [`Motion::Follow`] does, so slow
///   movement, holding still and the idle position work the same.
pub struct RhythmMotion {
    settings: StrokerSettings,
    follow: FollowMotion,
    /// Seconds since it started.
    now: f64,
    /// Which way the input is going, once it has moved enough to tell.
    up: Option<bool>,
    /// Where it started (before a direction is known), else the furthest
    /// point since the last turn, and when it got there.
    extreme: Option<(f64, f64)>,
    /// The last turns (time, input value), oldest first.
    turns: Vec<(f64, f64)>,
    /// Playing strokes (rather than following).
    in_rhythm: bool,
    /// A turn whose stroke is still to be sent (too soon after the last
    /// command).
    due: bool,
}

impl RhythmMotion {
    /// A rider with `settings` that hasn't sent anything yet.
    pub fn new(settings: StrokerSettings) -> Self {
        Self {
            settings,
            follow: FollowMotion::new(settings),
            now: 0.0,
            up: None,
            extreme: None,
            turns: Vec::new(),
            in_rhythm: false,
            due: false,
        }
    }

    /// Changes its settings while it runs: the next command uses them.
    pub fn set_settings(&mut self, settings: StrokerSettings) {
        self.settings = settings;
        self.follow.set_settings(settings);
    }

    /// The average half stroke, in seconds, if there are enough turns.
    fn half(&self) -> Option<f64> {
        if self.turns.len() < RHYTHM_AVERAGE {
            return None;
        }
        let gaps: Vec<f64> = self.turns.windows(2).map(|w| w[1].0 - w[0].0).collect();
        let last = &gaps[gaps.len().saturating_sub(RHYTHM_AVERAGE)..];
        Some(last.iter().sum::<f64>() / last.len() as f64)
    }

    /// Watches for the input turning around; true when it just did.
    fn turned(&mut self, value: f64) -> bool {
        let now = self.now;
        let Some((at, _)) = self.extreme else {
            self.extreme = Some((value, now));
            return false;
        };
        match self.up {
            None => {
                if (value - at).abs() >= RHYTHM_TURN {
                    self.up = Some(value > at);
                    self.extreme = Some((value, now));
                }
                false
            }
            Some(up) => {
                if (up && value > at) || (!up && value < at) {
                    self.extreme = Some((value, now));
                    false
                } else if (value - at).abs() >= RHYTHM_TURN {
                    let (_, when) = self.extreme.unwrap();
                    self.turns.push((when, at));
                    if self.turns.len() > RHYTHM_AVERAGE + 1 {
                        self.turns.remove(0);
                    }
                    self.up = Some(!up);
                    self.extreme = Some((value, now));
                    true
                } else {
                    false
                }
            }
        }
    }

    fn step(&mut self, value: f64, dt: f64, events: &mut Vec<EventOut>) {
        self.now += dt;
        let value = unit(value);
        let turned = self.turned(value);

        // Stopped turning: back to following, and old turns don't count
        if let Some(&(last, _)) = self.turns.last() {
            let half = self.half().unwrap_or(1.0);
            if self.now - last > (2.0 * half).clamp(0.5, 3.0) {
                self.in_rhythm = false;
                self.turns.clear();
            }
        }

        let Some(half) = self.half() else {
            self.in_rhythm = false;
            self.due = false;
            self.follow.step(value, dt, events);
            return;
        };
        // A rhythm: strokes from here on, one at each turn
        self.in_rhythm = true;
        self.follow.since += dt;
        self.due |= turned;
        if !self.due || self.follow.since < MIN_GAP {
            return;
        }
        self.due = false;

        let (bottom, top) = self.settings.zone();
        let zone = top - bottom;
        let at = |v: f64| bottom + zone * v;
        let n = self.turns.len();
        let (turned_at, this_end) = self.turns[n - 1];
        let other_end = at(self.turns[n - 2].1);
        let this_end = at(this_end);
        // Be there when the input should be: it turned a moment ago
        let seconds = (half - (self.now - turned_at)).max(half * 0.5);

        // Too fast for the toy: keep the tempo, stroke shorter around the middle
        let (_, fastest) = self.settings.speeds();
        let max_speed = (fastest * 2.0 / 60.0) * zone.max(MIN_ZONE);
        let mut to = other_end;
        let length = (other_end - this_end).abs();
        if length > max_speed * half {
            let middle = (other_end + this_end) / 2.0;
            let reach = max_speed * half / 2.0;
            to = if other_end > this_end {
                middle + reach
            } else {
                middle - reach
            };
        }
        let here = self.follow.sent.unwrap_or(this_end);
        let seconds = seconds.max((to - here).abs() / max_speed).max(MIN_GAP);
        self.follow.sent = Some(to);
        self.follow.since = 0.0;
        self.follow.hold.moved(self.settings.device(to), seconds);
        events.push(command(self.settings.device(to), seconds));
    }
}

impl Processor for RhythmMotion {
    fn kind(&self) -> String {
        "Rhythm".into()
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
        if events.is_empty() {
            self.follow.hold.tick(dt as f64, events);
        }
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
        // A hold there, so a toy that isn't quite there doesn't rush to it
        assert_eq!(secs, HOLD_MS as f64 / 1000.0);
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
            p.tick(&[Signal::Float(*v)], TICK as f32, &mut [None], &mut events);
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
        // Steady movement: each move outlasts the gap to the next command
        // the toy can get, so it never stops in between
        for (_, _, secs) in &sent[1..] {
            assert!((secs - FOLLOW_GAP * FOLLOW_OVERLAP).abs() < 1e-6, "{secs}");
        }
    }

    #[test]
    fn holds_aim_back_a_step_and_never_repeat_the_last_command() {
        let mut p = FollowMotion::new(settings());
        // Moving up, then still
        let mut values: Vec<f64> = (0..50).map(|i| 0.2 + i as f64 / 100.0).collect();
        values.extend([0.69; 600]);
        let sent = run_follow(&mut p, &values);
        let last_move = sent
            .iter()
            .rev()
            .find(|c| c.2 < HOLD_MS as f64 / 1000.0)
            .unwrap()
            .1;
        let holds: Vec<f64> = sent
            .iter()
            .filter(|c| c.2 == HOLD_MS as f64 / 1000.0)
            .map(|c| c.1)
            .collect();
        assert!(holds.len() >= 3, "{holds:?}");
        assert!(
            (holds[0] - (last_move - HOLD_STEP)).abs() < 1e-9,
            "back down a step"
        );
        assert!((holds[1] - last_move).abs() < 1e-9);
        for pair in holds.windows(2) {
            assert_ne!(pair[0], pair[1]);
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
    #[test]
    fn rhythm_follows_again_once_the_input_stops() {
        let mut p = RhythmMotion::new(settings());
        let wave = strokes(120.0);
        let mut events = Vec::new();
        for i in 0..300 {
            p.step(wave(i as f64 * TICK), TICK, &mut events);
        }
        assert!(p.in_rhythm, "a rhythm after three seconds");
        // Held halfway in: back to following, so it settles there
        events.clear();
        for _ in 0..200 {
            p.step(0.5, TICK, &mut events);
        }
        assert!(!p.in_rhythm);
        let last = commands(&events).last().unwrap().0;
        assert!(
            (last - 0.5).abs() < 1e-9,
            "settles at the held depth (0.5 in the zone), not {last}"
        );
    }

    /// A simulated stroker. Commands reach it after a delay that varies (as
    /// over Bluetooth), in order. A new command replaces the one under way.
    /// It moves in a straight line at the speed a command asks for, never
    /// faster than its top speed.
    struct SimToy {
        now: f64,
        position: f64,
        target: f64,
        speed: f64,
        /// Zone lengths a second.
        top_speed: f64,
        delay: f64,
        jitter: f64,
        seed: u64,
        last_arrival: f64,
        pending: std::collections::VecDeque<(f64, f64, f64)>,
        /// As the app sends: only the newest command waits in a slot,
        /// taken this often (the toy's update rate, 10 a second by
        /// default). `None` sends each command straight away.
        drain: Option<f64>,
        slot: Option<(f64, f64)>,
        next_drain: f64,
        /// As The Handy 2 does through Buttplug: it doesn't stop at a
        /// position, it keeps going at the same speed (to its end) until
        /// the next command.
        keeps_going: bool,
        /// Zone lengths a second, signed, while it keeps going.
        velocity: f64,
    }

    impl SimToy {
        fn new(top_speed: f64, delay: f64, jitter: f64) -> Self {
            Self {
                now: 0.0,
                position: 0.0,
                target: 0.0,
                speed: 0.0,
                top_speed,
                delay,
                jitter,
                seed: 12345,
                last_arrival: 0.0,
                pending: Default::default(),
                drain: Some(0.1),
                slot: None,
                next_drain: 0.0,
                keeps_going: true,
                velocity: 0.0,
            }
        }

        fn random(&mut self) -> f64 {
            self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            (self.seed >> 11) as f64 / (1u64 << 53) as f64
        }

        fn send(&mut self, position: f64, seconds: f64) {
            if self.drain.is_some() {
                self.slot = Some((position, seconds));
            } else {
                self.deliver(position, seconds);
            }
        }

        fn deliver(&mut self, position: f64, seconds: f64) {
            let delay = self.delay + self.jitter * self.random();
            let arrive = (self.now + delay).max(self.last_arrival);
            self.last_arrival = arrive;
            self.pending.push_back((arrive, position, seconds));
        }

        fn advance(&mut self, dt: f64) {
            self.now += dt;
            if let Some(every) = self.drain {
                if self.now >= self.next_drain {
                    self.next_drain += every;
                    if let Some((to, seconds)) = self.slot.take() {
                        self.deliver(to, seconds);
                    }
                }
            }
            while self.pending.front().is_some_and(|c| c.0 <= self.now) {
                let (_, to, seconds) = self.pending.pop_front().unwrap();
                self.target = to;
                self.speed = ((to - self.position).abs() / seconds).min(self.top_speed);
                self.velocity = self.speed * (to - self.position).signum();
            }
            if self.keeps_going {
                self.position = (self.position + self.velocity * dt).clamp(0.0, 1.0);
                return;
            }
            let step = self.speed * dt;
            let gap = self.target - self.position;
            self.position += gap.clamp(-step, step);
        }
    }

    /// How a motion did against the input it was given.
    #[derive(Debug)]
    struct Report {
        /// How far behind the toy is, in ms (the best shift).
        lag_ms: f64,
        /// Average distance from the input at that shift, as a share of
        /// the input's range.
        error: f64,
        /// How much of the input's range the toy covers.
        coverage: f64,
        /// Share of the time the toy stands still mid-stroke while the
        /// input moves: stutter.
        stalls: f64,
        /// Commands sent a second.
        per_second: f64,
        /// How often the toy turns around, against how often the input
        /// does: 1 keeps the tempo.
        tempo: f64,
    }

    /// Drives `motion` with `input` (seconds to value) for `seconds`
    /// through a simulated toy, measuring after the first two seconds.
    fn trial(
        motion: Motion,
        input: impl Fn(f64) -> f64,
        period: f64,
        fastest: f64,
        seconds: f64,
        toy: &mut SimToy,
    ) -> Report {
        let settings = StrokerSettings {
            fastest,
            ..StrokerSettings::default()
        };
        let mut p = build(motion, settings);
        let mut ideal = Vec::new();
        let mut real = Vec::new();
        let ticks = (seconds / TICK) as usize;
        let mut out = [None];
        let mut sent = 0;
        for i in 0..ticks {
            let t = i as f64 * TICK;
            let value = input(t);
            let mut events = Vec::new();
            p.tick(&[Signal::Float(value)], TICK as f32, &mut out, &mut events);
            for (pos, secs) in commands(&events) {
                toy.send(pos, secs);
                if t >= 2.0 {
                    sent += 1;
                }
            }
            toy.advance(TICK);
            if t >= 2.0 {
                ideal.push(value);
                real.push(toy.position);
            }
        }
        let range = |v: &[f64]| {
            v.iter().cloned().fold(f64::MIN, f64::max) - v.iter().cloned().fold(f64::MAX, f64::min)
        };
        let input_range = range(&ideal).max(1e-9);
        let (mut best, mut best_error) = (0, f64::MAX);
        for shift in 0..((period / TICK) as usize).min(100) {
            let n = ideal.len() - shift;
            let e = (0..n)
                .map(|i| (real[i + shift] - ideal[i]).abs())
                .sum::<f64>()
                / n as f64;
            if e < best_error {
                best = shift;
                best_error = e;
            }
        }
        let (lo, hi) = (
            real.iter().cloned().fold(f64::MAX, f64::min),
            real.iter().cloned().fold(f64::MIN, f64::max),
        );
        let mid = |p: f64| p > lo + (hi - lo) * 0.15 && p < hi - (hi - lo) * 0.15;
        // Stutter: the toy nearly stops mid-stroke while the input (as far
        // behind as the toy is, smoothed over 100 ms) keeps moving
        let w = 5;
        let stalled = (best + w..real.len().min(ideal.len() + best - w))
            .filter(|&i| {
                let j = i - best;
                let input_speed = (ideal[j + w] - ideal[j - w]).abs() / (2 * w) as f64 / TICK;
                let toy_speed = (real[i] - real[i - 1]).abs() / TICK;
                input_speed > 0.2 * input_range && toy_speed < 0.3 * input_speed && mid(real[i])
            })
            .count();
        Report {
            lag_ms: best as f64 * TICK * 1000.0,
            error: best_error / input_range,
            coverage: range(&real) / input_range,
            stalls: stalled as f64 / real.len() as f64,
            per_second: sent as f64 / (seconds - 2.0),
            tempo: reversals(&real) as f64 / reversals(&ideal).max(1) as f64,
        }
    }

    /// How many times `v` turns around (by more than a little).
    fn reversals(v: &[f64]) -> usize {
        let (mut count, mut up, mut extreme) = (0, None, v[0]);
        for &x in v {
            match up {
                None if (x - extreme).abs() > 0.03 => up = Some(x > extreme),
                Some(u) if (u && x > extreme) || (!u && x < extreme) => extreme = x,
                Some(u) if (x - extreme).abs() > 0.03 => {
                    count += 1;
                    up = Some(!u);
                    extreme = x;
                }
                _ => {}
            }
        }
        count
    }

    /// Depth going in and out, `per_minute` full strokes a minute.
    fn strokes(per_minute: f64) -> impl Fn(f64) -> f64 {
        move |t| 0.5 - 0.5 * (std::f64::consts::TAU * per_minute / 60.0 * t).cos()
    }

    /// The Handy-ish: about 300 full strokes a minute flat out, 60 to 120
    /// ms from command to movement.
    fn handy() -> SimToy {
        SimToy::new(10.0, 0.06, 0.06)
    }

    /// As VRChat sends it: a new value every 50 ms, a little noisy.
    fn stepped(input: impl Fn(f64) -> f64) -> impl Fn(f64) -> f64 {
        move |t| {
            let step = (t / 0.05).floor();
            let noise = ((step * 12.9898).sin() * 43758.5453).fract() * 0.02 - 0.01;
            unit(input(step * 0.05) + noise)
        }
    }

    fn run(motion: Motion, per_minute: f64, fastest: f64) -> Report {
        run_on(motion, per_minute, fastest, &mut handy())
    }

    fn run_on(motion: Motion, per_minute: f64, fastest: f64, toy: &mut SimToy) -> Report {
        let r = trial(
            motion,
            stepped(strokes(per_minute)),
            60.0 / per_minute,
            fastest,
            12.0,
            toy,
        );
        println!(
            "{per_minute:>4}/min, toy {fastest}/min, {:<6} lag {:>4.0} ms  error {:.3}  coverage {:.2}  tempo {:.2}  stalls {:.3}  {:>4.1} commands/s",
            format!("{motion:?}"), r.lag_ms, r.error, r.coverage, r.tempo, r.stalls, r.per_second
        );
        r
    }

    /// Moving, then stopping: the toy stays where it was going, though it
    /// keeps going past a position unless told otherwise.
    #[test]
    fn simulated_toy_stays_put_after_the_input_stops() {
        for motion in [Motion::Follow, Motion::Rhythm] {
            let mut toy = handy();
            let input = |t: f64| {
                if t < 3.0 {
                    strokes(30.0)(t * 0.9)
                } else {
                    strokes(30.0)(2.7)
                }
            };
            let mut p = build(motion, StrokerSettings::default());
            let mut out = [None];
            let mut at_rest = Vec::new();
            for i in 0..(10.0 / TICK) as usize {
                let t = i as f64 * TICK;
                let mut events = Vec::new();
                p.tick(
                    &[Signal::Float(input(t))],
                    TICK as f32,
                    &mut out,
                    &mut events,
                );
                for (pos, secs) in commands(&events) {
                    toy.send(pos, secs);
                }
                toy.advance(TICK);
                if t > 4.0 {
                    at_rest.push(toy.position);
                }
            }
            let target = input(5.0);
            let furthest = at_rest
                .iter()
                .map(|p| (p - target).abs())
                .fold(0.0, f64::max);
            // A little past, until the hold arrives; without it, to the end
            assert!(
                furthest < 0.1,
                "{motion:?} drifted {furthest} from {target}"
            );
        }
    }

    /// Slow strokes, which Rhythm follows too: the toy is sent the newest
    /// command 10 times a second, and still never stops and starts.
    #[test]
    fn simulated_toy_follow_moves_without_stutter() {
        for per_minute in [10.0, 20.0, 40.0, 90.0] {
            let follow = run(Motion::Follow, per_minute, 300.0);
            let rhythm = run(Motion::Rhythm, per_minute, 300.0);
            let most = if per_minute < 60.0 { 0.02 } else { 0.05 };
            assert!(follow.stalls < most, "{per_minute}/min {follow:?}");
            assert!(rhythm.stalls < 0.02, "{per_minute}/min {rhythm:?}");
            assert!(follow.coverage > 0.95, "{per_minute}/min {follow:?}");
        }
    }

    /// Run with --nocapture to see how Follow and Rhythm compare.
    #[test]
    fn simulated_toy_rhythm_strokes_without_stutter() {
        for per_minute in [40.0, 90.0, 150.0, 240.0] {
            let follow = run(Motion::Follow, per_minute, 300.0);
            let rhythm = run(Motion::Rhythm, per_minute, 300.0);
            assert!(rhythm.stalls < 0.01, "{per_minute}/min {rhythm:?}");
            assert!(rhythm.coverage > 0.95, "{per_minute}/min");
            assert!(rhythm.lag_ms <= follow.lag_ms, "{per_minute}/min");
            assert!(rhythm.per_second < follow.per_second, "{per_minute}/min");
        }
    }

    /// On a toy that stops where it's sent. The Handy 2 (through Buttplug)
    /// keeps going past each end until the next command, which at this
    /// tempo comes too late to keep the strokes short.
    #[test]
    fn simulated_toy_rhythm_keeps_the_tempo_when_too_fast() {
        let stops = || SimToy {
            keeps_going: false,
            ..handy()
        };
        // Input at twice what the toy is allowed
        let follow = run_on(Motion::Follow, 240.0, 120.0, &mut stops());
        let rhythm = run_on(Motion::Rhythm, 240.0, 120.0, &mut stops());
        assert!((rhythm.tempo - 1.0).abs() < 0.1, "{rhythm:?}");
        // Half the stroke: what the toy's speed allows at that tempo
        assert!(
            rhythm.coverage > 0.4 && rhythm.coverage < 0.65,
            "{rhythm:?}"
        );
        assert!(rhythm.error < follow.error, "{rhythm:?} {follow:?}");
    }
}
