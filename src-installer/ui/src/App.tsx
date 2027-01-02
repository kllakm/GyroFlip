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
import vaderFront from './assets/vader5pro-front.png';

interface SetupCheckInfo {
  isUninstallMode: boolean;
  installDir: string;
  version: string;
  hasEmbeddedPayload: boolean;
  installedVersion: string | null;
  isExistingInstall: boolean;
  autostartEnabled: boolean;
  desktopShortcutExists: boolean;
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
    invoke<SetupCheckInfo>('get_setup_info')
      .then((data) => {
        setInfo(data);
        setStartWithWindows(data.autostartEnabled);
        if (data.isExistingInstall) {
          setCreateDesktopShortcut(data.desktopShortcutExists);
        }
      })
      .catch(console.error);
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
  const isUpgrade = Boolean(info && !info.isUninstallMode && info.isExistingInstall);
  const isSameVersion = Boolean(
    isUpgrade && info?.installedVersion && info.installedVersion === info.version
  );

  const subtitle = info?.isUninstallMode
    ? 'Remove OpenStation from this PC'
    : isSameVersion
      ? `v${info!.version} is already installed — reinstall or repair`
      : isUpgrade && info?.installedVersion
        ? `Update installed v${info.installedVersion} → v${info.version}`
        : isUpgrade
          ? `Existing installation found — update to v${info!.version}`
          : 'Windows configurator for Flydigi Vader 5 Pro';

  const installStepLabel = info?.isUninstallMode
    ? 'Remove'
    : isSameVersion
      ? 'Reinstall'
      : isUpgrade
        ? 'Update'
        : 'Install';

  const installBadge = isSameVersion
    ? `Installed v${info!.version}`
    : isUpgrade && info?.installedVersion
      ? `v${info.installedVersion} → v${info.version}`
      : isUpgrade
        ? 'Existing install'
        : null;

  const actionLabel = isSameVersion
    ? running
      ? 'Reinstalling...'
      : 'Reinstall OpenStation'
    : isUpgrade
      ? running
        ? 'Updating...'
        : 'Update OpenStation'
      : running
        ? 'Installing...'
        : 'Install OpenStation';

