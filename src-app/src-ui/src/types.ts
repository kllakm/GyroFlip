export type ControllerKey =
  | 'up' | 'right' | 'down' | 'left'
  | 'a' | 'b' | 'select' | 'x' | 'y' | 'start'
  | 'lb' | 'rb' | 'lt' | 'rt' | 'l3' | 'r3'
  | 'c' | 'z' | 'm1' | 'm2' | 'm3' | 'm4'
  | 'lm' | 'rm' | 'fn' | 'turbo' | 'home';

export type ShiftMode = 'hold' | 'toggle';

export type ButtonAction =
  | { kind: 'standard' }
  | { kind: 'remap'; value: ControllerKey }
  | { kind: 'macro' }
  | { kind: 'keyboardMouse' }
  | { kind: 'shiftLayer'; value: { layer: number; mode: ShiftMode } }
  | { kind: 'unknown'; value: number };

export type TurboMode = 'whileHeld' | 'toggle';

export interface TurboConfig {
  frequency: number;
  mode: TurboMode;
}

export interface ButtonBinding {
  action: ButtonAction;
  turbo: TurboConfig | null;
}

export type StickCurve = 'standard' | 'instant' | 'delay' | 'custom';

export interface CurvePoint {
  x: number;
  y: number;
}

export type ProtocolDialect = 'legacy' | 'gpa6';

export interface ProtocolVersions {
  global: number;
  mapping: number;
  lighting: number;
}

export interface DeviceCapabilities {
  dialect: ProtocolDialect;
  supportsHwGyroInvert: boolean;
  supportsHwGyroMouse: boolean;
  supportsGyroFourKeys: boolean;
  supportsStickInvert: boolean;
  supportsTriggerZones: boolean;
  supportsLayers: boolean;
}

export interface GyroGateKey {
  key: ControllerKey;
  activation: GyroActivation;
}

export interface StickSettings {
  curve: StickCurve;
  dead_zone: number;
  outer_dead_zone: number;
  point1: CurvePoint;
  point2: CurvePoint;
  circular: boolean;
  is_stick: boolean;
  bank: number[];
  invert_x?: boolean;
  invert_y?: boolean;
}

export interface TriggerTravel {
  start: number;
  end: number;
}

export type GyroTarget = 'off' | 'leftStick' | 'rightStick' | 'mouse';
export type GyroActivation = 'hold' | 'toggle';

export interface GyroCurveSettings {
  start_x: number;
  end_x: number;
  end_y: number;
  count: number;
  p1: [number, number];
  p2: [number, number];
}

export interface GyroSettings {
  target: GyroTarget;
  enable_key: ControllerKey | null;
  activation: GyroActivation;
  dead_zone: number;
  sensitivity_x: number;
  sensitivity_y: number;
  second_key: ControllerKey | null;
  invert_x?: boolean;
  invert_y?: boolean;
  extra_keys?: GyroGateKey[];
  mouse_margin?: number;
  curve?: GyroCurveSettings | null;
}

export interface AppUpdateDto {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  downloadUrl: string | null;
  releaseNotes: string;
}

export interface GripMotor {
  enabled: boolean;
  minimum: number;
  maximum: number;
  scale: number;
}

export interface GripVibration {
  enabled: boolean;
  left: GripMotor;
  right: GripMotor;
}

export interface TriggerGear {
  minimum: number;
  maximum: number;
  filter: number;
  scale: number;
}

export interface TriggerVibration {
  enabled: boolean;
  left: TriggerGear;
  right: TriggerGear;
}

export type LightingEffect =
  | 'steady' | 'breathing' | 'strobe' | 'gradient' | 'rainbowFade'
  | 'flow' | 'comet' | 'scanner' | 'fire' | 'off' | 'factory';

export type FlowDirection = 'left' | 'right';

export interface LightingDto {
  valid: boolean;
  effect: LightingEffect;
  brightness: number;
  speedLevel: number;
  direction: FlowDirection;
  colors: string[];
  gripSync: boolean;
  ledCount: number;
  previewFrames: string[][];
}

