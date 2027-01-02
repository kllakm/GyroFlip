import React, { useCallback, useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  Activity,
  AlertTriangle,
  Battery,
  BookmarkPlus,
  Compass,
  Copy,
  Download,
  FolderOpen,
  Gamepad2,
  Lightbulb,
  Loader2,
  Minus,
  RefreshCw,
  RotateCcw,
  Save,
  Settings2,
  Sliders,
  Sparkles,
  Square,
  Vibrate,
  X,
  Zap,
} from 'lucide-react';
import appLogo from './assets/app-logo.png';
import { api } from './api';
import { ButtonsView } from './components/ButtonsView';
import { ControllerView } from './components/ControllerView';
import { FirmwareWizardModal } from './components/FirmwareWizardModal';
import { GyroView } from './components/GyroView';
import { LightingView } from './components/LightingView';
import { LiveTestView } from './components/LiveTestView';
import { MacrosView } from './components/MacrosView';
import { ProfileManagerModal } from './components/ProfileManagerModal';
import { SticksView } from './components/SticksView';
import { TriggersView } from './components/TriggersView';
import { VibrationView } from './components/VibrationView';
import type {
  AppUpdateDto,
  ControllerKey,
  DeviceStateDto,
  InputState,
  LiveInputDto,
  ProfileDto,
} from './types';

type TabId =
  | 'buttons' | 'sticks' | 'triggers' | 'gyro'
  | 'vibration' | 'lighting' | 'macros' | 'live' | 'controller';

const NAV_ITEMS: { id: TabId; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
  { id: 'buttons', label: 'Buttons', icon: Gamepad2 },
  { id: 'sticks', label: 'Sticks', icon: Sliders },
  { id: 'triggers', label: 'Triggers', icon: Zap },
  { id: 'gyro', label: 'Gyro', icon: Compass },
  { id: 'vibration', label: 'Vibration', icon: Vibrate },
  { id: 'lighting', label: 'Lighting', icon: Lightbulb },
  { id: 'macros', label: 'Macros', icon: Sparkles },
  { id: 'live', label: 'Live Test', icon: Activity },
  { id: 'controller', label: 'Controller', icon: Settings2 },
];

type ConfirmDialogState =
  | { kind: 'switchProfile'; targetIdx: number }
  | { kind: 'copyProfile'; sourceIdx: number; targetIdx: number }
  | { kind: 'resetProfile'; profileIdx: number };

