import React, { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  Activity,
  Crosshair,
  Minus,
  Power,
  Settings,
  Sliders,
  Square,
  X,
  CheckCircle2,
  AlertCircle,
  Loader2,
} from 'lucide-react';
import { ControllerDiagram } from './components/ControllerDiagram';
import { OnboardingModal } from './components/OnboardingModal';
import {
  ActivationInput,
  ActivationMode,
  AppConfig,
  CalibrationStatus,
  EngineTelemetry,
  ServiceStatusInfo,
} from './types';

type TabId = 'activation' | 'calibration' | 'monitor' | 'system';

const TABS: { id: TabId; label: string; icon: React.ReactNode }[] = [
  { id: 'activation', label: 'Activation', icon: <Crosshair className="w-4 h-4" /> },
  { id: 'calibration', label: 'Calibration', icon: <Sliders className="w-4 h-4" /> },
  { id: 'monitor', label: 'Axis Monitor', icon: <Activity className="w-4 h-4" /> },
  { id: 'system', label: 'System', icon: <Settings className="w-4 h-4" /> },
];

const ACTIVATION_ORDER: ActivationInput[] = ['lt', 'lb', 'l3', 'm2', 'always', 'm1', 'r3', 'rb', 'rt'];

const DEFAULT_CONFIG: AppConfig = {
  enabled: true,
  activation_mode: 'hold',
  activation_input: 'lt',
  trigger_threshold: 30,
  start_with_windows: false,
  start_minimized: false,
  minimize_to_tray: false,
  auto_hidhide: true,
  mouse_like_gyro: false,
  onboarding_completed: true,
  space_station_path: '',
  calibration: {
    calibrated: false,
    device_path: '',
    vendor_id: 0,
    product_id: 0,
    usage_page: 0,
    usage: 0,
    report_id: 0,
    byte_offset: 0,
    format: 'i16_le',
    center_raw: 0,
    up_raw: 32767,
    invert_raw_sign: false,
  },
};

const DEFAULT_TELEMETRY: EngineTelemetry = {
  connected_physical: false,
  vigem_connected: false,
  hid_connected: false,
  hidhide_active: false,
  activation_active: false,
  toggle_latched: false,
  combined_rx: 0,
  combined_ry: 0,
  raw_stick_y: 0,
  gyro_y: 0,
  output_ry: 0,
  buttons_mask: 0,
  virtual_slot: null,
  poll_hz: 0,
  status_text: 'Initializing...',
  error_text: null,
};

