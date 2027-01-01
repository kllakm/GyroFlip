import { useEffect, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  HardDrive,
  Minus,
  ShieldCheck,
  Trash2,
  X,
} from 'lucide-react';
import appLogo from './assets/app-logo.png';

interface SetupCheckInfo {
  isUninstallMode: boolean;
  installDir: string;
  version: string;
  hasEmbeddedPayload: boolean;
}

interface SetupProgress {
  step: string;
  progress: number;
  message: string;
  finished: boolean;
  error: string | null;
}

const STEPS = [
  { id: 'ready', label: 'Ready', icon: <ShieldCheck className="w-3.5 h-3.5" /> },
  { id: 'install', label: 'Install', icon: <HardDrive className="w-3.5 h-3.5" /> },
  { id: 'done', label: 'Done', icon: <CheckCircle2 className="w-3.5 h-3.5" /> },
];

export function App() {
  const [info, setInfo] = useState<SetupCheckInfo | null>(null);
  const [progress, setProgress] = useState<SetupProgress>({
    step: 'ready',
    progress: 0,
    message: 'Ready',
    finished: false,
    error: null,
  });
  const [running, setRunning] = useState(false);
  const [launchAfter, setLaunchAfter] = useState(true);
  const [startWithWindows, setStartWithWindows] = useState(false);
  const [createDesktopShortcut, setCreateDesktopShortcut] = useState(true);
  const [removeUserData, setRemoveUserData] = useState(false);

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

  const handleInstall = async () => {
    setRunning(true);
    await invoke('start_install', {
      startWithWindows,
      createDesktopShortcut,
    });
  };

  const handleUninstall = async () => {
    setRunning(true);
    await invoke('start_uninstall', { removeUserData });
  };

  const stepIndex = STEPS.findIndex((s) => s.id === progress.step);

  return (
    <div className="setup-bg w-full h-full rounded-xl flex flex-col overflow-hidden">
      {/* Frameless Titlebar */}
      <div data-tauri-drag-region className="h-9 px-4 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2 pointer-events-none">
          <img src={appLogo} alt="OpenStation" className="w-4 h-4 rounded-[3px]" />
          <span className="text-[11px] font-semibold tracking-wider uppercase text-[#7F8691]">
            {info?.isUninstallMode ? 'OpenStation Uninstaller' : 'OpenStation Setup'}
          </span>
          <span className="text-[10px] text-[#7F8691]/70">v{info?.version ?? '0.1.0'}</span>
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

      {/* Header */}
      <div className="text-center pt-1 pb-2 shrink-0 flex flex-col items-center">
        <img
          src={appLogo}
          alt="OpenStation"
          className="w-12 h-12 rounded-xl mb-1.5 shadow-[0_6px_22px_rgba(30,144,255,0.28)]"
        />
        <h1 className="text-lg font-semibold tracking-wide text-[#EAECEF]">
          OpenStation for Vader 5 Pro
        </h1>
        <div className="w-10 h-0.5 bg-[#1E90FF] mx-auto mt-1 rounded-full shadow-[0_0_10px_#1E90FF]" />
        <p className="text-xs text-[#7F8691] mt-1.5">
          {info?.isUninstallMode
            ? 'Remove OpenStation from this PC'
            : 'Fast, driver-free Windows configurator for Flydigi Vader 5 Pro'}
        </p>
      </div>

      {/* Stepper */}
      <div className="flex items-center justify-center gap-8 py-2 shrink-0">
        {STEPS.map((s, idx) => {
          const active =
            s.id === progress.step || (progress.finished && !progress.error && s.id === 'done');
          const passed = stepIndex > idx || (progress.finished && !progress.error);
          return (
            <div
              key={s.id}
              className={`flex flex-col items-center gap-1 text-[11px] font-medium ${
                active ? 'text-[#298CFF]' : passed ? 'text-[#EAECEF]/80' : 'text-[#7F8691]/70'
              }`}
            >
              <div
                className={`p-1.5 rounded-lg ${
                  active ? 'bg-[#1E90FF]/15 shadow-[0_0_12px_rgba(30,144,255,0.28)]' : ''
                }`}
              >
                {s.icon}
              </div>
              <span>{s.id === 'install' && info?.isUninstallMode ? 'Remove' : s.label}</span>
            </div>
          );
        })}
      </div>

      {/* Main Content */}
      <div className="flex-1 px-8 py-2 flex flex-col justify-center gap-3">
        {!info ? (
          <div className="text-center text-xs text-[#7F8691]">Preparing setup...</div>
        ) : info.isUninstallMode ? (
          <div className="card-surface rounded-2xl p-4 flex flex-col gap-3 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-[#EAECEF]">Install Folder</span>
              <span className="font-mono text-[#EAECEF]/80">{info.installDir}</span>
            </div>
            <div className="h-px bg-white/5" />
            <label className="flex items-center gap-2.5 cursor-pointer text-[#EAECEF]/90">
              <input
                type="checkbox"
                checked={removeUserData}
                onChange={(e) => setRemoveUserData(e.target.checked)}
                className="accent-rose-500 w-3.5 h-3.5 cursor-pointer"
              />
              <span>Also delete saved profile backups and PC settings (%APPDATA%\OpenStation)</span>
            </label>
          </div>
        ) : (
          <>
            <div className="card-surface rounded-2xl p-4 flex flex-col gap-2.5 text-xs">
              <div className="flex items-center justify-between">
                <span className="text-[#EAECEF]">Kernel Drivers Required</span>
                <span className="text-emerald-400 font-medium">None (100% user-mode HID)</span>
              </div>
              <div className="h-px bg-white/5" />
              <div className="flex items-center justify-between text-[11px] text-[#7F8691]">
                <span>Install Location</span>
                <span className="font-mono text-[#EAECEF]/80">{info.installDir}</span>
              </div>
            </div>

            {!running && !progress.finished && (
              <div className="flex flex-col gap-2 px-1 text-xs text-[#EAECEF]/90">
                <div className="flex items-center justify-center gap-6">
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={launchAfter}
                      onChange={(e) => setLaunchAfter(e.target.checked)}
                      className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                    />
                    <span>Launch OpenStation now</span>
                  </label>
                  <label className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={createDesktopShortcut}
                      onChange={(e) => setCreateDesktopShortcut(e.target.checked)}
                      className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                    />
                    <span>Desktop shortcut</span>
                  </label>
                </div>
                <label className="flex items-center justify-center gap-2 cursor-pointer text-[#B5BCC7]">
                  <input
                    type="checkbox"
                    checked={startWithWindows}
                    onChange={(e) => setStartWithWindows(e.target.checked)}
                    className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                  />
                  <span>Start minimized in system tray with Windows</span>
                </label>
              </div>
            )}
          </>
        )}

        {/* Progress */}
        {(running || progress.finished) && (
          <div className="flex flex-col gap-1.5 mt-1">
            <div className="flex items-center justify-between text-xs">
              <span
                className={
                  progress.error ? 'text-rose-400 flex items-center gap-1.5' : 'text-[#EAECEF]'
                }
              >
                {progress.error && <AlertTriangle className="w-3.5 h-3.5" />}
                {progress.message}
              </span>
              <span className="font-mono text-[#7F8691]">
                {Math.round(progress.progress * 100)}%
              </span>
            </div>
            <div className="h-1.5 w-full bg-[#121417] rounded-full overflow-hidden">
              <div
                className={`h-full transition-all duration-200 ${
                  progress.error ? 'bg-rose-500' : 'bg-[#1E90FF] shadow-[0_0_10px_#1E90FF]'
                }`}
                style={{ width: `${Math.round(progress.progress * 100)}%` }}
              />
            </div>
          </div>
        )}
      </div>

      {/* Footer */}
      <div className="px-8 pb-6 pt-2 flex justify-center shrink-0">
        {progress.finished ? (
          <button
            onClick={async () => {
              if (!info?.isUninstallMode && !progress.error && launchAfter) {
                await invoke('launch_installed_app');
              }
              appWindow.close();
            }}
            className="px-8 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.35)] transition-all cursor-pointer"
          >
            Finish &amp; Close
          </button>
        ) : info?.isUninstallMode ? (
          <button
            onClick={handleUninstall}
            disabled={running}
            className="px-8 py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-xs font-semibold text-white flex items-center gap-2 transition-all cursor-pointer"
          >
            <Trash2 className="w-3.5 h-3.5" />
            {running ? 'Uninstalling...' : 'Uninstall OpenStation'}
          </button>
        ) : (
          <button
            onClick={handleInstall}
            disabled={running || !info}
            className="px-9 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] disabled:opacity-50 text-xs font-semibold text-white flex items-center gap-2 shadow-[0_0_20px_rgba(30,144,255,0.35)] transition-all cursor-pointer"
          >
            <Download className="w-3.5 h-3.5" />
            {running ? 'Installing...' : 'Install OpenStation'}
          </button>
        )}
      </div>
    </div>
  );
}

export default App;
