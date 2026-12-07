//! Portable timing profiles for the keyboard and touchscreen planner.

use anyhow::{Result, ensure};
use rand::{RngExt, rngs::SmallRng};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const TIMING_PROFILE_VERSION: u32 = 1;
const MAX_MEASUREMENT_MS: u64 = 10_000;
const MAX_MEASUREMENTS: u64 = 10_000_000;

#[cfg_attr(feature = "mcp", derive(schemars::JsonSchema))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputDevice {
    #[default]
    Mouse,
    Keyboard,
    Touch,
}

impl InputDevice {
    pub const ALL: [Self; 3] = [Self::Mouse, Self::Keyboard, Self::Touch];

    pub fn label(self) -> &'static str {
        match self {
            Self::Mouse => "Mouse",
            Self::Keyboard => "Keyboard",
            Self::Touch => "Touch",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Mouse => "mouse-model.json",
            Self::Keyboard => "keyboard-profile.json",
            Self::Touch => "touch-profile.json",
        }
    }
}

/// Sufficient statistics for a timing distribution, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    samples: u64,
    sum_ms: u64,
    squared_ms: u64,
}

impl Timing {
    pub fn record(&mut self, us: u64, min_ms: u64, max_ms: u64) {
        let ms = us.saturating_add(500) / 1_000;
        if (min_ms..=max_ms.min(MAX_MEASUREMENT_MS)).contains(&ms)
            && self.samples < MAX_MEASUREMENTS
        {
            self.samples += 1;
            self.sum_ms += ms;
            self.squared_ms += ms * ms;
        }
    }

    pub fn mean_ms(self) -> Option<f64> {
        (self.samples != 0).then(|| self.sum_ms as f64 / self.samples as f64)
    }

    pub fn sample_count(self) -> u64 {
        self.samples
    }

    pub fn stddev_ms(self) -> Option<f64> {
        self.mean_ms().map(|mean| {
            (self.squared_ms as f64 / self.samples as f64 - mean * mean)
                .max(0.0)
                .sqrt()
        })
    }

    fn validate(self) -> Result<()> {
        ensure!(
            self.samples <= MAX_MEASUREMENTS
                && self.sum_ms <= self.samples * MAX_MEASUREMENT_MS
                && self.squared_ms <= self.sum_ms * MAX_MEASUREMENT_MS
                && u128::from(self.sum_ms).pow(2)
                    <= u128::from(self.samples) * u128::from(self.squared_ms),
            "Invalid profile timing distribution"
        );
        Ok(())
    }

    pub(crate) fn sample(
        self,
        rng: &mut SmallRng,
        fallback: (u32, u32),
        bounds: (u32, u32),
    ) -> u32 {
        let Some(mean) = self.mean_ms() else {
            return rng.random_range(fallback.0..=fallback.1);
        };
        let variance = (self.squared_ms as f64 / self.samples as f64 - mean * mean).max(0.0);
        let radius = (variance * 3.0).sqrt();
        (mean + rng.random_range(-1.0..=1.0) * radius)
            .round()
            .clamp(f64::from(bounds.0), f64::from(bounds.1)) as u32
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimingProfile {
    pub profile_version: u32,
    pub device: InputDevice,
    pub collection_id: String,
    pub trained_unix_ms: u64,
    pub trial_ids: BTreeSet<String>,
    pub reaction: Timing,
    pub hold: Timing,
    pub gap: Timing,
    pub word_gap: Timing,
    pub frame: Timing,
}

impl TimingProfile {
    pub fn empty(device: InputDevice, collection_id: String) -> Self {
        Self {
            profile_version: TIMING_PROFILE_VERSION,
            device,
            collection_id,
            trained_unix_ms: 0,
            trial_ids: BTreeSet::new(),
            reaction: Timing::default(),
            hold: Timing::default(),
            gap: Timing::default(),
            word_gap: Timing::default(),
            frame: Timing::default(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.profile_version == TIMING_PROFILE_VERSION
                && matches!(self.device, InputDevice::Keyboard | InputDevice::Touch)
                && uuid::Uuid::parse_str(&self.collection_id).is_ok()
                && (3..=MAX_MEASUREMENTS as usize).contains(&self.trial_ids.len())
                && self
                    .trial_ids
                    .iter()
                    .all(|id| uuid::Uuid::parse_str(id).is_ok())
                && self.reaction.mean_ms().is_some(),
            "Invalid or unsupported timing profile"
        );
        for metric in [
            self.reaction,
            self.hold,
            self.gap,
            self.word_gap,
            self.frame,
        ] {
            metric.validate()?;
        }
        Ok(())
    }
}
