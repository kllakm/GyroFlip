export type ActivationMode = 'hold' | 'toggle';

export type ActivationInput =
  | 'lt'
  | 'rt'
  | 'lb'
  | 'rb'
  | 'l3'
  | 'r3'
  | 'm1'
  | 'm2'
  | 'always';

export type RawSampleFormat = 'u8' | 'i8' | 'u16_le' | 'i16_le' | 'u16_be' | 'i16_be';

export interface HidCalibration {
  calibrated: boolean;
  device_path: string;
  vendor_id: number;
  product_id: number;
  usage_page: number;
  usage: number;
  report_id: number;
  byte_offset: number;
  format: RawSampleFormat;
  center_raw: number;
  up_raw: number;
  invert_raw_sign: boolean;
}

export interface AppConfig {
  enabled: boolean;
  activation_mode: ActivationMode;
  activation_input: ActivationInput;
  trigger_threshold: number;
  start_with_windows: boolean;
  start_minimized: boolean;
  minimize_to_tray: boolean;
  auto_hidhide: boolean;
  mouse_like_gyro: boolean;
  onboarding_completed: boolean;
  space_station_path: string;
  calibration: HidCalibration;
}

export interface EngineTelemetry {
  connected_physical: boolean;
  vigem_connected: boolean;
  hid_connected: boolean;
  hidhide_active: boolean;
  activation_active: boolean;
  toggle_latched: boolean;
  combined_rx: number;
  combined_ry: number;
  raw_stick_y: number;
  gyro_y: number;
  output_ry: number;
  buttons_mask: number;
  virtual_slot: number | null;
  poll_hz: number;
  status_text: string;
  error_text: string | null;
}

export type CalibrationStage =
  | 'idle'
  | 'sampling_center'
  | 'waiting_for_up'
  | 'sampling_up'
  | 'completed'
  | 'failed';

export interface ServiceStatusInfo {
  installed: boolean;
  running: boolean;
  disabled: boolean;
}

export interface CalibrationStatus {
  stage: CalibrationStage;
  progress: number;
  message: string;
  candidate_count: number;
  result: HidCalibration | null;
}
