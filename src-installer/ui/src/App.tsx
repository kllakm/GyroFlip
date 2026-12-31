import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  CheckCircle2,
  Cpu,
  Download,
  HardDrive,
  Minus,
  ShieldCheck,
  Trash2,
  X,
  AlertTriangle,
} from 'lucide-react';

interface InstalledDriversRecord {
  vigem_installed_by_gyroflip: boolean;
  hidhide_installed_by_gyroflip: boolean;
}

interface SetupCheckInfo {
  is_uninstall_mode: boolean;
  install_dir: string;
  vigem_detected: boolean;
  hidhide_detected: boolean;
  installed_drivers: InstalledDriversRecord;
  has_embedded_payload: boolean;
}

interface SetupProgress {
  step: string;
  progress: number;
  message: string;
  finished: boolean;
  error: string | null;
}

const STEPS = [
  { id: 'check', label: 'Check', icon: <ShieldCheck className="w-3.5 h-3.5" /> },
  { id: 'drivers', label: 'Drivers', icon: <Cpu className="w-3.5 h-3.5" /> },
  { id: 'install', label: 'Install', icon: <HardDrive className="w-3.5 h-3.5" /> },
  { id: 'done', label: 'Done', icon: <CheckCircle2 className="w-3.5 h-3.5" /> },
];

