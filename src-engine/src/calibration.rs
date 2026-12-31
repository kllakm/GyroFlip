use crate::config::{HidCalibration, RawSampleFormat};
use crate::hid_reader::{decode_sample, enumerate_hid_candidates, HidDeviceInfo, HidStream};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStage {
    Idle,
    SamplingCenter,
    WaitingForUp,
    SamplingUp,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationStatus {
    pub stage: CalibrationStage,
    pub progress: f32,
    pub message: String,
    pub candidate_count: usize,
    pub result: Option<HidCalibration>,
}

impl Default for CalibrationStatus {
    fn default() -> Self {
        Self {
            stage: CalibrationStage::Idle,
            progress: 0.0,
            message: "Ready to calibrate raw right thumbstick Y-axis.".to_string(),
            candidate_count: 0,
            result: None,
        }
    }
}

pub struct CalibrationWizard {
    pub status: Arc<Mutex<CalibrationStatus>>,
    center_snapshots: Arc<Mutex<Vec<(HidDeviceInfo, HashMap<u8, Vec<Vec<u8>>>)>>>,
}

impl CalibrationWizard {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(CalibrationStatus::default())),
            center_snapshots: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn start_center_capture(&self) {
        let status = self.status.clone();
        let snapshots = self.center_snapshots.clone();
        std::thread::spawn(move || {
            let candidates = enumerate_hid_candidates();
            let mut streams: Vec<HidStream> = candidates
                .into_iter()
                .filter_map(|info| HidStream::open(info).ok())
                .collect();

            {
                let mut st = status.lock();
                st.stage = CalibrationStage::SamplingCenter;
                st.progress = 0.05;
                st.candidate_count = streams.len();
                st.result = None;
                st.message = format!(
                    "Keep right stick centered... (scanning {} HID interfaces)",
                    streams.len()
                );
            }

            if streams.is_empty() {
                let mut st = status.lock();
                st.stage = CalibrationStage::Failed;
                st.message = "No readable HID interfaces found. Ensure Vader 5 Pro is connected.".to_string();
                return;
            }

            let mut collected: Vec<HashMap<u8, Vec<Vec<u8>>>> =
                vec![HashMap::new(); streams.len()];
            let start = Instant::now();
            let duration = Duration::from_millis(1200);

            while start.elapsed() < duration {
                for (idx, stream) in streams.iter_mut().enumerate() {
                    if let Some(rep) = stream.poll_latest() {
                        if !rep.is_empty() {
                            collected[idx].entry(rep[0]).or_default().push(rep);
                        }
                    }
                }
                let p = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0);
                status.lock().progress = p;
                std::thread::sleep(Duration::from_millis(4));
            }

            let mut saved = Vec::new();
            for (stream, map) in streams.into_iter().zip(collected.into_iter()) {
                if !map.is_empty() {
                    saved.push((stream.info.clone(), map));
                }
            }
            *snapshots.lock() = saved;

            let mut st = status.lock();
            if snapshots.lock().is_empty() {
                st.stage = CalibrationStage::Failed;
                st.message = "No HID input reports received while centered. Try waking the controller (move a stick slightly then center).".to_string();
            } else {
                st.stage = CalibrationStage::WaitingForUp;
                st.progress = 1.0;
                st.message = "Center captured! Now push the right stick STRAIGHT UP and click 'Capture Up'.".to_string();
            }
        });
    }

    pub fn start_up_capture<F>(&self, on_complete: F)
    where
        F: FnOnce(HidCalibration) + Send + 'static,
    {
        let status = self.status.clone();
        let snapshots = self.center_snapshots.clone();
        std::thread::spawn(move || {
            let center_data = snapshots.lock().clone();
            if center_data.is_empty() {
                let mut st = status.lock();
                st.stage = CalibrationStage::Failed;
                st.message = "Center baseline missing. Run Step 1 first.".to_string();
                return;
            }

            let mut streams: Vec<(HidDeviceInfo, HidStream, HashMap<u8, Vec<Vec<u8>>>)> = center_data
                .into_iter()
                .filter_map(|(info, map)| {
                    HidStream::open(info.clone()).ok().map(|s| (info, s, map))
                })
                .collect();

            {
                let mut st = status.lock();
                st.stage = CalibrationStage::SamplingUp;
                st.progress = 0.05;
                st.message = "Hold right stick STRAIGHT UP...".to_string();
            }

            let mut up_collected: Vec<HashMap<u8, Vec<Vec<u8>>>> =
                vec![HashMap::new(); streams.len()];
            let start = Instant::now();
            let duration = Duration::from_millis(1400);

            while start.elapsed() < duration {
                for (idx, (_, stream, _)) in streams.iter_mut().enumerate() {
                    if let Some(rep) = stream.poll_latest() {
                        if !rep.is_empty() {
                            up_collected[idx].entry(rep[0]).or_default().push(rep);
                        }
                    }
                }
                let p = (start.elapsed().as_secs_f32() / duration.as_secs_f32()).min(1.0);
                status.lock().progress = p;
                std::thread::sleep(Duration::from_millis(4));
            }

            let mut best_score = 0.0f64;
            let mut best_cal: Option<HidCalibration> = None;

            let formats = [
                RawSampleFormat::I16Le,
                RawSampleFormat::U16Le,
                RawSampleFormat::I16Be,
                RawSampleFormat::U16Be,
                RawSampleFormat::I8,
                RawSampleFormat::U8,
            ];

            for ((info, _, center_map), up_map) in streams.into_iter().zip(up_collected.into_iter()) {
                for (report_id, center_reps) in center_map {
                    let Some(up_reps) = up_map.get(&report_id) else {
                        continue;
                    };
                    if center_reps.is_empty() || up_reps.is_empty() {
                        continue;
                    }
                    let min_len = center_reps[0].len().min(up_reps[0].len());
                    for offset in 1..min_len {
                        for &fmt in &formats {
                            let c_vals: Vec<i32> = center_reps
                                .iter()
                                .filter_map(|r| decode_sample(r, offset, fmt))
                                .collect();
                            let u_vals: Vec<i32> = up_reps
                                .iter()
                                .filter_map(|r| decode_sample(r, offset, fmt))
                                .collect();
                            if c_vals.is_empty() || u_vals.is_empty() {
                                continue;
                            }
                            let c_mean = c_vals.iter().map(|&v| v as f64).sum::<f64>() / c_vals.len() as f64;
                            let u_mean = u_vals.iter().map(|&v| v as f64).sum::<f64>() / u_vals.len() as f64;

                            let c_var = c_vals
                                .iter()
                                .map(|&v| (v as f64 - c_mean).abs())
                                .sum::<f64>()
                                / c_vals.len() as f64;
                            let u_var = u_vals
                                .iter()
                                .map(|&v| (v as f64 - u_mean).abs())
                                .sum::<f64>()
                                / u_vals.len() as f64;
                            let delta = (u_mean - c_mean).abs();

                            // Must have moved significantly, been stable when centered & held up,
                            // and have a plausible stick-center resting value
                            let is_16bit = matches!(
                                fmt,
                                RawSampleFormat::I16Le
                                    | RawSampleFormat::U16Le
                                    | RawSampleFormat::I16Be
                                    | RawSampleFormat::U16Be
                            );
                            let center_plausible = match fmt {
                                RawSampleFormat::I16Le | RawSampleFormat::I16Be => c_mean.abs() < 4500.0,
                                RawSampleFormat::U16Le | RawSampleFormat::U16Be => (c_mean - 32768.0).abs() < 4500.0,
                                RawSampleFormat::I8 => c_mean.abs() < 30.0,
                                RawSampleFormat::U8 => (c_mean - 128.0).abs() < 30.0,
                            };
                            let min_delta = if is_16bit { 8000.0 } else { 50.0 };
                            if !center_plausible || delta < min_delta || c_var > delta * 0.15 || u_var > delta * 0.25 {
                                continue;
                            }

                            // Prefer 16-bit formats and vendor usage pages (0xFF00+) when tied
                            let resolution_bonus = if is_16bit { 2.0 } else { 1.0 };
                            let vendor_bonus = if info.usage_page >= 0xFF00 { 1.25 } else { 1.0 };
                            let score = (delta / (1.0 + c_var)) * resolution_bonus * vendor_bonus;

                            if score > best_score {
                                best_score = score;
                                let center_raw = c_mean.round() as i32;
                                let up_raw = u_mean.round() as i32;
                                best_cal = Some(HidCalibration {
                                    calibrated: true,
                                    device_path: info.path.clone(),
                                    vendor_id: info.vendor_id,
                                    product_id: info.product_id,
                                    usage_page: info.usage_page,
                                    usage: info.usage,
                                    report_id,
                                    byte_offset: offset,
                                    format: fmt,
                                    center_raw,
                                    up_raw,
                                    invert_raw_sign: up_raw < center_raw,
                                });
                            }
                        }
                    }
                }
            }

            let mut st = status.lock();
            if let Some(cal) = best_cal {
                st.stage = CalibrationStage::Completed;
                st.progress = 1.0;
                st.message = format!(
                    "Calibrated! VID:{:04X} PID:{:04X} Report:0x{:02X} Offset:{} ({:?})",
                    cal.vendor_id, cal.product_id, cal.report_id, cal.byte_offset, cal.format
                );
                st.result = Some(cal.clone());
                on_complete(cal);
            } else {
                st.stage = CalibrationStage::Failed;
                st.progress = 0.0;
                st.message = "Could not detect a clear stick Y-axis delta. Ensure right stick was pushed straight up.".to_string();
            }
        });
    }
}