export type MacroPlayback = 'once' | 'whileHeld' | 'toggle';
export type MacroEvent = 'press' | 'release';

export interface MacroStep {
  key: ControllerKey;
  event: MacroEvent;
  delay: number;
}

export interface Macro {
  trigger: ControllerKey;
  playback: MacroPlayback;
  repeat_interval: number;
  name: string;
  steps: MacroStep[];
}

export type MouseBtn = 'left' | 'right' | 'middle' | 'back' | 'forward';
export type ScrollDir = 'up' | 'down' | 'left' | 'right';

export type HostAction =
  | { kind: 'key'; vk: number; label: string }
  | { kind: 'mouseButton'; button: MouseBtn }
  | { kind: 'scroll'; direction: ScrollDir };

export type HostStickMode =
  | { mode: 'off' }
  | { mode: 'mouse'; speed: number; deadZone: number }
  | { mode: 'wasd'; deadZone: number }
  | { mode: 'arrows'; deadZone: number }
  | { mode: 'scroll'; speed: number; deadZone: number };

export type GyroTurnAxis = 'yaw' | 'roll' | 'both';

export interface HostGyroMouse {
  enabled: boolean;
  configured?: boolean;
  enableKey: ControllerKey | null;
  secondKey: ControllerKey | null;
  activation: GyroActivation;
  sensitivityX: number;
  sensitivityY: number;
  deadZone: number;
  turnAxis: GyroTurnAxis;
  invertX: boolean;
  invertY: boolean;
}

export interface ProfileHostMappings {
  profileName?: string | null;
  buttons: Partial<Record<ControllerKey, HostAction>>;
  leftStick: HostStickMode;
  rightStick: HostStickMode;
  gyroMouse: HostGyroMouse;
}

export interface ProfileDto {
  index: number;
  name: string;
  layout: string;
  layoutSupported: boolean;
  dataVersion: number;
  isFactoryDefault: boolean;
  bindings: Record<ControllerKey, ButtonBinding>;
  shiftLayers?: Record<ControllerKey, ButtonBinding>[];
  leftStick: StickSettings;
  rightStick: StickSettings;
  leftTrigger: TriggerTravel;
  rightTrigger: TriggerTravel;
  gyro: GyroSettings;
  gripVibration: GripVibration;
  triggerVibration: TriggerVibration;
  lighting: LightingDto;
  macros: Macro[];
  hostMappings: ProfileHostMappings;
  customFirmwareActive: boolean;
}

export interface DeviceInfo {
  device_type: number;
  connect_byte: number;
  battery_level: number;
  battery_state: 'Discharging' | 'Charging' | 'Full' | 'Unknown';
  firmware: string | null;
  receiver_firmware: string | null;
  si_firmware: string | null;
  trigger_firmware: string | null;
  screen_firmware: string | null;
  adc_firmware: string | null;
  rf_firmware: string | null;
  gpa6?: boolean;
  firmware_raw?: number;
  features?: number;
  protocol_versions?: ProtocolVersions | null;
}

export type DeviceFeature =
  | 'FastProfileSwap' | 'XboxHomeButton' | 'MotionDebounce' | 'Turbo'
  | 'JoystickDebounce' | 'JoystickAutoCalibration' | 'JoystickRebound'
  | 'ScreenStatusBar' | 'ScreenOff' | 'Audio';

export interface HardwareStatus {
  supported: DeviceFeature[];
  enabled: DeviceFeature[];
  sleep_minutes: number;
  report_rate: number;
  joystick_precision: number;
  joystick_sensitivity: number;
}

export interface DataReportStatus {
  controller_data: boolean;
  raw_input_stream: boolean;
  keyboard_data: boolean;
  mouse_data: boolean;
  third_party_control: boolean;
  controlled_by: string;
}

export interface TriggerHapticModes {
  leftMode: number;
  rightMode: number;
  available: boolean;
}

