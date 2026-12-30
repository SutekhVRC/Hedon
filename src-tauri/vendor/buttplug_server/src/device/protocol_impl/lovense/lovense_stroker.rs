// Buttplug Rust Source Code File - See https://buttplug.io for more info.
//
// Copyright 2016-2026 Nonpolynomial Labs LLC. All rights reserved.
//
// Licensed under the BSD 3-Clause license. See LICENSE file in the project root
// for full license information.

use crate::device::{
  hardware::{Hardware, HardwareCommand, HardwareWriteCmd},
  protocol::{ProtocolHandler, ProtocolKeepaliveStrategy},
};
use buttplug_core::{errors::ButtplugDeviceError, message::InputReadingV4, util::async_manager};
use buttplug_server_device_config::Endpoint;
use futures::future::BoxFuture;
use std::{
  sync::{Arc, Mutex},
  time::Duration,
};
use uuid::{Uuid, uuid};

const LOVENSE_STROKER_PROTOCOL_UUID: Uuid = uuid!("a97fc354-5561-459a-bc62-110d7c2868ac");

/// Where the device is asked to go. Hedon: one lock, so a stop can't
/// land between the updater reading the goal and moving, and send it back
/// towards an older goal.
#[derive(Default)]
struct Goal {
  position: u32,
  duration: u32,
  /// Stopped: stay where the updater last sent it.
  stop: bool,
}

impl Goal {
  /// The goal's (position, duration) for the updater, which last sent
  /// `current`. After a stop, that's where it stays.
  fn take(&mut self, current: u32) -> (u32, u32) {
    if self.stop {
      self.stop = false;
      self.position = current;
      self.duration = 0;
    }
    (self.position, self.duration)
  }
}

/// What a stop sends, besides holding the position updater where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StrokerStop {
  /// `Mply:0:0;`, the range zeroed (the Solace)
  MplyZeroRange,
  /// Nothing. Hedon: the Solace Pro stops when the position updates do,
  /// and `Mply:0:0;` or `Mply:0:20;` would set it stroking on its own
  Hold,
}

/// The oscillate command: `Mply:<speed>:<range>;`. A stop zeroes the range
/// when `zero_range`.
fn mply(speed: u32, zero_range: bool) -> String {
  format!(
    "Mply:{}:{};",
    speed,
    if speed == 0 && zero_range { 0 } else { 20 }
  )
}

struct LovenseStrokerState {
  goal: Mutex<Goal>,
}

impl LovenseStrokerState {
  fn new() -> Self {
    Self {
      goal: Mutex::new(Goal::default()),
    }
  }
}

pub struct LovenseStroker {
  state: Arc<LovenseStrokerState>,
  stop: StrokerStop,
}

impl LovenseStroker {
  pub fn new(hardware: Arc<Hardware>, stop: StrokerStop) -> Self {
    let state = Arc::new(LovenseStrokerState::new());
    buttplug_core::spawn!(
      "LovenseStroker update linear movement",
      update_linear_movement(hardware.clone(), state.clone(),)
    );
    Self { state, stop }
  }
}

impl ProtocolHandler for LovenseStroker {
  fn keepalive_strategy(&self) -> ProtocolKeepaliveStrategy {
    super::keepalive_strategy()
  }

  fn handle_hw_position_with_duration_cmd(
    &self,
    _feature_index: u32,
    _feature_id: Uuid,
    position: u32,
    duration: u32,
  ) -> Result<Vec<HardwareCommand>, ButtplugDeviceError> {
    *self.state.goal.lock().unwrap() = Goal {
      position,
      duration,
      stop: false,
    };
    Ok(vec![])
  }

  fn handle_battery_level_cmd(
    &self,
    device_index: u32,
    device: Arc<Hardware>,
    feature_index: u32,
    feature_id: Uuid,
  ) -> BoxFuture<'static, Result<InputReadingV4, ButtplugDeviceError>> {
    super::handle_battery_level_cmd(device_index, device, feature_index, feature_id)
  }

  fn handle_output_oscillate_cmd(
    &self,
    _feature_index: u32,
    feature_id: Uuid,
    speed: u32,
  ) -> Result<Vec<HardwareCommand>, ButtplugDeviceError> {
    if speed == 0 {
      self.state.goal.lock().unwrap().stop = true;
      if self.stop == StrokerStop::Hold {
        return Ok(vec![]);
      }
    }
    let zero_range = self.stop == StrokerStop::MplyZeroRange;
    Ok(vec![
      HardwareWriteCmd::new(
        &[feature_id],
        Endpoint::Tx,
        mply(speed, zero_range).into_bytes(),
        false,
      )
      .into(),
    ])
  }
}

async fn update_linear_movement(device: Arc<Hardware>, state: Arc<LovenseStrokerState>) {
  let mut last_goal_position = 0i32;
  let mut current_move_amount = 0i32;
  let mut current_position = 0i32;
  loop {
    // See if we've updated our goal position
    let (goal_position, duration) = state.goal.lock().unwrap().take(current_position as u32);
    let goal_position = goal_position as i32;
    // If we have and it's not the same, recalculate based on current status.
    if last_goal_position != goal_position {
      last_goal_position = goal_position;
      // We move every 100ms, so divide the movement into that many chunks.
      // If we're moving so fast it'd be under our 100ms boundary, just move in 1 step.
      let move_steps = (duration / 100).max(1);
      let distance = goal_position - current_position;
      current_move_amount = distance / move_steps as i32;
      if current_move_amount == 0 {
        current_move_amount = distance.signum();
      }
    }

    // If we aren't going anywhere, just pause then restart
    if current_position == last_goal_position {
      async_manager::sleep(Duration::from_millis(100)).await;
      continue;
    }

    // Update our position, make sure we don't overshoot
    current_position += current_move_amount;
    if current_move_amount < 0 {
      if current_position < last_goal_position {
        current_position = last_goal_position;
      }
    } else if current_position > last_goal_position {
      current_position = last_goal_position;
    }

    let lovense_cmd = format!("FSetSite:{current_position};");

    let hardware_cmd: HardwareWriteCmd = HardwareWriteCmd::new(
      &[LOVENSE_STROKER_PROTOCOL_UUID],
      Endpoint::Tx,
      lovense_cmd.into_bytes(),
      false,
    );
    if device.write_value(&hardware_cmd).await.is_err() {
      return;
    }
    async_manager::sleep(Duration::from_millis(100)).await;
  }
}

#[cfg(test)]
mod tests {
  use super::{Goal, mply};

  #[test]
  fn a_stop_stays_where_it_last_sent() {
    let mut goal = Goal {
      position: 80,
      duration: 500,
      stop: false,
    };
    assert_eq!(goal.take(10), (80, 500));
    // Stopped part way: there it stays, however often it's read
    goal.stop = true;
    assert_eq!(goal.take(40), (40, 0));
    assert_eq!(goal.take(40), (40, 0));
    // A new goal after the stop goes there
    goal = Goal {
      position: 90,
      duration: 200,
      stop: false,
    };
    assert_eq!(goal.take(40), (90, 200));
  }

  #[test]
  fn a_stop_zeroes_the_range() {
    assert_eq!(mply(0, true), "Mply:0:0;");
    assert_eq!(mply(0, false), "Mply:0:20;");
    assert_eq!(mply(10, true), "Mply:10:20;");
  }
}