export default function App() {
  const [device, setDevice] = useState<DeviceStateDto | null>(null);
  const [tab, setTab] = useState<TabId>('buttons');
  const [draft, setDraft] = useState<ProfileDto | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [connecting, setConnecting] = useState(false);
  const [live, setLive] = useState<LiveInputDto | null>(null);
  const [preferredMacroTrigger, setPreferredMacroTrigger] = useState<ControllerKey | null>(null);
  const [wizardOpen, setWizardOpen] = useState(false);
  const [libraryOpen, setLibraryOpen] = useState(false);
  const [windowVisible, setWindowVisible] = useState(() =>
    typeof document !== 'undefined' ? !document.hidden : true
  );
  const [confirmDialog, setConfirmDialog] = useState<ConfirmDialogState | null>(null);
  const [rawStreamOptIn, setRawStreamOptIn] = useState(false);
  const [appUpdate, setAppUpdate] = useState<AppUpdateDto | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [toast, setToast] = useState<{ msg: string; kind: 'ok' | 'err' } | null>(null);
  const [isMaximized, setIsMaximized] = useState(false);
  const maxBusyRef = useRef(false);

  const notify = useCallback((msg: string, kind: 'ok' | 'err' = 'ok') => {
    setToast({ msg, kind });
    window.setTimeout(() => {
      setToast((cur) => (cur?.msg === msg ? null : cur));
    }, 3400);
  }, []);

  const syncDraftFromState = useCallback((st: DeviceStateDto) => {
    setDevice(st);
    const active = st.profiles.find((p) => p.index === st.activeProfile) ?? st.profiles[0] ?? null;
    setDraft(active ? JSON.parse(JSON.stringify(active)) : null);
    setDirty(false);
  }, []);

  const handleConnect = useCallback(
    async (silent = false) => {
      setConnecting(true);
      try {
        const st = await api.connectDevice();
        syncDraftFromState(st);
        if (st.lastAutoBackup) {
          notify(`Connected · Auto-backup saved (${st.lastAutoBackup})`, 'ok');
        }
      } catch (e) {
        if (!silent) {
          notify(String(e), 'err');
        }
      } finally {
        setConnecting(false);
      }
    },
    [notify, syncDraftFromState]
  );

  useEffect(() => {
    handleConnect(true);
  }, [handleConnect]);

  // Silently check GitHub Releases for newer OpenStation versions on startup
  useEffect(() => {
    api
      .checkAppUpdate()
      .then((res) => {
        if (res.updateAvailable) {
          setAppUpdate(res);
        }
      })
      .catch(() => {});
  }, []);

  // Track tray hide/show visibility so live 0xEF streaming pauses in the tray and resumes on show
  useEffect(() => {
    const onVisChange = () => {
      setWindowVisible(!document.hidden);
    };
    document.addEventListener('visibilitychange', onVisChange);
    let unlisten: (() => void) | undefined;
    getCurrentWindow()
      .listen<boolean>('window-visibility', (event) => {
        setWindowVisible(Boolean(event.payload));
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});
    return () => {
      document.removeEventListener('visibilitychange', onVisChange);
      if (unlisten) unlisten();
    };
  }, []);

  // Dismiss in-app confirm dialog on Escape
  useEffect(() => {
    if (!confirmDialog) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setConfirmDialog(null);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [confirmDialog]);

  // Enable live telemetry only while window is visible and viewing tabs that show live sensors.
  // On GPA6 (7.2.x), setUiStream never turns on 0x11 raw streaming; polling only reads XInputGetStateEx.
  const needsLiveUi =
    Boolean(device?.connected) &&
    windowVisible &&
    (tab === 'live' || tab === 'sticks' || tab === 'triggers' || tab === 'gyro' || tab === 'macros');

  useEffect(() => {
    if (!device?.connected) return;
    api.setUiStream(needsLiveUi).catch(() => {});
  }, [device?.connected, needsLiveUi]);

  // Auto-disable opt-in GPA6 raw 0xEF streaming when leaving Live Test or hiding to tray
  useEffect(() => {
    if (!device?.connected) return;
    if (tab !== 'live' || !windowVisible) {
      setRawStreamOptIn(false);
      api.setGpa6RawStream(false).catch(() => {});
    }
  }, [device?.connected, tab, windowVisible]);

  const handleToggleTriggerHaptic = useCallback(
    async (side: 'left' | 'right', enabled: boolean) => {
      try {
        const st = await api.setTriggerHapticMode(side, enabled);
        syncDraftFromState(st);
        notify(
          `${side === 'left' ? 'Left Trigger (LT)' : 'Right Trigger (RT)'} Follow Rumble ${enabled ? 'enabled' : 'disabled'}`,
          'ok'
        );
      } catch (e) {
        notify(String(e), 'err');
      }
    },
    [notify, syncDraftFromState]
  );

  const handleToggleRawStream = useCallback(
    async (enabled: boolean) => {
      setRawStreamOptIn(enabled);
      try {
        await api.setGpa6RawStream(enabled);
      } catch (e) {
        setRawStreamOptIn(false);
        notify(String(e), 'err');
      }
    },
    [notify]
  );

  // Synthesize safe XInput-backed InputState when 0xEF raw stream is off
  const effectiveLiveInput: InputState | null = live?.active
    ? live.state
    : live?.mappedOutput
      ? {
          buttons: live.mappedOutput.buttons,
          left_stick: live.mappedOutput.leftStick,
          right_stick: live.mappedOutput.rightStick,
          left_trigger: live.mappedOutput.leftTrigger,
          right_trigger: live.mappedOutput.rightTrigger,
          gyro: [0, 0, 0],
          accel: [0, 0, 0],
        }
      : null;

  useEffect(() => {
    if (!needsLiveUi) return;
    const id = window.setInterval(() => {
      api.getLiveInput().then(setLive).catch(() => {});
    }, 32);
    return () => window.clearInterval(id);
  }, [needsLiveUi]);

  // Sync hardware Quick Profile Switching (Fn + A/B/X/Y) back into OpenStation
  useEffect(() => {
    if (!device?.connected || saving || wizardOpen) return;
    let cancelled = false;
    const id = window.setInterval(async () => {
      try {
        const newIdx = await api.pollActiveProfile();
        if (cancelled || newIdx === null || newIdx === device.activeProfile) return;
        const st = await api.getDeviceState();
        if (cancelled) return;
        if (!dirty) {
          syncDraftFromState(st);
          const p = st.profiles.find((pr) => pr.index === newIdx);
          notify(`Switched to Profile ${newIdx + 1} (${p?.name || `Profile ${newIdx + 1}`})`, 'ok');
        } else {
          setDevice(st);
        }
      } catch {
        // ignore transient poll errors
      }
    }, 1200);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [device?.connected, device?.activeProfile, saving, wizardOpen, dirty, notify, syncDraftFromState]);

  const handleDraftChange = (next: ProfileDto) => {
    setDraft(next);
    setDirty(true);
  };

  const handleSave = async () => {
    if (!draft) return;
    setSaving(true);
    try {
      const st = await api.commitProfile(draft);
      syncDraftFromState(st);
      notify(`Saved Profile ${draft.index + 1} (${draft.name || 'Unnamed'}) to controller`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setSaving(false);
    }
  };

  const handleDiscard = () => {
    if (!device) return;
    const active = device.profiles.find((p) => p.index === device.activeProfile) ?? null;
    setDraft(active ? JSON.parse(JSON.stringify(active)) : null);
    setDirty(false);
  };

  const doSwitchProfile = useCallback(
    async (idx: number) => {
      try {
        const st = await api.activateProfile(idx);
        syncDraftFromState(st);
      } catch (e) {
        notify(String(e), 'err');
      }
    },
    [notify, syncDraftFromState]
  );

  const handleSwitchProfile = async (idx: number) => {
    if (device && idx === device.activeProfile) return;
    if (dirty) {
      setConfirmDialog({ kind: 'switchProfile', targetIdx: idx });
      return;
    }
    await doSwitchProfile(idx);
  };

  const handleSaveAndSwitch = async (targetIdx: number) => {
    if (!draft) return;
    setConfirmDialog(null);
    setSaving(true);
    try {
      await api.commitProfile(draft);
      const st = await api.activateProfile(targetIdx);
      syncDraftFromState(st);
      notify(`Saved Profile ${draft.index + 1} and switched to Profile ${targetIdx + 1}`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setSaving(false);
    }
  };

  const handleConfirmCopy = async (sourceIdx: number, targetIdx: number) => {
    setConfirmDialog(null);
    try {
      const st = await api.copyProfileSlot(sourceIdx, targetIdx);
      syncDraftFromState(st);
      notify(`Copied to Profile ${targetIdx + 1}`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const handleConfirmReset = async (profileIdx: number) => {
    setConfirmDialog(null);
    try {
      const st = await api.resetProfile(profileIdx);
      syncDraftFromState(st);
      notify(`Profile ${profileIdx + 1} reset to factory defaults`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const appWindow = getCurrentWindow();

  useEffect(() => {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    appWindow
      .isMaximized()
      .then((m) => {
        if (!disposed) setIsMaximized(m);
      })
      .catch(() => {});
    appWindow
      .onResized(() => {
        appWindow
          .isMaximized()
          .then((m) => {
            if (!disposed) setIsMaximized(m);
          })
          .catch(() => {});
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, [appWindow]);

  const handleToggleMaximize = useCallback(async () => {
    if (maxBusyRef.current) return;
    maxBusyRef.current = true;
    try {
      const next = await invoke<boolean>('toggle_maximize_window');
      setIsMaximized(next);
    } catch {
      appWindow.toggleMaximize().catch(() => {});
    } finally {
      window.setTimeout(() => {
        maxBusyRef.current = false;
      }, 120);
    }
  }, [appWindow]);

  return (
    <div className="os-bg flex h-screen w-screen flex-col overflow-hidden text-[#EAECEF]">
      {/* Frameless Titlebar (drag region kept strictly off window control buttons) */}
      <div className="flex h-11 shrink-0 items-center justify-between border-b border-white/6 bg-black/25 px-4 select-none">
        <div className="flex items-center gap-2 shrink-0" data-tauri-drag-region>
          <img
            src={appLogo}
            alt="OpenStation"
            draggable={false}
            className="pointer-events-none h-5 w-5 rounded-[4px] shadow-[0_0_8px_rgba(30,144,255,0.4)]"
          />
          <span className="pointer-events-none text-xs font-bold tracking-wider text-white">
            OPENSTATION
          </span>
          <span className="pointer-events-none text-[11px] text-zinc-400">
            v0.1.6 · Vader 5 Pro
          </span>
          {device?.connected && device.info && (
            <>
              <span className="pointer-events-none text-zinc-600">·</span>
              <span className="pointer-events-none flex items-center gap-1 text-[11px] text-zinc-300">
                <Battery className="h-3.5 w-3.5 text-emerald-400" />
                {device.info.gpa6
                  ? Math.min(100, device.info.battery_level * 10)
                  : Math.min(100, device.info.battery_level * 20)}
                %
              </span>
              <span className="pointer-events-none text-zinc-600">·</span>
              <span className="pointer-events-none text-[11px] text-zinc-400">
                FW {device.info.firmware ?? '—'}
              </span>
            </>
          )}
          {device?.hostEngineActive && (
            <>
              <span className="pointer-events-none text-zinc-600">·</span>
              <span className="pointer-events-none text-[11px] font-medium text-[#7FC4FF]">
                PC Input Active
              </span>
            </>
          )}
        </div>

        {/* Dedicated middle drag spacer */}
        <div
          className="h-full flex-1 min-w-6"
          data-tauri-drag-region
          onDoubleClick={handleToggleMaximize}
        />

        <div className="flex items-center gap-1 shrink-0">
          {dirty && draft && (
            <div className="mr-3 flex items-center gap-1.5">
              <span className="text-[11px] text-amber-300">Unsaved changes</span>
              <button onClick={handleDiscard} className="os-btn-ghost rounded-md px-2.5 py-1 text-[11px]">
                Discard
              </button>
              <button
                disabled={saving}
                onClick={handleSave}
                className="os-btn-primary flex items-center gap-1 rounded-md px-3 py-1 text-[11px] font-semibold"
              >
                <Save className="h-3 w-3" /> {saving ? 'Saving...' : 'Save'}
              </button>
            </div>
          )}
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => appWindow.minimize()}
            className="flex h-7 w-9 items-center justify-center rounded-md text-zinc-400 hover:bg-white/10 hover:text-white"
            title="Minimize"
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={handleToggleMaximize}
            className="flex h-7 w-9 items-center justify-center rounded-md text-zinc-400 hover:bg-white/10 hover:text-white"
            title={isMaximized ? 'Restore' : 'Maximize'}
          >
            {isMaximized ? (
              <Copy className="h-3 w-3 -scale-x-100" />
            ) : (
              <Square className="h-3 w-3" />
            )}
          </button>
          <button
            type="button"
            onMouseDown={(e) => e.stopPropagation()}
            onClick={() => appWindow.close()}
            className="flex h-7 w-9 items-center justify-center rounded-md text-zinc-400 hover:bg-rose-500/80 hover:text-white"
            title="Minimize to tray"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* GitHub Update Available Banner (borderless) */}
      {appUpdate?.updateAvailable && !updateDismissed && (
        <div className="flex shrink-0 items-center justify-between bg-[#1E90FF]/18 px-4 py-2 text-xs text-[#E8F4FF]">
          <div className="flex items-center gap-2">
            <Download className="h-3.5 w-3.5 text-[#7FC4FF]" />
            <span>
              <strong>OpenStation v{appUpdate.latestVersion}</strong> is available (you are on v
              {appUpdate.currentVersion}).
            </span>
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={() =>
                api
                  .openExternalUrl(appUpdate.downloadUrl || appUpdate.releaseUrl)
                  .catch((e) => notify(String(e), 'err'))
              }
              className="os-btn-primary rounded-lg px-3 py-1 text-[11px] font-semibold"
            >
              Download Update
            </button>
            <button
              onClick={() => setUpdateDismissed(true)}
              className="rounded p-1 text-zinc-300 hover:bg-white/10 hover:text-white"
              title="Dismiss"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      )}

      {/* Full-Screen Firmware Wizard, Disconnected Landing, or Main Workspace */}
      {wizardOpen ? (
        <FirmwareWizardModal
          onClose={() => setWizardOpen(false)}
          onDeviceUpdated={async () => {
            try {
              const st = await api.connectDevice();
              syncDraftFromState(st);
            } catch {
              // ignore if disconnected or legacy dongle cannot serve full snapshots
            }
          }}
        />
      ) : !device?.connected || !draft ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-5 p-8 text-center">
          <img
            src={appLogo}
            alt="OpenStation"
            draggable={false}
            className="h-20 w-20 rounded-2xl border border-[#1E90FF]/35 shadow-[0_0_40px_rgba(30,144,255,0.28)]"
          />
          <div>
            <h1 className="text-2xl font-bold text-white">Connect Your Vader 5 Pro</h1>
            <p className="mt-1.5 max-w-md text-sm text-zinc-400">
              Plug in your Flydigi Vader 5 Pro via USB or the 2.4 GHz receiver. Make sure Flydigi
              Space Station is closed if it is holding exclusive access.
            </p>
          </div>
          <div className="flex flex-col items-center gap-2.5">
            <button
              disabled={connecting}
              onClick={() => handleConnect(false)}
              className="os-btn-primary flex items-center gap-2 rounded-xl px-6 py-3 text-sm font-semibold"
            >
              <RefreshCw className={`h-4 w-4 ${connecting ? 'animate-spin' : ''}`} />
              {connecting ? 'Connecting...' : 'Connect Controller'}
            </button>
            <button
              onClick={() => setWizardOpen(true)}
              className="os-btn-ghost rounded-xl px-5 py-2 text-xs font-medium text-zinc-300"
            >
              Open Firmware Wizard
            </button>
          </div>
        </div>
      ) : (
        <div className="flex flex-1 flex-col overflow-hidden">
          {/* Top Profile Bar */}
          <div className="flex h-12 shrink-0 items-center justify-between border-b border-white/6 bg-black/15 px-4">
            <div className="flex items-center gap-2">
              {device.profiles.map((p) => {
                const active = p.index === device.activeProfile;
                return (
                  <button
                    key={p.index}
                    onClick={() => handleSwitchProfile(p.index)}
                    className={`flex items-center gap-2 rounded-lg px-3 py-1.5 text-xs font-medium transition ${
                      active
                        ? 'bg-[#1E90FF] text-white shadow-[0_0_14px_rgba(30,144,255,0.45)]'
                        : 'bg-white/4 text-zinc-300 border border-white/8 hover:border-[#1E90FF]/45'
                    }`}
                  >
                    <span className="opacity-70">{p.index + 1}</span>
                    <span>{p.name || `Profile ${p.index + 1}`}</span>
                  </button>
                );
              })}
            </div>

            <div className="flex items-center gap-2">
              <input
                value={draft.name}
                maxLength={device.capabilities.dialect === 'gpa6' ? 24 : 10}
                onChange={(e) => handleDraftChange({ ...draft, name: e.target.value })}
                className="w-36 rounded-lg border border-white/10 bg-[#16191D] px-2.5 py-1 text-xs text-white outline-none focus:border-[#1E90FF]"
                title={
                  device.capabilities.dialect === 'gpa6'
                    ? 'Active profile name (max 24 characters)'
                    : 'Active profile name (max 10 characters)'
                }
              />
              <button
                onClick={async () => {
                  try {
                    const entry = await api.saveDraftToLibrary(draft, draft.name);
                    notify(`Saved "${entry.name}" to Local Library`, 'ok');
                  } catch (e) {
                    notify(String(e), 'err');
                  }
                }}
                className="os-btn-ghost flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs"
                title="Save current profile to your local PC library"
              >
                <BookmarkPlus className="h-3 w-3" /> Save Local
              </button>
              <button
                onClick={() => setLibraryOpen(true)}
                className="os-btn-ghost flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs"
                title="Open Local Profile Library & drag-and-drop slot manager"
              >
                <FolderOpen className="h-3 w-3" /> Library
              </button>
              <button
                onClick={() => {
                  const target = (device.activeProfile + 1) % 4;
                  setConfirmDialog({
                    kind: 'copyProfile',
                    sourceIdx: device.activeProfile,
                    targetIdx: target,
                  });
                }}
                className="os-btn-ghost flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs"
                title="Copy to next profile slot"
              >
                <Copy className="h-3 w-3" /> Copy
              </button>
              <button
                onClick={() =>
                  setConfirmDialog({
                    kind: 'resetProfile',
                    profileIdx: device.activeProfile,
                  })
                }
                className="os-btn-ghost flex items-center gap-1 rounded-lg px-2.5 py-1 text-xs"
                title="Reset active profile to factory defaults"
              >
                <RotateCcw className="h-3 w-3" /> Reset
              </button>
              <button
                onClick={() => api.refreshProfiles().then(syncDraftFromState).catch((e) => notify(String(e), 'err'))}
                className="os-btn-ghost rounded-lg p-1.5"
                title="Refresh from controller"
              >
                <RefreshCw className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>

          {/* Body: Left Rail + Active View */}
          <div className="flex flex-1 overflow-hidden">
            <nav className="flex w-[168px] shrink-0 flex-col gap-1 border-r border-white/6 bg-black/15 p-3">
              {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
                const active = tab === id;
                return (
                  <button
                    key={id}
                    onClick={() => setTab(id)}
                    className={`flex items-center gap-2.5 rounded-xl px-3 py-2.5 text-xs font-medium transition ${
                      active
                        ? 'bg-[#1E90FF]/18 text-[#7FC4FF] border border-[#1E90FF]/40'
                        : 'text-zinc-400 border border-transparent hover:bg-white/5 hover:text-zinc-100'
                    }`}
                  >
                    <Icon className={`h-4 w-4 ${active ? 'text-[#1E90FF]' : ''}`} />
                    {label}
                  </button>
                );
              })}
            </nav>

            <main className="flex-1 overflow-hidden p-4">
              {tab === 'buttons' && (
                <ButtonsView
                  profile={draft}
                  capabilities={device.capabilities}
                  onChange={handleDraftChange}
                  onJumpToMacros={(trigger) => {
                    setPreferredMacroTrigger(trigger);
                    setTab('macros');
                  }}
                />
              )}
              {tab === 'sticks' && (
                <SticksView
                  profile={draft}
                  liveInput={effectiveLiveInput}
                  capabilities={device.capabilities}
                  onChange={handleDraftChange}
                />
              )}
              {tab === 'triggers' && (
                <TriggersView
                  profile={draft}
                  liveInput={effectiveLiveInput}
                  capabilities={device.capabilities}
                  triggerHaptics={device.triggerHaptics}
                  onToggleTriggerHaptic={handleToggleTriggerHaptic}
                  onChange={handleDraftChange}
                />
              )}
              {tab === 'gyro' && (
                <GyroView
                  profile={draft}
                  liveInput={live?.active ? live.state : null}
                  mappedOutput={live?.mappedOutput ?? null}
                  capabilities={device.capabilities}
                  onChange={handleDraftChange}
                />
              )}
              {tab === 'vibration' && (
                <VibrationView
                  profile={draft}
                  capabilities={device.capabilities}
                  triggerHaptics={device.triggerHaptics}
                  onToggleTriggerHaptic={handleToggleTriggerHaptic}
                  onChange={handleDraftChange}
                />
              )}
              {tab === 'lighting' && (
                <LightingView profile={draft} onChange={handleDraftChange} />
              )}
              {tab === 'macros' && (
                <MacrosView
                  profile={draft}
                  liveInput={effectiveLiveInput}
                  preferredTrigger={preferredMacroTrigger}
                  onChange={handleDraftChange}
                />
              )}
              {tab === 'live' && (
                <LiveTestView
                  liveInput={live?.state ?? null}
                  mappedOutput={live?.mappedOutput ?? null}
                  streamActive={live?.active ?? false}
                  hz={live?.hz ?? 0}
                  xinputHz={live?.xinputHz ?? 0}
                  dialect={device.capabilities.dialect}
                  rawStreamOptIn={rawStreamOptIn}
                  onToggleRawStream={handleToggleRawStream}
                />
              )}
              {tab === 'controller' && (
                <ControllerView
                  device={device}
                  onStateUpdate={syncDraftFromState}
                  notify={notify}
                  onOpenFirmwareWizard={() => setWizardOpen(true)}
                />
              )}
            </main>
          </div>
        </div>
      )}

      {/* Local Profile Library & Drag-and-Drop Slot Manager */}
      {libraryOpen && device?.connected && draft && (
        <ProfileManagerModal
          device={device}
          draft={draft}
          onClose={() => setLibraryOpen(false)}
          onStateUpdate={syncDraftFromState}
          notify={notify}
        />
      )}

      {/* In-App Confirmation Modal (replaces native tauri.localhost confirms) */}
      {confirmDialog && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm"
          onClick={() => setConfirmDialog(null)}
        >
          <div
            className="os-card flex w-[410px] max-w-[92vw] flex-col gap-4 rounded-2xl border-0 bg-[#1B1E23]/95 p-6 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            {confirmDialog.kind === 'switchProfile' && (
              <>
                <div className="flex items-start gap-3">
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-amber-400/30 bg-amber-500/15 text-amber-300">
                    <AlertTriangle className="h-5 w-5" />
                  </div>
                  <div>
                    <h3 className="text-sm font-semibold text-white">Unsaved Changes</h3>
                    <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                      Profile {(device?.activeProfile ?? 0) + 1} ({draft?.name || 'Unnamed'}) has
                      unsaved changes. Would you like to save before switching to Profile{' '}
                      {confirmDialog.targetIdx + 1}?
                    </p>
                  </div>
                </div>
                <div className="flex items-center justify-end gap-2 pt-1">
                  <button
                    onClick={() => setConfirmDialog(null)}
                    className="os-btn-ghost rounded-lg px-3 py-1.5 text-xs font-medium"
                  >
                    Cancel
                  </button>
                  <button
                    onClick={() => {
                      const target = confirmDialog.targetIdx;
                      setConfirmDialog(null);
                      doSwitchProfile(target);
                    }}
                    className="rounded-lg border border-white/12 bg-white/6 px-3 py-1.5 text-xs font-medium text-zinc-200 transition hover:bg-white/12"
                  >
                    Discard & Switch
                  </button>
                  <button
                    onClick={() => handleSaveAndSwitch(confirmDialog.targetIdx)}
                    className="os-btn-primary flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-semibold"
                  >
                    <Save className="h-3.5 w-3.5" /> Save & Switch
                  </button>
                </div>
              </>
            )}

            {confirmDialog.kind === 'copyProfile' && (
              <>
                <div className="flex items-start gap-3">
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-[#1E90FF]/35 bg-[#1E90FF]/15 text-[#7FC4FF]">
                    <Copy className="h-5 w-5" />
                  </div>
                  <div>
                    <h3 className="text-sm font-semibold text-white">Copy Profile</h3>
                    <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                      Overwrite Profile {confirmDialog.targetIdx + 1} with a copy of Profile{' '}
                      {confirmDialog.sourceIdx + 1}? This writes directly to the controller.
                    </p>
                  </div>
                </div>
                <div className="flex items-center justify-end gap-2 pt-1">
                  <button
                    onClick={() => setConfirmDialog(null)}
                    className="os-btn-ghost rounded-lg px-3 py-1.5 text-xs font-medium"
                  >
                    Cancel
                  </button>
                  <button
                    onClick={() =>
                      handleConfirmCopy(confirmDialog.sourceIdx, confirmDialog.targetIdx)
                    }
                    className="os-btn-primary flex items-center gap-1.5 rounded-lg px-3.5 py-1.5 text-xs font-semibold"
                  >
                    <Copy className="h-3.5 w-3.5" /> Copy Profile
                  </button>
                </div>
              </>
            )}

            {confirmDialog.kind === 'resetProfile' && (
              <>
                <div className="flex items-start gap-3">
                  <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-rose-500/35 bg-rose-500/15 text-rose-300">
                    <RotateCcw className="h-5 w-5" />
                  </div>
                  <div>
                    <h3 className="text-sm font-semibold text-white">Reset to Factory Defaults</h3>
                    <p className="mt-1 text-xs leading-relaxed text-zinc-400">
                      Reset Profile {confirmDialog.profileIdx + 1} back to factory default bindings,
                      curves, lighting, and gyro settings? This cannot be undone unless you have a
                      backup.
                    </p>
                  </div>
                </div>
                <div className="flex items-center justify-end gap-2 pt-1">
                  <button
                    onClick={() => setConfirmDialog(null)}
                    className="os-btn-ghost rounded-lg px-3 py-1.5 text-xs font-medium"
                  >
                    Cancel
                  </button>
                  <button
                    onClick={() => handleConfirmReset(confirmDialog.profileIdx)}
                    className="flex items-center gap-1.5 rounded-lg border border-rose-500/50 bg-rose-600 px-3.5 py-1.5 text-xs font-semibold text-white shadow-[0_0_14px_rgba(244,63,94,0.35)] transition hover:bg-rose-500"
                  >
                    <RotateCcw className="h-3.5 w-3.5" /> Reset to Factory
                  </button>
                </div>
              </>
            )}
          </div>
        </div>
      )}

      {/* Saving Profile Modal */}
      {saving && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm">
          <div className="os-card flex w-[340px] flex-col items-center gap-3.5 rounded-2xl p-6 text-center shadow-2xl">
            <Loader2 className="h-9 w-9 animate-spin text-[#1E90FF]" />
            <div>
              <div className="text-sm font-semibold text-white">Saving Profile to Controller</div>
              <p className="mt-1 text-xs text-zinc-400">
                Writing onboard flash and verifying read-back...
              </p>
            </div>
          </div>
        </div>
      )}

      {/* Toast Notification (borderless) */}
      {toast && (
        <div
          className={`fixed bottom-4 right-4 z-50 rounded-xl px-4 py-2.5 text-xs font-medium shadow-2xl backdrop-blur-md ${
            toast.kind === 'err'
              ? 'bg-rose-950/92 text-rose-100'
              : 'bg-[#1B2430]/95 text-[#D8EEFF]'
          }`}
        >
          {toast.msg}
        </div>
      )}
    </div>
  );
}