export interface DeviceStateDto {
  connected: boolean;
  connectionKind: string | null;
  info: DeviceInfo | null;
  uid: string | null;
  nickname: string | null;
  hardware: HardwareStatus | null;
  dataReport: DataReportStatus | null;
  triggerHaptics: TriggerHapticModes | null;
  activeProfile: number;
  switchModeActive: boolean;
  profiles: ProfileDto[];
  hostEngineActive: boolean;
  customFirmwareDetected: boolean;
  capabilities: DeviceCapabilities;
  lastAutoBackup: string | null;
  error: string | null;
}

export interface InputState {
  buttons: ControllerKey[];
  left_stick: [number, number];
  right_stick: [number, number];
  left_trigger: number;
  right_trigger: number;
  gyro: [number, number, number];
  accel: [number, number, number];
}

export interface XInputStateDto {
  slot: number;
  buttons: ControllerKey[];
  leftStick: [number, number];
  rightStick: [number, number];
  leftTrigger: number;
  rightTrigger: number;
}

export interface LiveInputDto {
  active: boolean;
  hz: number;
  xinputHz: number;
  state: InputState;
  mappedOutput: XInputStateDto | null;
}

export interface BackupInfoDto {
  filename: string;
  created: string;
  model: string;
  firmware: string | null;
  profileNames: string[];
}

export interface LibraryEntryDto {
  id: string;
  name: string;
  saved: string;
  deviceType: number;
  isXmul: boolean;
}

export interface SwapLibraryResultDto {
  device: DeviceStateDto;
  library: LibraryEntryDto[];
  archivedDisplaced: string | null;
}

export interface ImportBundleResultDto {
  imported: number;
  skipped: number;
  library: LibraryEntryDto[];
}

export interface FirmwareComponentDto {
  chip: string;
  label: string;
  installed: string | null;
  latest: string;
  notes: string;
  isNewer: boolean;
}

export interface FirmwareCheckDto {
  desktop: FirmwareComponentDto[];
  webApp: FirmwareComponentDto[];
  note: string;
}

export type FirmwarePhaseKind =
  | 'si'
  | 'rf'
  | 'main'
  | 'receiver'
  | 'rollbackMain'
  | 'rollbackSi';

export interface KitVerificationDto {
  kitDir: string;
  ready: boolean;
  rollbackReady: boolean;
  missing: string[];
  verifiedCount: number;
  totalCount: number;
}

export interface UsbInventoryDto {
  vaderCount: number;
  br23Present: boolean;
  switchPresent: boolean;
  mhDfuPresent: boolean;
}

export interface FirmwarePhasePlanDto {
  kind: FirmwarePhaseKind;
  label: string;
  chipModule: number;
  chipType: number;
  assetRelPath: string;
  expectedSha256: string;
  targetVersion: string;
  skipped: boolean;
  reason: string;
}

export interface FirmwareWizardStatusDto {
  connected: boolean;
  isCable: boolean;
  isReceiver: boolean;
  isAdmin: boolean;
  info: DeviceInfo | null;
  usb: UsbInventoryDto;
  kit: KitVerificationDto;
  controllerPlan: FirmwarePhasePlanDto[];
  controllerPlanError: string | null;
  receiverPlan: FirmwarePhasePlanDto[];
  receiverPlanError: string | null;
  canRollbackMain: boolean;
  rollbackMainReason: string | null;
  canRollbackSi: boolean;
  rollbackSiReason: string | null;
}

export interface FirmwareProgressDto {
  busy: boolean;
  operation: string;
  stage: string;
  percent: number;
  currentPhase: string | null;
  message: string;
  logLines: string[];
  error: string | null;
  wroteToFlash: boolean;
  recoveryHint: string | null;
  done: boolean;
}

