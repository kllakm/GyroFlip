import { invoke } from '@tauri-apps/api/core';
import type {
  AppUpdateDto,
  BackupInfoDto,
  DeviceFeature,
  DeviceStateDto,
  FirmwareCheckDto,
  FirmwareProgressDto,
  FirmwareWizardStatusDto,
  FlowDirection,
  ImportBundleResultDto,
  LibraryEntryDto,
  LightingEffect,
  LiveInputDto,
  ProfileDto,
  SwapLibraryResultDto,
} from './types';

export const api = {
  connectDevice: () => invoke<DeviceStateDto>('connect_device'),
  disconnectDevice: () => invoke<DeviceStateDto>('disconnect_device'),
  getDeviceState: () => invoke<DeviceStateDto>('get_device_state'),
  refreshProfiles: () => invoke<DeviceStateDto>('refresh_profiles'),
  activateProfile: (index: number) => invoke<DeviceStateDto>('activate_profile', { index }),
  commitProfile: (profile: ProfileDto) => invoke<DeviceStateDto>('commit_profile', { profile }),
  copyProfileSlot: (fromIndex: number, toIndex: number) =>
    invoke<DeviceStateDto>('copy_profile_slot', { fromIndex, toIndex }),
  resetProfile: (index: number) => invoke<DeviceStateDto>('reset_profile', { index }),
  copyToSwitchMode: (index: number, faceButtons: 'positions' | 'letters') =>
    invoke<void>('copy_to_switch_mode', { index, faceButtons }),
  setNickname: (name: string) => invoke<DeviceStateDto>('set_nickname', { name }),
  setSleepTime: (minutes: number) => invoke<DeviceStateDto>('set_sleep_time', { minutes }),
  setStickPrecision: (code: number) => invoke<DeviceStateDto>('set_stick_precision', { code }),
  setStickSensitivity: (value: number) => invoke<DeviceStateDto>('set_stick_sensitivity', { value }),
  setFeature: (feature: DeviceFeature, enabled: boolean) =>
    invoke<DeviceStateDto>('set_feature', { feature, enabled }),
  setThirdParty: (enabled: boolean) => invoke<DeviceStateDto>('set_third_party', { enabled }),
  setTriggerHapticMode: (side: 'left' | 'right', enabled: boolean) =>
    invoke<DeviceStateDto>('set_trigger_haptic_mode', { side, enabled }),
  rumbleTest: (gripLeft: number, gripRight: number, triggerLeft: number, triggerRight: number) =>
    invoke<void>('rumble_test', { gripLeft, gripRight, triggerLeft, triggerRight }),
  testMotors: (
    gripLeft: number,
    gripRight: number,
    triggerLeft: number,
    triggerRight: number,
    durationMs = 350
  ) =>
    invoke<void>('test_motors', {
      gripLeft,
      gripRight,
      triggerLeft,
      triggerRight,
      durationMs,
    }),
  setUiStream: (enabled: boolean) => invoke<void>('set_ui_stream', { enabled }),
  setGpa6RawStream: (enabled: boolean) => invoke<void>('set_gpa6_raw_stream', { enabled }),
  checkAppUpdate: () => invoke<AppUpdateDto>('check_app_update'),
  openExternalUrl: (url: string) => invoke<void>('open_external_url', { url }),
  getLiveInput: () => invoke<LiveInputDto>('get_live_input'),
  pollActiveProfile: () => invoke<number | null>('poll_active_profile'),
  previewLighting: (
    effect: LightingEffect,
    colors: string[],
    direction: FlowDirection,
    speedLevel: number,
    brightness: number
  ) =>
    invoke<string[][]>('preview_lighting', { effect, colors, direction, speedLevel, brightness }),
  createBackup: (label?: string) => invoke<BackupInfoDto>('create_backup', { label }),
  listBackups: () => invoke<BackupInfoDto[]>('list_backups'),
  restoreBackup: (filename: string, slots?: number[]) =>
    invoke<DeviceStateDto>('restore_backup', { filename, slots }),
  deleteBackup: (filename: string) => invoke<void>('delete_backup', { filename }),
  cleanupAutoBackups: () => invoke<number>('cleanup_auto_backups'),
  saveToLibrary: (index: number, customName?: string) =>
    invoke<LibraryEntryDto>('save_to_library', { index, customName }),
  saveDraftToLibrary: (profile: ProfileDto, customName?: string) =>
    invoke<LibraryEntryDto>('save_draft_to_library', { profile, customName }),
  listLibrary: () => invoke<LibraryEntryDto[]>('list_library'),
  previewLibraryEntry: (id: string) => invoke<ProfileDto>('preview_library_entry', { id }),
  renameLibraryEntry: (id: string, name: string) =>
    invoke<LibraryEntryDto>('rename_library_entry', { id, name }),
  duplicateLibraryEntry: (id: string) =>
    invoke<LibraryEntryDto>('duplicate_library_entry', { id }),
  swapLibraryIntoSlot: (id: string, targetIndex: number, autoArchiveDisplaced = true) =>
    invoke<SwapLibraryResultDto>('swap_library_into_slot', {
      id,
      targetIndex,
      autoArchiveDisplaced,
    }),
  swapOnboardSlots: (fromIndex: number, toIndex: number) =>
    invoke<DeviceStateDto>('swap_onboard_slots', { fromIndex, toIndex }),
  applyFromLibrary: (id: string, targetIndex: number) =>
    invoke<DeviceStateDto>('apply_from_library', { id, targetIndex }),
  deleteFromLibrary: (id: string) => invoke<void>('delete_from_library', { id }),
  exportLibraryBundle: (profileId?: string) =>
    invoke<string | null>('export_library_bundle', { profileId: profileId ?? null }),
  importLibraryJson: (jsonText: string) =>
    invoke<ImportBundleResultDto>('import_library_json', { jsonText }),
  checkFirmwareUpdates: () => invoke<FirmwareCheckDto>('check_firmware_updates'),
  inspectFirmwareWizard: () => invoke<FirmwareWizardStatusDto>('inspect_firmware_wizard'),
  getFirmwareProgress: () => invoke<FirmwareProgressDto>('get_firmware_progress'),
  prepareFirmwareKit: (localInstaller?: string) =>
    invoke<void>('prepare_firmware_kit', { localInstaller: localInstaller ?? null }),
  runFirmwareOperation: (operation: 'controller' | 'receiver' | 'rollback_main' | 'rollback_si') =>
    invoke<void>('run_firmware_operation', { operation }),
  restartAsAdministrator: () => invoke<void>('restart_as_administrator'),
};