export function App() {
  const [activeTab, setActiveTab] = useState<TabId>('activation');
  const [config, setConfig] = useState<AppConfig>(DEFAULT_CONFIG);
  const [telemetry, setTelemetry] = useState<EngineTelemetry>(DEFAULT_TELEMETRY);
  const [calStatus, setCalStatus] = useState<CalibrationStatus>({
    stage: 'idle',
    progress: 0,
    message: 'Ready to calibrate raw right thumbstick Y-axis.',
    candidate_count: 0,
    result: null,
  });
  const [hidhideAvailable, setHidhideAvailable] = useState<boolean>(true);
  const [installingHidhide, setInstallingHidhide] = useState<boolean>(false);
  const [hidhideMsg, setHidhideMsg] = useState<string | null>(null);
  const [installingVigem, setInstallingVigem] = useState<boolean>(false);
  const [vigemMsg, setVigemMsg] = useState<string | null>(null);
  const [hidhideDiag, setHidhideDiag] = useState<string | null>(null);
  const [rebootPending, setRebootPending] = useState<boolean>(false);
  const [showOnboarding, setShowOnboarding] = useState<boolean>(false);
  const [onboardingStep, setOnboardingStep] = useState<number>(0);
  const [lastTriggerInput, setLastTriggerInput] = useState<ActivationInput>('lt');
  const [focusedInput, setFocusedInput] = useState<ActivationInput>('lt');
  const [focusedSystemIdx, setFocusedSystemIdx] = useState<number>(0);
  const [usingControllerNav, setUsingControllerNav] = useState<boolean>(false);
  const [wizardOpen, setWizardOpen] = useState<boolean>(false);
  const [serviceStatus, setServiceStatus] = useState<ServiceStatusInfo>({
    installed: false,
    running: false,
    disabled: false,
  });
  const [togglingService, setTogglingService] = useState<boolean>(false);
  const [serviceStoppedModal, setServiceStoppedModal] = useState<boolean>(false);
  const [serviceMsg, setServiceMsg] = useState<string | null>(null);
  const serviceLocked =
    serviceStatus.installed && (!serviceStatus.running || serviceStatus.disabled);
  const prevButtonsRef = React.useRef<number>(0);
  const uiStateRef = React.useRef({
    activeTab,
    wizardOpen,
    calStage: calStatus.stage,
    showOnboarding,
    onboardingStep,
    calibrated: config.calibration.calibrated,
    focusedInput,
    focusedSystemIdx,
    serviceStatus,
    serviceLocked,
    config,
    lastTriggerInput,
  });
  uiStateRef.current = {
    activeTab,
    wizardOpen,
    calStage: calStatus.stage,
    showOnboarding,
    onboardingStep,
    calibrated: config.calibration.calibrated,
    focusedInput,
    focusedSystemIdx,
    serviceStatus,
    serviceLocked,
    config,
    lastTriggerInput,
  };

  const appWindow = getCurrentWindow();

  useEffect(() => {
    invoke<AppConfig>('get_config')
      .then((c) => {
        setConfig(c);
        if (!c.onboarding_completed) {
          setShowOnboarding(true);
        }
      })
      .catch(() => {});
    invoke<boolean>('check_hidhide_status').then(setHidhideAvailable).catch(() => {});
    invoke<boolean>('check_reboot_pending').then(setRebootPending).catch(() => {});
    invoke<ServiceStatusInfo>('get_service_status').then(setServiceStatus).catch(() => {});

    const unlistenToggle = listen<boolean>('gyroflip://toggled', (ev) => {
      setConfig((prev) => ({ ...prev, enabled: ev.payload }));
    });
    const unlistenCfg = listen<AppConfig>('gyroflip://config_changed', (ev) => {
      setConfig(ev.payload);
    });
    const unlistenCal = listen('gyroflip://open_calibration', () => {
      invoke('reset_calibration').catch(() => {});
      setCalStatus({
        stage: 'idle',
        progress: 0,
        message: 'Leave the right stick centered, then press A or click Continue.',
        candidate_count: 0,
        result: null,
      });
      setActiveTab('calibration');
      setWizardOpen(true);
    });

    const onMouseMove = () => {
      setUsingControllerNav((prev) => (prev ? false : prev));
    };
    window.addEventListener('mousemove', onMouseMove, { passive: true });

    let inFlight = false;
    const timer = setInterval(async () => {
      if (inFlight) return;
      inFlight = true;
      try {
        const tel = await invoke<EngineTelemetry>('get_telemetry');
        setTelemetry(tel);
        const prev = prevButtonsRef.current;
        const curr = tel.buttons_mask;
        prevButtonsRef.current = curr;

        const rising = (mask: number) => (curr & mask) !== 0 && (prev & mask) === 0;
        const anyRising = (curr & ~prev) !== 0;
        if (anyRising && tel.connected_physical) {
          setUsingControllerNav(true);
        }
        const aPressed = rising(0x1000);
        const bPressed = rising(0x2000);
        const lbPressed = rising(0x0100);
        const rbPressed = rising(0x0200);
        const dpadUp = rising(0x0001);
        const dpadDown = rising(0x0002);
        const dpadLeft = rising(0x0004);
        const dpadRight = rising(0x0008);
        const dpadPrev = dpadUp || dpadLeft;
        const dpadNext = dpadDown || dpadRight;

        const stSnapshot = uiStateRef.current;

        if (stSnapshot.showOnboarding) {
          if (bPressed) {
            finishOnboarding(false);
          } else if (dpadPrev || lbPressed) {
            setOnboardingStep((s) => Math.max(0, s - 1));
          } else if (dpadNext || rbPressed) {
            setOnboardingStep((s) => Math.min(2, s + 1));
          } else if (aPressed) {
            if (stSnapshot.onboardingStep < 2) {
              setOnboardingStep((s) => s + 1);
            } else {
              finishOnboarding(!stSnapshot.calibrated);
            }
          }
        } else if (stSnapshot.wizardOpen) {
          if (bPressed) {
            setWizardOpen(false);
          } else if (aPressed) {
            if (stSnapshot.calStage === 'idle' || stSnapshot.calStage === 'failed') {
              invoke('start_calibration_center');
            } else if (stSnapshot.calStage === 'waiting_for_up') {
              invoke('start_calibration_up');
            } else if (stSnapshot.calStage === 'completed') {
              setWizardOpen(false);
              setActiveTab('activation');
            }
          }
        } else {
          if (lbPressed) {
            setActiveTab((t) => {
              const idx = TABS.findIndex((x) => x.id === t);
              return TABS[(idx - 1 + TABS.length) % TABS.length].id;
            });
          } else if (rbPressed) {
            setActiveTab((t) => {
              const idx = TABS.findIndex((x) => x.id === t);
              return TABS[(idx + 1) % TABS.length].id;
            });
          } else if (bPressed) {
            appWindow.close();
          } else if (stSnapshot.activeTab === 'activation' && (dpadPrev || dpadNext)) {
            const dir = dpadNext ? 1 : -1;
            setFocusedInput((cur) => {
              const idx = ACTIVATION_ORDER.indexOf(cur);
              return ACTIVATION_ORDER[(idx + dir + ACTIVATION_ORDER.length) % ACTIVATION_ORDER.length];
            });
          } else if (stSnapshot.activeTab === 'activation' && aPressed) {
            if (stSnapshot.focusedInput === 'always') {
              handleToggleAlways();
            } else {
              handleSelectInput(stSnapshot.focusedInput);
            }
          } else if (stSnapshot.activeTab === 'calibration' && aPressed) {
            invoke('reset_calibration').catch(() => {});
            setCalStatus({
              stage: 'idle',
              progress: 0,
              message: 'Leave the right stick centered, then press A or click Continue.',
              candidate_count: 0,
              result: null,
            });
            setWizardOpen(true);
          } else if (stSnapshot.activeTab === 'system') {
            const maxIdx = stSnapshot.serviceStatus.installed ? 6 : 5;
            if (dpadUp || dpadDown) {
              const dir = dpadDown ? 1 : -1;
              setFocusedSystemIdx((i) => (i + dir + (maxIdx + 1)) % (maxIdx + 1));
            } else if (
              (dpadLeft || dpadRight) &&
              stSnapshot.focusedSystemIdx === (stSnapshot.serviceStatus.installed ? 5 : 4) &&
              stSnapshot.config.activation_input !== 'always'
            ) {
              const delta = dpadRight ? 10 : -10;
              const nextVal = Math.max(5, Math.min(240, stSnapshot.config.trigger_threshold + delta));
              updateConfig({ ...stSnapshot.config, trigger_threshold: nextVal });
            } else if (aPressed) {
              const idx = stSnapshot.focusedSystemIdx;
              const hasSvc = stSnapshot.serviceStatus.installed;
              if (idx === 0) {
                updateConfig({ ...stSnapshot.config, auto_hidhide: !stSnapshot.config.auto_hidhide });
              } else if (hasSvc && idx === 1) {
                handleToggleBackgroundService(stSnapshot.serviceLocked);
              } else if (idx === (hasSvc ? 2 : 1)) {
                updateConfig({ ...stSnapshot.config, minimize_to_tray: !stSnapshot.config.minimize_to_tray });
              } else if (idx === (hasSvc ? 3 : 2)) {
                updateConfig({ ...stSnapshot.config, mouse_like_gyro: !stSnapshot.config.mouse_like_gyro });
              } else if (idx === (hasSvc ? 4 : 3)) {
                updateConfig({ ...stSnapshot.config, start_with_windows: !stSnapshot.config.start_with_windows });
              } else if (idx === (hasSvc ? 6 : 5)) {
                setShowOnboarding(true);
              }
            }
          }
        }

        if (stSnapshot.activeTab === 'calibration' || stSnapshot.wizardOpen) {
          const st = await invoke<CalibrationStatus>('get_calibration_status');
          setCalStatus(st);
          if (st.stage === 'completed' && st.result) {
            setConfig((prev) => ({ ...prev, calibration: st.result! }));
          }
        }
      } catch {
        // Ignore transient IPC errors
      } finally {
        inFlight = false;
      }
    }, 33);

    return () => {
      window.removeEventListener('mousemove', onMouseMove);
      clearInterval(timer);
      unlistenToggle.then((f) => f());
      unlistenCfg.then((f) => f());
      unlistenCal.then((f) => f());
    };
  }, []);

  const updateConfig = async (next: AppConfig) => {
    setConfig(next);
    try {
      const saved = await invoke<AppConfig>('update_config', { newConfig: next });
      setConfig(saved);
    } catch (e) {
      console.error(e);
    }
  };

  const handleSelectInput = async (input: ActivationInput) => {
    if (input !== 'always') {
      setLastTriggerInput(input);
    }
    setConfig((prev) => ({ ...prev, activation_input: input }));
    try {
      const saved = await invoke<AppConfig>('set_activation_input', { input });
      setConfig(saved);
    } catch (e) {
      console.error(e);
    }
  };

  const handleToggleAlways = () => {
    const cur = uiStateRef.current.config;
    if (cur.activation_input === 'always') {
      handleSelectInput(uiStateRef.current.lastTriggerInput);
    } else {
      handleSelectInput('always');
    }
  };

  const handleSelectMode = async (mode: ActivationMode) => {
    setConfig((prev) => ({ ...prev, activation_mode: mode }));
    try {
      const saved = await invoke<AppConfig>('set_activation_mode', { mode });
      setConfig(saved);
    } catch (e) {
      console.error(e);
    }
  };

  const handleToggleEnabled = async () => {
    try {
      const next = await invoke<boolean>('toggle_enabled');
      setConfig((prev) => ({ ...prev, enabled: next }));
    } catch (e) {
      console.error(e);
    }
  };

  const handleInstallHidhide = async () => {
    setInstallingHidhide(true);
    setHidhideMsg(null);
    try {
      const ok = await invoke<boolean>('install_hidhide');
      setHidhideAvailable(ok);
      if (!ok) {
        setHidhideMsg('HidHide installer finished, but HidHideCLI.exe was not detected.');
      }
    } catch (e) {
      setHidhideMsg(String(e));
    } finally {
      setInstallingHidhide(false);
    }
  };

  const handleToggleBackgroundService = async (enable: boolean) => {
    setTogglingService(true);
    setServiceMsg(null);
    try {
      const next = await invoke<ServiceStatusInfo>('set_background_service_enabled', {
        enabled: enable,
      });
      setServiceStatus(next);
      setServiceStoppedModal(true);
    } catch (e) {
      setServiceMsg(String(e));
    } finally {
      setTogglingService(false);
    }
  };

  const handleInstallVigem = async () => {
    setInstallingVigem(true);
    setVigemMsg(null);
    try {
      const ok = await invoke<boolean>('install_vigem');
      if (!ok) {
        setVigemMsg('ViGEmBus installer finished, but driver did not connect.');
      }
    } catch (e) {
      setVigemMsg(String(e));
    } finally {
      setInstallingVigem(false);
    }
  };

  const finishOnboarding = async (openCal: boolean) => {
    setShowOnboarding(false);
    setOnboardingStep(0);
    const curCfg = uiStateRef.current.config;
    if (!curCfg.onboarding_completed) {
      await updateConfig({ ...curCfg, onboarding_completed: true });
    }
    if (openCal) {
      await invoke('reset_calibration').catch(() => {});
      setCalStatus({
        stage: 'idle',
        progress: 0,
        message: 'Leave the right stick centered, then press A or click Continue.',
        candidate_count: 0,
        result: null,
      });
      setActiveTab('calibration');
      setWizardOpen(true);
    }
  };

  const handleResetDefaults = async () => {
    try {
      const def = await invoke<AppConfig>('reset_defaults');
      setConfig(def);
    } catch (e) {
      console.error(e);
    }
  };

  const cycleTab = (dir: -1 | 1) => {
    const idx = TABS.findIndex((t) => t.id === activeTab);
    const nextIdx = (idx + dir + TABS.length) % TABS.length;
    setActiveTab(TABS[nextIdx].id);
  };

  const renderAxisCircle = (
    title: string,
    xVal: number,
    yVal: number,
    accent: string,
    subtitle: string,
  ) => {
    const nx = Math.max(-1, Math.min(1, xVal / 32768));
    // Positive Y in XInput is UP, which is negative SVG Y
    const ny = -Math.max(-1, Math.min(1, yVal / 32768));
    const r = 36;
    const cx = 48 + nx * r;
    const cy = 48 + ny * r;

    return (
      <div className="pill-surface rounded-xl p-3 flex flex-col items-center">
        <div className="text-[11px] font-medium text-[#EAECEF]">{title}</div>
        <div className="text-[10px] text-[#7F8691] mb-1.5">{subtitle}</div>
        <svg viewBox="0 0 96 96" className="w-24 h-24">
          <circle cx="48" cy="48" r="40" fill="#121417" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
          <circle cx="48" cy="48" r="20" fill="none" stroke="rgba(255,255,255,0.05)" strokeDasharray="2 3" />
          <line x1="8" y1="48" x2="88" y2="48" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
          <line x1="48" y1="8" x2="48" y2="88" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
          <circle cx="48" cy="48" r="2" fill="rgba(255,255,255,0.22)" />
          <line x1="48" y1="48" x2={cx} y2={cy} stroke={accent} strokeWidth="1.5" opacity="0.65" />
          <circle cx={cx} cy={cy} r="5" fill={accent} />
        </svg>
        <div className="font-mono text-[10px] text-[#7F8691] mt-1 tabular-nums whitespace-nowrap">
          Y: <span className="text-[#EAECEF] inline-block w-12 text-right">{yVal}</span>
        </div>
      </div>
    );
  };

  const renderAxisBar = (label: string, value: number, accent = '#1E90FF', subtitle?: string) => {
    const clamped = Math.max(-32768, Math.min(32767, value));
    const pct = Math.abs(clamped) / 32768 * 50;
    const isPos = clamped >= 0;
    return (
      <div className="pill-surface rounded-xl px-4 py-2.5 min-w-0">
        <div className="flex items-center justify-between gap-2 mb-1.5">
          <div className="min-w-0 truncate">
            <span className="text-xs font-medium text-[#EAECEF] whitespace-nowrap">{label}</span>
            {subtitle && (
              <span className="ml-1.5 text-[10px] text-[#7F8691] whitespace-nowrap">{subtitle}</span>
            )}
          </div>
          <span className="font-mono text-xs text-[#EAECEF] tabular-nums w-14 text-right shrink-0">
            {value}
          </span>
        </div>
        <div className="relative h-2 bg-[#121417] rounded-full overflow-hidden border border-white/5">
          <div className="absolute left-1/2 top-0 bottom-0 w-px bg-white/20 z-10" />
          <div
            className="absolute top-0 bottom-0 transition-all duration-75"
            style={{
              backgroundColor: accent,
              left: isPos ? '50%' : `${50 - pct}%`,
              width: `${pct}%`,
            }}
          />
        </div>
      </div>
    );
  };

  return (
    <div className="gyroflip-bg w-full h-full rounded-xl border border-white/[0.08] flex flex-col overflow-hidden relative">
      {/* Custom Frameless Titlebar */}
      <div
        data-tauri-drag-region
        className="h-9 px-4 flex items-center justify-between shrink-0"
      >
        <div className="flex items-center gap-2 pointer-events-none">
          <svg viewBox="-26 -20 52 44" className="w-4 h-4">
            <path d="M -22 -16 L -4 -6 L -6 18 L -11 10 L -10 -2 L -19 -8 Z" fill="#298CFF" />
            <path d="M 22 -16 L 4 -6 L 6 18 L 11 10 L 10 -2 L 19 -8 Z" fill="#1E90FF" />
          </svg>
          <span className="text-xs font-semibold tracking-wider uppercase text-[#EAECEF]">
            GyroFlip
          </span>
          <span className="text-[11px] text-[#7F8691]">v0.1.0 • Vader 5 Pro</span>
        </div>

        <div className="flex items-center gap-1">
          <button
            onClick={handleToggleEnabled}
            disabled={serviceLocked}
            title="Toggle GyroFlip (Ctrl+Alt+G)"
            className={`mr-2 px-2 py-1 text-[11px] font-medium flex items-center gap-1.5 transition-colors ${
              serviceLocked
                ? 'opacity-40 cursor-not-allowed text-[#7F8691]'
                : config.enabled
                ? 'text-[#298CFF] hover:text-[#55A6FF] cursor-pointer'
                : 'text-[#7F8691] hover:text-[#EAECEF] cursor-pointer'
            }`}
          >
            <Power className="w-3.5 h-3.5" />
            {serviceLocked ? 'Service Off' : config.enabled ? 'Enabled' : 'Bypassed'}
          </button>

          <button
            onClick={() => appWindow.minimize()}
            className="w-7 h-7 rounded-md flex items-center justify-center text-[#7F8691] hover:text-[#EAECEF] hover:bg-white/5 transition-colors cursor-pointer"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => appWindow.toggleMaximize()}
            className="w-7 h-7 rounded-md flex items-center justify-center text-[#7F8691] hover:text-[#EAECEF] hover:bg-white/5 transition-colors cursor-pointer"
          >
            <Square className="w-3 h-3" />
          </button>
          <button
            onClick={() => appWindow.close()}
            title={
              config.minimize_to_tray || !serviceStatus.installed
                ? 'Minimize to System Tray'
                : 'Close GyroFlip'
            }
            className="w-7 h-7 rounded-md flex items-center justify-center text-[#7F8691] hover:text-[#EAECEF] hover:bg-white/10 transition-colors cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Top Navigation Bar */}
      <div className="flex items-center justify-center gap-6 py-2 shrink-0">
        <button
          onClick={() => cycleTab(-1)}
          className="pill-surface px-3 py-1 rounded-full text-[11px] font-semibold text-[#7F8691] hover:text-[#EAECEF] transition-colors cursor-pointer"
        >
          LB
        </button>

        <div className="flex items-center gap-7">
          {TABS.map((tab) => {
            const isActive = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                onClick={() => setActiveTab(tab.id)}
                className={`flex flex-row items-center gap-2 px-3 py-1.5 rounded-lg transition-all cursor-pointer ${
                  isActive
                    ? 'text-[#298CFF] bg-[#1E90FF]/10 shadow-[0_0_14px_rgba(30,144,255,0.22)]'
                    : 'text-[#7F8691] hover:text-[#EAECEF]'
                }`}
              >
                {tab.icon}
                <span className="text-xs font-medium tracking-wide">{tab.label}</span>
              </button>
            );
          })}
        </div>

        <button
          onClick={() => cycleTab(1)}
          className="pill-surface px-3 py-1 rounded-full text-[11px] font-semibold text-[#7F8691] hover:text-[#EAECEF] transition-colors cursor-pointer"
        >
          RB
        </button>
      </div>

      {/* Service Turned Off Banner */}
      {serviceLocked && (
        <div className="mx-6 mt-1 px-4 py-1.5 rounded-lg bg-[#2A2E35] border border-white/10 text-[#EAECEF]/85 text-xs flex items-center justify-between shrink-0">
          <span className="flex items-center gap-2">
            <AlertCircle className="w-3.5 h-3.5 text-[#7F8691] shrink-0" />
            GyroFlip Service is turned off. Physical controller is exposed and controls are paused.
          </span>
          {activeTab !== 'system' && (
            <button
              onClick={() => setActiveTab('system')}
              className="text-[11px] font-semibold text-[#298CFF] hover:underline cursor-pointer shrink-0 ml-3"
            >
              Open System
            </button>
          )}
        </div>
      )}

      {/* Reboot Pending Banner (only if drivers were just installed and PC hasn't rebooted yet) */}
      {rebootPending && (
        <div className="mx-6 mt-1 px-4 py-1.5 rounded-lg bg-amber-500/15 border border-amber-400/30 text-amber-300 text-xs flex items-center justify-between shrink-0">
          <span className="flex items-center gap-2">
            <AlertCircle className="w-3.5 h-3.5 shrink-0" />
            Please restart your PC once to activate HidHide controller cloaking.
          </span>
        </div>
      )}

      {/* Main Content Area with Left Curved Mode Rail */}
      <div
        className={`flex-1 relative flex justify-center px-6 ${
          activeTab === 'system'
            ? 'items-start overflow-y-auto py-3'
            : 'items-center overflow-hidden'
        }`}
      >
        {/* Left Floating Mode Rail */}
        <div
          title={
            config.activation_input === 'always'
              ? 'Hold / Toggle only applies when a trigger or button is selected'
              : undefined
          }
          className={`absolute left-5 top-1/2 -translate-y-1/2 rail-surface rounded-2xl p-2 flex flex-col gap-1 z-20 w-32 transition-opacity ${
            config.activation_input === 'always' ? 'opacity-45' : ''
          }`}
        >
          <button
            onClick={() => handleSelectMode('hold')}
            disabled={config.activation_input === 'always'}
            className={`px-3 py-2.5 rounded-xl text-left text-xs font-medium transition-all ${
              config.activation_input === 'always'
                ? 'text-[#7F8691] cursor-not-allowed'
                : config.activation_mode === 'hold'
                ? 'text-[#298CFF] bg-[#1E90FF]/10 cursor-pointer'
                : 'text-[#EAECEF]/80 hover:text-[#EAECEF] hover:bg-white/5 cursor-pointer'
            }`}
          >
            Hold Mode
          </button>
          <button
            onClick={() => handleSelectMode('toggle')}
            disabled={config.activation_input === 'always'}
            className={`px-3 py-2.5 rounded-xl text-left text-xs font-medium transition-all ${
              config.activation_input === 'always'
                ? 'text-[#7F8691] cursor-not-allowed'
                : config.activation_mode === 'toggle'
                ? 'text-[#298CFF] bg-[#1E90FF]/10 cursor-pointer'
                : 'text-[#EAECEF]/80 hover:text-[#EAECEF] hover:bg-white/5 cursor-pointer'
            }`}
          >
            Toggle Mode
          </button>
        </div>

        {/* Tab Views */}
        {activeTab === 'activation' && (
          <div className="w-full flex flex-col items-center justify-center pl-14">
            <ControllerDiagram
              selected={config.activation_input}
              focused={focusedInput}
              showFocusRing={usingControllerNav && activeTab === 'activation'}
              onSelect={(input) => {
                setFocusedInput(input);
                handleSelectInput(input);
              }}
              onToggleAlways={() => {
                setFocusedInput('always');
                handleToggleAlways();
              }}
            />
          </div>
        )}

        {activeTab === 'calibration' && (
          <div className="w-full max-w-lg pl-16 flex flex-col gap-4">
            <div className="pill-surface rounded-2xl p-6 flex flex-col gap-4">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="text-sm font-semibold text-[#EAECEF]">
                    Raw Stick HID Calibration
                  </h2>
                  <p className="text-xs text-[#7F8691] mt-0.5">
                    1-click guided wizard to auto-detect your Vader 5 Pro&apos;s physical right stick Y-axis.
                  </p>
                </div>
                {config.calibration.calibrated ? (
                  <span className="flex items-center gap-1 text-xs text-[#298CFF] font-medium">
                    <CheckCircle2 className="w-4 h-4" /> Calibrated
                  </span>
                ) : (
                  <span className="flex items-center gap-1 text-xs text-amber-400 font-medium">
                    <AlertCircle className="w-4 h-4" /> Required
                  </span>
                )}
              </div>

              <button
                onClick={async () => {
                  await invoke('reset_calibration').catch(() => {});
                  setCalStatus({
                    stage: 'idle',
                    progress: 0,
                    message: 'Leave the right stick centered, then press A or click Continue.',
                    candidate_count: 0,
                    result: null,
                  });
                  setWizardOpen(true);
                }}
                className={`w-full py-3 px-5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.28)] transition-all cursor-pointer flex items-center justify-center gap-2 ${
                  usingControllerNav && activeTab === 'calibration' ? 'ring-2 ring-white/80' : ''
                }`}
              >
                {telemetry.connected_physical && (
                  <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">A</kbd>
                )}
                <span>
                  {config.calibration.calibrated ? 'Recalibrate Right Stick' : 'Start Guided Calibration'}
                </span>
              </button>
            </div>

            {config.calibration.calibrated && (
              <div className="pill-surface rounded-2xl p-4 grid grid-cols-3 gap-3 text-xs">
                <div>
                  <div className="text-[#7F8691]">VID / PID</div>
                  <div className="font-mono text-[#EAECEF] mt-0.5">
                    {config.calibration.vendor_id.toString(16).padStart(4, '0').toUpperCase()}:
                    {config.calibration.product_id.toString(16).padStart(4, '0').toUpperCase()}
                  </div>
                </div>
                <div>
                  <div className="text-[#7F8691]">Report / Offset</div>
                  <div className="font-mono text-[#EAECEF] mt-0.5">
                    0x{config.calibration.report_id.toString(16).padStart(2, '0').toUpperCase()} @ byte{' '}
                    {config.calibration.byte_offset} ({config.calibration.format})
                  </div>
                </div>
                <div>
                  <div className="text-[#7F8691]">Center / Up Raw</div>
                  <div className="font-mono text-[#EAECEF] mt-0.5">
                    {config.calibration.center_raw} / {config.calibration.up_raw}
                  </div>
                </div>
              </div>
            )}
          </div>
        )}

        {activeTab === 'monitor' && (
          <div className="w-full max-w-xl pl-16 flex flex-col gap-2.5">
            <div className="grid grid-cols-5 gap-2 text-[11px]">
              <div className="pill-surface rounded-xl p-2 text-center min-w-0">
                <div className="text-[#7F8691]">Physical</div>
                <div className={telemetry.connected_physical ? 'text-[#298CFF] font-semibold mt-0.5 whitespace-nowrap' : 'text-[#7F8691] mt-0.5 whitespace-nowrap'}>
                  {telemetry.connected_physical ? 'Connected' : 'Waiting'}
                </div>
              </div>
              <div className="pill-surface rounded-xl p-2 text-center min-w-0">
                <div className="text-[#7F8691]">Vendor HID</div>
                <div className={telemetry.hid_connected ? 'text-[#298CFF] font-semibold mt-0.5 whitespace-nowrap' : 'text-[#7F8691] mt-0.5 whitespace-nowrap'}>
                  {telemetry.hid_connected ? 'Streaming' : 'Idle'}
                </div>
              </div>
              <div className="pill-surface rounded-xl p-2 text-center min-w-0">
                <div className="text-[#7F8691]">ViGEmBus</div>
                <div className={telemetry.vigem_connected ? 'text-[#298CFF] font-semibold mt-0.5 whitespace-nowrap' : 'text-amber-400 mt-0.5 whitespace-nowrap'}>
                  {telemetry.vigem_connected ? 'Ready' : 'Missing'}
                </div>
              </div>
              <div className="pill-surface rounded-xl p-2 text-center min-w-0">
                <div className="text-[#7F8691]">HidHide</div>
                <div className={telemetry.hidhide_active ? 'text-[#298CFF] font-semibold mt-0.5 whitespace-nowrap' : 'text-amber-400 mt-0.5 whitespace-nowrap'}>
                  {telemetry.hidhide_active ? 'Cloaked' : 'Exposed'}
                </div>
              </div>
              <div className="pill-surface rounded-xl p-2 text-center min-w-0">
                <div className="text-[#7F8691]">Poll Rate</div>
                <div className="text-[#EAECEF] font-mono font-semibold mt-0.5 tabular-nums whitespace-nowrap">
                  {telemetry.poll_hz} Hz
                </div>
              </div>
            </div>

            <div className="grid grid-cols-3 gap-2.5">
              {renderAxisCircle('Physical Stick', telemetry.combined_rx, telemetry.raw_stick_y, '#EAECEF', 'Raw HID Y')}
              {renderAxisCircle('Isolated Gyro', 0, telemetry.gyro_y, '#298CFF', 'Combined - Raw')}
              {renderAxisCircle('Virtual Output', telemetry.combined_rx, telemetry.output_ry, '#1E90FF', 'Sent to Game')}
            </div>

            <div className="grid grid-cols-2 gap-2">
              {renderAxisBar('Combined XInput RY', telemetry.combined_ry, '#7F8691', 'Stick + Gyro')}
              {renderAxisBar('Raw Physical Stick Y', telemetry.raw_stick_y, '#EAECEF', 'HID Stream')}
              {renderAxisBar('Isolated Gyro Y', telemetry.gyro_y, '#298CFF', 'Combined - Raw')}
              {renderAxisBar('Virtual Output RY', telemetry.output_ry, '#1E90FF', 'Sent to Game')}
            </div>
            {telemetry.error_text && (
              <div className="text-[11px] text-amber-400 px-2">{telemetry.error_text}</div>
            )}
          </div>
        )}

        {activeTab === 'system' && (
          <div className="w-full max-w-4xl pl-20 pr-2 flex flex-col gap-3">
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5 text-xs">
              {/* Card 1: Drivers & Cloaking */}
              <div className="pill-surface rounded-2xl p-4 flex flex-col gap-3">
                <div
                  className={`flex items-center justify-between gap-3 rounded-xl p-1.5 -m-1.5 transition-all ${
                    usingControllerNav && focusedSystemIdx === 0 ? 'ring-2 ring-[#1E90FF] bg-white/5' : ''
                  }`}
                >
                  <label className="flex-1 flex items-center justify-between cursor-pointer">
                    <div>
                      <div className="font-medium text-[#EAECEF]">Auto-Cloak Physical XInput (HidHide)</div>
                      <div className="text-[#7F8691] text-[11px]">
                        {hidhideAvailable
                          ? 'HidHideCLI.exe detected • hides physical pad from games'
                          : hidhideMsg
                          ? hidhideMsg
                          : 'HidHide driver not installed • install to prevent double input'}
                      </div>
                    </div>
                    <input
                      type="checkbox"
                      checked={config.auto_hidhide}
                      onChange={(e) => updateConfig({ ...config, auto_hidhide: e.target.checked })}
                      className="accent-[#1E90FF] w-4 h-4 cursor-pointer ml-3"
                    />
                  </label>
                  {!hidhideAvailable && (
                    <button
                      onClick={handleInstallHidhide}
                      disabled={installingHidhide}
                      className="px-3 py-1.5 rounded-lg bg-[#1E90FF] hover:bg-[#298CFF] disabled:opacity-50 text-[11px] font-semibold text-white shrink-0 flex items-center gap-1.5 transition-colors cursor-pointer"
                    >
                      {installingHidhide && <Loader2 className="w-3 h-3 animate-spin" />}
                      {installingHidhide ? 'Installing...' : 'Install'}
                    </button>
                  )}
                </div>

                <div className="h-px bg-white/5" />

                <div className="flex items-center justify-between gap-3">
                  <div>
                    <div className="font-medium text-[#EAECEF]">Virtual Controller Driver (ViGEmBus)</div>
                    <div className="text-[#7F8691] text-[11px]">
                      {telemetry.vigem_connected
                        ? 'ViGEmBus connected • virtual Xbox 360 controller active'
                        : vigemMsg
                        ? vigemMsg
                        : telemetry.error_text || 'ViGEmBus not connected • required to output inverted gyro'}
                    </div>
                  </div>
                  {!telemetry.vigem_connected && (
                    <button
                      onClick={handleInstallVigem}
                      disabled={installingVigem}
                      className="px-3 py-1.5 rounded-lg bg-[#1E90FF] hover:bg-[#298CFF] disabled:opacity-50 text-[11px] font-semibold text-white shrink-0 flex items-center gap-1.5 transition-colors cursor-pointer"
                    >
                      {installingVigem && <Loader2 className="w-3 h-3 animate-spin" />}
                      {installingVigem ? 'Installing...' : 'Install'}
                    </button>
                  )}
                </div>

                {serviceStatus.installed && (
                  <>
                    <div className="h-px bg-white/5" />
                    <div
                      className={`flex items-center justify-between gap-3 rounded-xl p-1.5 -m-1.5 transition-all ${
                        usingControllerNav && focusedSystemIdx === 1 ? 'ring-2 ring-[#1E90FF] bg-white/5' : ''
                      }`}
                    >
                      <div>
                        <div className="font-medium text-[#EAECEF]">GyroFlip Service</div>
                        <div className="text-[#7F8691] text-[11px]">
                          {serviceLocked
                            ? 'Turned off — physical controller exposed & controls paused'
                            : 'Running in background — cloaks physical pad & feeds Xbox 360'}
                        </div>
                        {serviceMsg && (
                          <div className="text-[11px] text-amber-400 mt-1">{serviceMsg}</div>
                        )}
                      </div>
                      <button
                        onClick={() => handleToggleBackgroundService(serviceLocked)}
                        disabled={togglingService}
                        className={`px-3.5 py-1.5 rounded-lg text-[11px] font-semibold shrink-0 flex items-center gap-1.5 transition-colors cursor-pointer disabled:opacity-50 ${
                          serviceLocked
                            ? 'bg-[#1E90FF] hover:bg-[#298CFF] text-white'
                            : 'bg-[#2A2E35] hover:bg-[#353A43] text-[#EAECEF] border border-white/10'
                        }`}
                      >
                        {togglingService && <Loader2 className="w-3 h-3 animate-spin" />}
                        {togglingService ? 'Updating...' : serviceLocked ? 'Turn On' : 'Turn Off'}
                      </button>
                    </div>
                  </>
                )}

                <div className="h-px bg-white/5" />

                <label
                  className={`flex items-center justify-between cursor-pointer rounded-xl p-1.5 -m-1.5 transition-all ${
                    usingControllerNav && focusedSystemIdx === (serviceStatus.installed ? 2 : 1)
                      ? 'ring-2 ring-[#1E90FF] bg-white/5'
                      : ''
                  }`}
                >
                  <div>
                    <div className="font-medium text-[#EAECEF]">Minimize to System Tray on Close</div>
                    <div className="text-[#7F8691] text-[11px]">
                      {serviceStatus.installed
                        ? 'Keep window in tray on X (service stays running either way)'
                        : 'Keep GyroFlip running in the system tray when clicking X'}
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={config.minimize_to_tray}
                    onChange={(e) =>
                      updateConfig({ ...config, minimize_to_tray: e.target.checked })
                    }
                    className="accent-[#1E90FF] w-4 h-4 cursor-pointer ml-3"
                  />
                </label>
              </div>

              {/* Card 2: Gyro, Trigger & Diagnostics */}
              <div className="pill-surface rounded-2xl p-4 flex flex-col gap-3">
                <label
                  className={`flex items-center justify-between cursor-pointer rounded-xl p-1.5 -m-1.5 transition-all ${
                    usingControllerNav && focusedSystemIdx === (serviceStatus.installed ? 3 : 2)
                      ? 'ring-2 ring-[#1E90FF] bg-white/5'
                      : ''
                  }`}
                >
                  <div>
                    <div className="font-medium text-[#EAECEF]">Mouse-Like Gyro Response</div>
                    <div className="text-[#7F8691] text-[11px]">
                      Lifts fine micro-aim past game deadzones &amp; accelerates fast flicks
                    </div>
                  </div>
                  <input
                    type="checkbox"
                    checked={config.mouse_like_gyro}
                    onChange={(e) => updateConfig({ ...config, mouse_like_gyro: e.target.checked })}
                    className="accent-[#1E90FF] w-4 h-4 cursor-pointer ml-3"
                  />
                </label>

                <div className="h-px bg-white/5" />

                <label
                  className={`flex items-center justify-between cursor-pointer rounded-xl p-1.5 -m-1.5 transition-all ${
                    usingControllerNav && focusedSystemIdx === (serviceStatus.installed ? 4 : 3)
                      ? 'ring-2 ring-[#1E90FF] bg-white/5'
                      : ''
                  }`}
                >
                  <div>
                    <div className="font-medium text-[#EAECEF]">Start with Windows</div>
                    <div className="text-[#7F8691] text-[11px]">Launch minimized to system tray on login</div>
                  </div>
                  <input
                    type="checkbox"
                    checked={config.start_with_windows}
                    onChange={(e) => updateConfig({ ...config, start_with_windows: e.target.checked })}
                    className="accent-[#1E90FF] w-4 h-4 cursor-pointer"
                  />
                </label>

                <div className="h-px bg-white/5" />

                <div
                  className={`rounded-xl p-1.5 -m-1.5 transition-all ${
                    config.activation_input === 'always' ? 'opacity-45' : ''
                  } ${
                    usingControllerNav && focusedSystemIdx === (serviceStatus.installed ? 5 : 4)
                      ? 'ring-2 ring-[#1E90FF] bg-white/5'
                      : ''
                  }`}
                >
                  <div className="flex items-center justify-between mb-1">
                    <span className="font-medium text-[#EAECEF]">
                      In-App Trigger Threshold (LT / RT)
                    </span>
                    <span className="font-mono text-[#298CFF]">{config.trigger_threshold} / 255</span>
                  </div>
                  <div className="text-[11px] text-[#7F8691] mb-1.5">
                    {config.activation_input === 'always'
                      ? 'Disabled while Always Active is enabled'
                      : 'Only applies when LT or RT is selected in Hold / Toggle mode'}
                  </div>
                  <input
                    type="range"
                    min={5}
                    max={240}
                    disabled={config.activation_input === 'always'}
                    value={config.trigger_threshold}
                    onChange={(e) =>
                      updateConfig({ ...config, trigger_threshold: Number(e.target.value) })
                    }
                    className={`w-full accent-[#1E90FF] ${
                      config.activation_input === 'always' ? 'cursor-not-allowed' : 'cursor-pointer'
                    }`}
                  />
                </div>

                <div className="h-px bg-white/5" />

                <div
                  className={`rounded-xl p-1.5 -m-1.5 transition-all ${
                    usingControllerNav && focusedSystemIdx === (serviceStatus.installed ? 6 : 5)
                      ? 'ring-2 ring-[#1E90FF] bg-white/5'
                      : ''
                  }`}
                >
                  <div className="flex items-center justify-between mb-1">
                    <span className="font-medium text-[#EAECEF]">
                      Space Station Path (Optional)
                    </span>
                    <div className="flex items-center gap-3">
                      <button
                        onClick={() => setShowOnboarding(true)}
                        className="text-[11px] text-[#7F8691] hover:text-[#EAECEF] cursor-pointer"
                      >
                        Welcome Guide
                      </button>
                      <button
                        onClick={async () => {
                          const d = await invoke<string>('get_hidhide_diagnostics');
                          setHidhideDiag(d);
                        }}
                        className="text-[11px] text-[#298CFF] hover:underline cursor-pointer"
                      >
                        HidHide Diagnostics
                      </button>
                    </div>
                  </div>
                  <input
                    type="text"
                    placeholder="Auto-detected if installed in Program Files"
                    value={config.space_station_path}
                    onChange={(e) => updateConfig({ ...config, space_station_path: e.target.value })}
                    className="w-full px-3 py-1.5 rounded-lg bg-[#121417] border border-white/10 text-xs text-[#EAECEF] placeholder-[#7F8691]/60 focus:outline-none focus:border-[#1E90FF]"
                  />
                </div>
              </div>
            </div>

            {hidhideDiag && (
              <pre className="p-2.5 rounded-xl bg-[#121417] border border-white/10 text-[10px] font-mono text-[#EAECEF]/85 max-h-28 overflow-auto whitespace-pre-wrap select-text">
                {hidhideDiag}
              </pre>
            )}
          </div>
        )}
      </div>

      {/* Service Toggled Restart Notice Modal */}
      {serviceStoppedModal && (
        <div className="fixed inset-0 z-50 bg-black/70 backdrop-blur-sm flex items-center justify-center p-6">
          <div className="w-full max-w-md rounded-2xl bg-[#1E2228] border border-white/10 p-6 shadow-2xl space-y-4">
            <div className="flex items-center gap-2.5 text-[#EAECEF] font-semibold">
              <AlertCircle className="w-5 h-5 text-[#1E90FF]" />
              <span>
                {serviceLocked ? 'GyroFlip Turned Off' : 'GyroFlip Turned On'}
              </span>
            </div>
            <p className="text-xs text-[#EAECEF]/80 leading-relaxed">
              {serviceLocked
                ? 'The background service and controller cloaking are now turned off. Please restart Steam (or your PC) so games detect your physical Vader 5 Pro again.'
                : 'The background service and controller cloaking are now active. Please restart Steam (or your PC) if it was already open so games switch cleanly to the virtual Xbox 360 controller.'}
            </p>
            <div className="flex justify-end">
              <button
                onClick={() => setServiceStoppedModal(false)}
                className="px-4 py-2 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white cursor-pointer"
              >
                Got It
              </button>
            </div>
          </div>
        </div>
      )}

      {/* First-Run Onboarding Overlay */}
      {showOnboarding && (
        <OnboardingModal
          step={onboardingStep}
          setStep={setOnboardingStep}
          calibrated={config.calibration.calibrated}
          controllerConnected={telemetry.connected_physical}
          onComplete={finishOnboarding}
        />
      )}

      {/* Full-App-View Guided Calibration Wizard Overlay */}
      {wizardOpen && (
        <div className="absolute inset-0 z-50 gyroflip-bg flex flex-col items-center justify-center p-10">
          <div className="w-full max-w-md pill-surface rounded-2xl p-7 flex flex-col items-center text-center gap-5 shadow-2xl">
            <div className="flex items-center gap-2 text-[11px] uppercase tracking-wider text-[#298CFF] font-semibold">
              <span>Guided Stick Calibration</span>
            </div>

            {/* Step Indicator */}
            <div className="flex items-center gap-3 text-xs">
              <span className={calStatus.stage === 'idle' || calStatus.stage === 'sampling_center' ? 'text-[#298CFF] font-semibold' : 'text-[#7F8691]'}>
                1. Center
              </span>
              <span className="text-[#7F8691]/40">•</span>
              <span className={calStatus.stage === 'waiting_for_up' || calStatus.stage === 'sampling_up' ? 'text-[#298CFF] font-semibold' : 'text-[#7F8691]'}>
                2. Hold Up
              </span>
              <span className="text-[#7F8691]/40">•</span>
              <span className={calStatus.stage === 'completed' ? 'text-[#298CFF] font-semibold' : 'text-[#7F8691]'}>
                3. Done
              </span>
            </div>

            {/* Visual Stick Hint */}
            <svg viewBox="0 0 96 96" className="w-24 h-24">
              <circle cx="48" cy="48" r="40" fill="#121417" stroke="rgba(255,255,255,0.1)" strokeWidth="1.2" />
              <line x1="12" y1="48" x2="84" y2="48" stroke="rgba(255,255,255,0.08)" />
              <line x1="48" y1="12" x2="48" y2="84" stroke="rgba(255,255,255,0.08)" />
              {calStatus.stage === 'waiting_for_up' || calStatus.stage === 'sampling_up' ? (
                <>
                  <line x1="48" y1="48" x2="48" y2="16" stroke="#1E90FF" strokeWidth="2" />
                  <circle cx="48" cy="16" r="7" fill="#1E90FF" />
                </>
              ) : (
                <circle
                  cx="48"
                  cy="48"
                  r="7"
                  fill={calStatus.stage === 'completed' ? '#34D399' : '#EAECEF'}
                />
              )}
            </svg>

            <div className="space-y-1.5">
              <h3 className="text-base font-semibold text-[#EAECEF]">
                {calStatus.stage === 'idle' && 'Keep Right Stick Centered'}
                {calStatus.stage === 'sampling_center' && 'Sampling Center Position...'}
                {calStatus.stage === 'waiting_for_up' && 'Hold Right Stick Straight Up'}
                {calStatus.stage === 'sampling_up' && 'Capturing Up Position...'}
                {calStatus.stage === 'completed' && 'Calibration Complete'}
                {calStatus.stage === 'failed' && 'Calibration Failed'}
              </h3>
              <p className="text-xs text-[#7F8691] leading-relaxed">
                {calStatus.stage === 'idle' &&
                  'Do not touch the right thumbstick. Press A on your controller or click Continue.'}
                {calStatus.stage === 'waiting_for_up' &&
                  'Push and HOLD the right thumbstick straight up, then press A on your controller or click Capture Up.'}
                {(calStatus.stage === 'sampling_center' ||
                  calStatus.stage === 'sampling_up' ||
                  calStatus.stage === 'completed' ||
                  calStatus.stage === 'failed') &&
                  calStatus.message}
              </p>
            </div>

            {(calStatus.stage === 'sampling_center' || calStatus.stage === 'sampling_up') && (
              <div className="w-full h-1.5 bg-[#121417] rounded-full overflow-hidden">
                <div
                  className="h-full bg-[#1E90FF] transition-all duration-100"
                  style={{ width: `${Math.round(calStatus.progress * 100)}%` }}
                />
              </div>
            )}

            <div className="w-full flex items-center gap-3 pt-1">
              <button
                onClick={() => setWizardOpen(false)}
                className="px-4 py-2.5 rounded-xl bg-[#2A2E35] hover:bg-[#343942] text-xs font-medium text-[#7F8691] hover:text-[#EAECEF] transition-colors cursor-pointer flex items-center gap-2"
              >
                {telemetry.connected_physical && (
                  <kbd className="px-1.5 py-0.5 rounded-full border border-white/20 text-[10px] text-[#EAECEF]">B</kbd>
                )}
                <span>Cancel</span>
              </button>

              {(calStatus.stage === 'idle' || calStatus.stage === 'failed') && (
                <button
                  onClick={() => invoke('start_calibration_center')}
                  className="flex-1 py-2.5 px-4 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white transition-colors cursor-pointer flex items-center justify-center gap-2"
                >
                  {telemetry.connected_physical && (
                    <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">A</kbd>
                  )}
                  <span>{calStatus.stage === 'failed' ? 'Retry' : 'Continue'}</span>
                </button>
              )}

              {calStatus.stage === 'waiting_for_up' && (
                <button
                  onClick={() => invoke('start_calibration_up')}
                  className="flex-1 py-2.5 px-4 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white transition-colors cursor-pointer flex items-center justify-center gap-2"
                >
                  {telemetry.connected_physical && (
                    <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">A</kbd>
                  )}
                  <span>Capture Up</span>
                </button>
              )}

              {calStatus.stage === 'completed' && (
                <button
                  onClick={() => {
                    setWizardOpen(false);
                    setActiveTab('activation');
                  }}
                  className="flex-1 py-2.5 px-4 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white transition-colors cursor-pointer flex items-center justify-center gap-2"
                >
                  {telemetry.connected_physical && (
                    <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">A</kbd>
                  )}
                  <span>Finish</span>
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Bottom Action Bar & Status Footer */}
      <div className="px-6 pb-4 pt-1 flex items-center justify-between shrink-0">
        <div className="w-56 flex items-center gap-2 text-xs text-[#7F8691]">
          <span
            className={`w-2 h-2 rounded-full ${
              telemetry.activation_active && config.enabled
                ? 'bg-[#1E90FF] shadow-[0_0_8px_#1E90FF]'
                : telemetry.connected_physical
                ? 'bg-emerald-400'
                : 'bg-[#7F8691]/50'
            }`}
          />
          <span className="truncate">{telemetry.status_text}</span>
        </div>

        <button
          onClick={handleResetDefaults}
          className="pill-surface px-5 py-2 rounded-lg text-xs font-medium text-[#EAECEF]/85 hover:text-[#EAECEF] hover:bg-[#323740] transition-colors cursor-pointer"
        >
          Reset Defaults
        </button>

        <div className="w-56 flex items-center justify-end gap-3 text-[11px] text-[#7F8691]">
          <span>L / D-Pad Navigate</span>
          <span>
            <kbd className="px-1.5 py-0.5 rounded-full border border-white/15 text-[10px]">A</kbd> Confirm
          </span>
          <span>
            <kbd className="px-1.5 py-0.5 rounded-full border border-white/15 text-[10px]">B</kbd> Close
          </span>
        </div>
      </div>
    </div>
  );
}

export default App;