export const KEY_LABELS: Record<ControllerKey, string> = {
  up: 'D-Pad Up',
  right: 'D-Pad Right',
  down: 'D-Pad Down',
  left: 'D-Pad Left',
  a: 'A',
  b: 'B',
  select: 'View',
  x: 'X',
  y: 'Y',
  start: 'Menu',
  lb: 'LB',
  rb: 'RB',
  lt: 'LT',
  rt: 'RT',
  l3: 'L3',
  r3: 'R3',
  c: 'C',
  z: 'Z',
  m1: 'M1',
  m2: 'M2',
  m3: 'M3',
  m4: 'M4',
  lm: 'LM',
  rm: 'RM',
  fn: 'Fn',
  turbo: 'Turbo',
  home: 'Home',
};

export const REMAP_TARGETS: ControllerKey[] = [
  'a', 'b', 'x', 'y', 'lb', 'rb', 'lt', 'rt',
  'l3', 'r3', 'up', 'down', 'left', 'right', 'select', 'start',
];

export const GYRO_ENABLE_KEYS: ControllerKey[] = [
  'lt', 'rt', 'lb', 'rb', 'lm', 'rm',
  'm1', 'm2', 'm3', 'm4', 'c', 'z',
  'l3', 'r3', 'a', 'b', 'x', 'y',
  'up', 'down', 'left', 'right',
];

export const ALL_REMAPPABLE: ControllerKey[] = [
  'm1', 'm2', 'm3', 'm4', 'lm', 'rm', 'c', 'z',
  'a', 'b', 'x', 'y', 'lb', 'rb', 'lt', 'rt',
  'l3', 'r3', 'up', 'down', 'left', 'right', 'select', 'start',
];

export const FEATURE_LABELS: Record<DeviceFeature, string> = {
  FastProfileSwap: 'Quick profile switching',
  XboxHomeButton: 'Xbox Home button',
  MotionDebounce: 'Gyro debounce',
  Turbo: 'Turbo button',
  JoystickDebounce: 'Stick debounce',
  JoystickAutoCalibration: 'Stick auto-calibration',
  JoystickRebound: 'Stick snap-back filter',
  ScreenStatusBar: 'Screen status bar always on',
  ScreenOff: 'Screen off',
  Audio: 'Audio',
};

export const SLEEP_CHOICES = [
  { value: 1, label: '1 minute' },
  { value: 5, label: '5 minutes' },
  { value: 15, label: '15 minutes' },
  { value: 60, label: '1 hour' },
  { value: 180, label: '3 hours' },
  { value: 0, label: 'Never' },
];

export const PRECISION_CHOICES = [
  { code: 1, label: '8 bit' },
  { code: 4, label: '9 bit' },
  { code: 2, label: '10 bit' },
  { code: 5, label: '11 bit' },
  { code: 3, label: '12 bit' },
];

export const SENSITIVITY_CHOICES = [
  { value: 14, label: 'Fast' },
  { value: 17, label: 'Medium' },
  { value: 19, label: 'Slow' },
];

export const WINDOWS_VK_KEYS: { vk: number; label: string }[] = [
  { vk: 0x20, label: 'Space' },
  { vk: 0x0D, label: 'Enter' },
  { vk: 0x1B, label: 'Escape' },
  { vk: 0x09, label: 'Tab' },
  { vk: 0x08, label: 'Backspace' },
  { vk: 0x10, label: 'Shift' },
  { vk: 0x11, label: 'Ctrl' },
  { vk: 0x12, label: 'Alt' },
  { vk: 0x26, label: 'Arrow Up' },
  { vk: 0x28, label: 'Arrow Down' },
  { vk: 0x25, label: 'Arrow Left' },
  { vk: 0x27, label: 'Arrow Right' },
  { vk: 0x2E, label: 'Delete' },
  { vk: 0x24, label: 'Home' },
  { vk: 0x23, label: 'End' },
  { vk: 0x21, label: 'Page Up' },
  { vk: 0x22, label: 'Page Down' },
  ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'.split('').map((ch) => ({
    vk: ch.charCodeAt(0),
    label: ch,
  })),
  ...'0123456789'.split('').map((ch) => ({
    vk: ch.charCodeAt(0),
    label: ch,
  })),
  ...Array.from({ length: 12 }, (_, i) => ({
    vk: 0x70 + i,
    label: `F${i + 1}`,
  })),
];