  return (
    <div className="setup-bg w-full h-full rounded-xl flex flex-col overflow-hidden border border-white/10">
      {/* Frameless Titlebar */}
      <div data-tauri-drag-region className="h-9 px-4 flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2 pointer-events-none">
          <img src={appLogo} alt="OpenStation" className="w-4 h-4 rounded-[3px]" />
          <span className="text-[11px] font-semibold tracking-wider uppercase text-[#7F8691]">
            {info?.isUninstallMode ? 'OpenStation Uninstaller' : 'OpenStation Setup'}
          </span>
          <span className="text-[10px] text-[#7F8691]/70">v{info?.version ?? '0.1.6'}</span>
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

      {/* Main Two-Column Content */}
      <div className="flex-1 flex min-h-0 px-5 pb-5 pt-1 gap-5">
        {/* Left: Hero Controller Showcase */}
        <div
          className="w-[43%] shrink-0 rounded-2xl border border-white/7 flex flex-col items-center justify-between p-4 relative overflow-hidden"
          style={{
            background:
              'radial-gradient(ellipse 85% 65% at 50% 46%, rgba(30, 144, 255, 0.22) 0%, rgba(20, 23, 28, 0.85) 68%, rgba(15, 17, 21, 0.96) 100%)',
          }}
        >
          <div className="w-full flex items-center justify-between text-[10px] font-medium tracking-wider uppercase text-[#8A94A3]">
            <span>Flydigi</span>
            <span className="font-mono text-[#7FC4FF]/90">v{info?.version ?? '0.1.6'}</span>
          </div>

          <img
            src={vaderFront}
            alt="Flydigi Vader 5 Pro"
            draggable={false}
            className="w-[108%] max-w-none select-none object-contain my-auto drop-shadow-[0_14px_24px_rgba(0,0,0,0.65)]"
          />

          <div className="w-full text-center">
            <div className="text-[11px] font-semibold tracking-wide text-[#EAECEF]/90">
              Vader 5 Pro
            </div>
            <div className="text-[10px] text-[#7F8691]">
              Onboard profiles · Gyro · Haptics
            </div>
          </div>
        </div>

        {/* Right: Installer Controls */}
        <div className="flex-1 flex flex-col justify-between py-1 min-w-0">
          {/* Header */}
          <div className="flex flex-col gap-1.5">
            <div className="flex items-center gap-2.5">
              <img
                src={appLogo}
                alt="OpenStation"
                className="w-9 h-9 rounded-xl shadow-[0_6px_18px_rgba(30,144,255,0.28)]"
              />
              <div>
                <h1 className="text-[17px] font-semibold leading-tight tracking-wide text-[#EAECEF]">
                  OpenStation
                </h1>
                <p className="text-[11px] text-[#7F8691]">{subtitle}</p>
              </div>
            </div>
            <div className="w-10 h-0.5 bg-[#1E90FF] mt-1 rounded-full shadow-[0_0_8px_#1E90FF]" />
          </div>

          {/* Stepper */}
          <div className="flex items-center gap-2 py-1">
            {STEPS.map((s, idx) => {
              const active =
                s.id === progress.step || (progress.finished && !progress.error && s.id === 'done');
              const passed = stepIndex > idx || (progress.finished && !progress.error);
              return (
                <div key={s.id} className="flex items-center gap-2 flex-1 last:flex-none">
                  <div
                    className={`flex items-center gap-1.5 text-[11px] font-medium ${
                      active
                        ? 'text-[#3B9BFF]'
                        : passed
                          ? 'text-[#EAECEF]/85'
                          : 'text-[#7F8691]/65'
                    }`}
                  >
                    <div
                      className={`p-1 rounded-md ${
                        active ? 'bg-[#1E90FF]/15 shadow-[0_0_10px_rgba(30,144,255,0.25)]' : ''
                      }`}
                    >
                      {s.icon}
                    </div>
                    <span>{s.id === 'install' ? installStepLabel : s.label}</span>
                  </div>
                  {idx < STEPS.length - 1 && (
                    <div
                      className={`h-px flex-1 ${
                        passed ? 'bg-[#1E90FF]/50' : 'bg-white/10'
                      }`}
                    />
                  )}
                </div>
              );
            })}
          </div>

          {/* Body */}
          <div className="flex flex-col gap-3">
            {!info ? (
              <div className="text-xs text-[#7F8691] py-4">Preparing setup...</div>
            ) : info.isUninstallMode ? (
              <div className="card-surface rounded-xl p-3.5 flex flex-col gap-3 text-xs">
                <div className="flex flex-col gap-1">
                  <span className="text-[10px] uppercase tracking-wider text-[#7F8691]">
                    Install Folder
                  </span>
                  <span className="font-mono text-[11px] text-[#EAECEF]/90 truncate">
                    {info.installDir}
                  </span>
                </div>
                <div className="h-px bg-white/5" />
                <label className="flex items-start gap-2.5 cursor-pointer text-[#EAECEF]/90 text-[11px] leading-snug">
                  <input
                    type="checkbox"
                    checked={removeUserData}
                    onChange={(e) => setRemoveUserData(e.target.checked)}
                    className="accent-rose-500 w-3.5 h-3.5 mt-0.5 cursor-pointer shrink-0"
                  />
                  <span>Also delete saved backups and profile library (%APPDATA%\OpenStation)</span>
                </label>
              </div>
            ) : (
              <>
                <div className="card-surface rounded-xl p-3.5 flex flex-col gap-1 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[10px] uppercase tracking-wider text-[#7F8691]">
                      Install Location
                    </span>
                    {installBadge && (
                      <span className="text-[10px] font-medium px-2 py-0.5 rounded-full bg-[#1E90FF]/15 text-[#7FC4FF] border border-[#1E90FF]/25 shrink-0">
                        {installBadge}
                      </span>
                    )}
                  </div>
                  <span
                    className="font-mono text-[11px] text-[#EAECEF]/90 truncate"
                    title={info.installDir}
                  >
                    {info.installDir}
                  </span>
                </div>

                {!running && !progress.finished && (
                  <div className="flex flex-col gap-2 px-0.5 text-[11.5px] text-[#D8DDE6]">
                    <label className="flex items-center gap-2.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={launchAfter}
                        onChange={(e) => setLaunchAfter(e.target.checked)}
                        className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                      />
                      <span>Launch OpenStation when finished</span>
                    </label>
                    <label className="flex items-center gap-2.5 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={createDesktopShortcut}
                        onChange={(e) => setCreateDesktopShortcut(e.target.checked)}
                        className="accent-[#1E90FF] w-3.5 h-3.5 cursor-pointer"
                      />
                      <span>Create Desktop shortcut</span>
                    </label>
                    <label className="flex items-center gap-2.5 cursor-pointer text-[#A6AEBB]">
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
              <div className="flex flex-col gap-1.5">
                <div className="flex items-center justify-between text-[11px]">
                  <span
                    className={
                      progress.error
                        ? 'text-rose-400 flex items-center gap-1.5'
                        : 'text-[#EAECEF]'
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

          {/* Action Footer */}
          <div className="flex items-center justify-end gap-2 pt-1">
            {progress.finished ? (
              <button
                onClick={async () => {
                  if (!info?.isUninstallMode && !progress.error && launchAfter) {
                    await invoke('launch_installed_app');
                  }
                  appWindow.close();
                }}
                className="w-full py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.32)] transition-all cursor-pointer"
              >
                Finish &amp; Close
              </button>
            ) : info?.isUninstallMode ? (
              <button
                onClick={handleUninstall}
                disabled={running}
                className="w-full py-2.5 rounded-xl bg-rose-600 hover:bg-rose-500 disabled:opacity-50 text-xs font-semibold text-white flex items-center justify-center gap-2 transition-all cursor-pointer"
              >
                <Trash2 className="w-3.5 h-3.5" />
                {running ? 'Uninstalling...' : 'Uninstall OpenStation'}
              </button>
            ) : (
              <button
                onClick={handleInstall}
                disabled={running || !info}
                className="w-full py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] disabled:opacity-50 text-xs font-semibold text-white flex items-center justify-center gap-2 shadow-[0_0_20px_rgba(30,144,255,0.32)] transition-all cursor-pointer"
              >
                <Download className="w-3.5 h-3.5" />
                {actionLabel}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

export default App;