export function App() {
  const [info, setInfo] = useState<SetupCheckInfo | null>(null);
  const [progress, setProgress] = useState<SetupProgress>({
    step: 'check',
    progress: 0,
    message: 'Ready',
    finished: false,
    error: null,
  });
  const [running, setRunning] = useState(false);
  const [launchAfter, setLaunchAfter] = useState(true);
  const [restartAfter, setRestartAfter] = useState(true);
  const [startWithWindows, setStartWithWindows] = useState(false);

  const appWindow = getCurrentWindow();

  useEffect(() => {
    invoke<SetupCheckInfo>('get_setup_info').then(setInfo).catch(console.error);
  }, []);

  useEffect(() => {
    if (!running) return;
    const timer = setInterval(() => {
      invoke<SetupProgress>('get_progress')
        .then((p) => {
          setProgress(p);
          if (p.finished) {
            setRunning(false);
          }
        })
        .catch(() => {});
    }, 100);
    return () => clearInterval(timer);
  }, [running]);

  const needsReboot = Boolean(info && (!info.vigem_detected || !info.hidhide_detected));

  const handleInstall = async () => {
    setRunning(true);
    await invoke('start_install', {
      launchAfter: needsReboot ? false : launchAfter,
      startWithWindows,
    });
  };

  const handleUninstall = async () => {
    setRunning(true);
    await invoke('start_uninstall');
  };

  const stepIndex = STEPS.findIndex((s) => s.id === progress.step);

  return (
    <div className="setup-bg w-full h-full rounded-xl flex flex-col overflow-hidden">
      {/* Frameless Titlebar */}
      <div data-tauri-drag-region className="h-9 px-4 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2 pointer-events-none">
          <svg viewBox="-26 -20 52 44" className="w-3.5 h-3.5">
            <path d="M -22 -16 L -4 -6 L -6 18 L -11 10 L -10 -2 L -19 -8 Z" fill="#298CFF" />
            <path d="M 22 -16 L 4 -6 L 6 18 L 11 10 L 10 -2 L 19 -8 Z" fill="#1E90FF" />
          </svg>
          <span className="text-[11px] font-semibold tracking-wider uppercase text-[#7F8691]">
            {info?.is_uninstall_mode ? 'GyroFlip Uninstaller' : 'GyroFlip Setup'}
          </span>
          <span className="text-[10px] text-[#7F8691]/70">v0.1.0</span>
        </div>
        <div className="flex items-center gap-1">
          <button
            onClick={() => appWindow.minimize()}
            className="w-7 h-7 rounded-md flex items-center justify-center text-[#7F8691] hover:text-[#EAECEF] hover:bg-white/5 cursor-pointer"
          >
            <Minus className="w-3.5 h-3.5" />
          </button>
          <button
            onClick={() => appWindow.close()}
            className="w-7 h-7 rounded-md flex items-center justify-center text-[#7F8691] hover:text-[#EAECEF] hover:bg-white/10 cursor-pointer"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      </div>

      {/* Centered Header with GyroFlip Logo */}
      <div className="text-center pt-1 pb-2 shrink-0 flex flex-col items-center">
        <div className="w-10 h-10 rounded-xl bg-[#16191E] border border-white/10 flex items-center justify-center mb-1.5 shadow-[0_4px_16px_rgba(30,144,255,0.2)]">
          <svg viewBox="-26 -20 52 44" className="w-6 h-6">
            <path
              d="M -22 -16 L -4 -6 L -6 18 L -11 10 L -10 -2 L -19 -8 Z M -15 -2 L -11 2 L -11 8 L -15 4 Z"
              fill="#298CFF"
            />
            <path
              d="M 22 -16 L 4 -6 L 6 18 L 11 10 L 10 -2 L 19 -8 Z M 15 -2 L 11 2 L 11 8 L 15 4 Z"
              fill="#1E90FF"
            />
          </svg>
        </div>
        <h1 className="text-lg font-semibold tracking-wide text-[#EAECEF]">GyroFlip</h1>
        <div className="w-10 h-0.5 bg-[#1E90FF] mx-auto mt-1 rounded-full shadow-[0_0_10px_#1E90FF]" />
        <p className="text-xs text-[#7F8691] mt-1.5">
          {info?.is_uninstall_mode
            ? 'Remove GyroFlip and restore default controller configuration'
            : 'Independent Gyro Y-Axis Inverter for Flydigi Vader 5 Pro'}
        </p>
      </div>

      {/* Horizontal Step Indicator */}
      <div className="flex items-center justify-center gap-6 py-2 shrink-0">
        {STEPS.map((s, idx) => {
          const active = s.id === progress.step || (progress.finished && !progress.error && s.id === 'done');
          const passed = stepIndex > idx || (progress.finished && !progress.error);
          return (
            <div
              key={s.id}
              className={`flex flex-col items-center gap-1 text-[11px] font-medium ${
                active
                  ? 'text-[#298CFF]'
                  : passed
                  ? 'text-[#EAECEF]/80'
                  : 'text-[#7F8691]/70'
              }`}
            >
              <div
                className={`p-1.5 rounded-lg ${
                  active ? 'bg-[#1E90FF]/15 shadow-[0_0_12px_rgba(30,144,255,0.28)]' : ''
                }`}
              >
                {s.icon}
              </div>
              <span>{s.id === 'install' && info?.is_uninstall_mode ? 'Remove' : s.label}</span>
            </div>
          );
        })}
      </div>

      {/* Main Card */}
      <div className="flex-1 px-8 py-2 flex flex-col justify-center gap-3">
        {!info ? (
          <div className="text-center text-xs text-[#7F8691]">Inspecting system...</div>
        ) : info.is_uninstall_mode ? (
          <div className="card-surface rounded-2xl p-4 flex flex-col gap-2.5 text-xs">
            <div className="text-[11px] uppercase tracking-wider text-[#7F8691] font-semibold">
              Components Scheduled for Removal
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[#EAECEF]">GyroFlip Application &amp; Config</span>
              <span className="text-rose-400 font-medium">Will remove</span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[#EAECEF]">ViGEmBus Virtual Bus Driver</span>
              <span
                className={
                  info.installed_drivers.vigem_installed_by_gyroflip
                    ? 'text-rose-400 font-medium'
                    : 'text-[#7F8691]'
                }
              >
                {info.installed_drivers.vigem_installed_by_gyroflip
                  ? 'Will uninstall (added by GyroFlip)'
                  : 'Keep (pre-existing / external)'}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-[#EAECEF]">HidHide Cloaking Driver</span>
              <span
                className={
                  info.installed_drivers.hidhide_installed_by_gyroflip
                    ? 'text-rose-400 font-medium'
                    : 'text-[#7F8691]'
                }
              >
                {info.installed_drivers.hidhide_installed_by_gyroflip
                  ? 'Will uninstall (added by GyroFlip)'
                  : 'Keep (pre-existing / external)'}
              </span>
            </div>
          </div>
        ) : (
          <>
            <div className="card-surface rounded-2xl p-4 flex flex-col gap-2.5 text-xs">
              <div className="flex items-center justify-between">
                <span className="text-[#EAECEF]">ViGEmBus Virtual Controller Driver</span>
                <span className={info.vigem_detected ? 'text-emerald-400 font-medium' : 'text-[#298CFF] font-medium'}>
                  {info.vigem_detected ? 'Detected' : 'Will install silently'}
                </span>
              </div>
              <div className="h-px bg-white/5" />
              <div className="flex items-center justify-between">
                <span className="text-[#EAECEF]">HidHide Device Cloaking Driver</span>
                <span className={info.hidhide_detected ? 'text-emerald-400 font-medium' : 'text-[#298CFF] font-medium'}>
                  {info.hidhide_detected ? 'Detected' : 'Will install silently'}
                </span>
              </div>
              <div className="h-px bg-white/5" />
              <div className="flex items-center justify-between text-[11px] text-[#7F8691]">
                <span>Install Location</span>
                <span className="font-mono text-[#EAECEF]/80">{info.install_dir}</span>
              </div>
            </div>

            {!running && !progress.finished && (
              <div className="flex items-center justify-center gap-6 text-xs text-[#EAECEF]/90">
                {needsReboot ? (
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={restartAfter}
                      onChange={(e) => setRestartAfter(e.target.checked)}
                      className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                    />
                    <span>Restart PC after install (Recommended)</span>
                  </label>
                ) : (
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={launchAfter}
                      onChange={(e) => setLaunchAfter(e.target.checked)}
                      className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                    />
                    <span>Launch GyroFlip now</span>
                  </label>
                )}
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={startWithWindows}
                    onChange={(e) => setStartWithWindows(e.target.checked)}
                    className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                  />
                  <span>Launch UI with Windows</span>
                </label>
              </div>
            )}
          </>
        )}

        {/* Slim Animated Progress Bar */}
        {(running || progress.finished) && (
          <div className="flex flex-col gap-1.5 mt-1">
            <div className="flex items-center justify-between text-xs">
              <span className={progress.error ? 'text-rose-400 flex items-center gap-1.5' : 'text-[#EAECEF]'}>
                {progress.error && <AlertTriangle className="w-3.5 h-3.5" />}
                {progress.message}
              </span>
              <span className="font-mono text-[#7F8691]">
                {Math.round(progress.progress * 100)}%
              </span>
            </div>
            <div className="h-1.5 w-full bg-[#121417] rounded-full overflow-hidden border border-white/5">
              <div
                className={`h-full transition-all duration-200 ${
                  progress.error
                    ? 'bg-rose-500'
                    : 'bg-[#1E90FF] shadow-[0_0_10px_#1E90FF]'
                }`}
                style={{ width: `${Math.round(progress.progress * 100)}%` }}
              />
            </div>
          </div>
        )}
      </div>

      {/* Footer Action Button */}
      <div className="px-8 pb-6 pt-2 flex justify-center shrink-0">
        {progress.finished ? (
          <button
            onClick={async () => {
              if (!info?.is_uninstall_mode && !progress.error) {
                if (needsReboot && restartAfter) {
                  await invoke('reboot_now');
                } else if (!needsReboot && launchAfter) {
                  await invoke('launch_installed_app');
                }
              }
              appWindow.close();
            }}
            className="px-8 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.35)] transition-all cursor-pointer"
          >
            {!info?.is_uninstall_mode && needsReboot && restartAfter && !progress.error
              ? 'Finish & Restart PC'
              : 'Finish & Close'}
          </button>
        ) : info?.is_uninstall_mode ? (
          <button
            onClick={handleUninstall}
            disabled={running}
            className="px-8 py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-xs font-semibold text-white flex items-center gap-2 transition-all cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            {running ? 'Uninstalling...' : 'Uninstall GyroFlip'}
          </button>
        ) : (
          <button
            onClick={handleInstall}
            disabled={running || !info}
            className="px-9 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] disabled:opacity-50 text-xs font-semibold text-white flex items-center gap-2 shadow-[0_0_20px_rgba(30,144,255,0.35)] transition-all cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            {running ? 'Installing...' : 'Install GyroFlip'}
          </button>
        )}
      </div>
    </div>
  );
}

export default App;
