import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  CheckCircle2,
  Download,
  Loader2,
  RefreshCw,
  RotateCcw,
  ShieldCheck,
  Usb,
  Wifi,
} from 'lucide-react';
import { api } from '../api';
import type { FirmwareProgressDto, FirmwareWizardStatusDto } from '../types';

interface Props {
  onClose: () => void;
  onDeviceUpdated: () => Promise<void>;
}

export const FirmwareWizardModal: React.FC<Props> = ({ onClose, onDeviceUpdated }) => {
  const [mode, setMode] = useState<'upgrade' | 'rollback'>('upgrade');
  const [status, setStatus] = useState<FirmwareWizardStatusDto | null>(null);
  const [progress, setProgress] = useState<FirmwareProgressDto | null>(null);
  const [scanning, setScanning] = useState(false);
  const [localInstaller, setLocalInstaller] = useState('');
  const [showLocal, setShowLocal] = useState(false);
  const [confirmWired, setConfirmWired] = useState(false);
  const [confirmReceiver, setConfirmReceiver] = useState(false);
  const [confirmRollback, setConfirmRollback] = useState(false);
  const [showLog, setShowLog] = useState(false);

  const onDeviceUpdatedRef = useRef(onDeviceUpdated);
  onDeviceUpdatedRef.current = onDeviceUpdated;

  const inspect = useCallback(async () => {
    setScanning(true);
    try {
      const s = await api.inspectFirmwareWizard();
      setStatus(s);
      return s;
    } finally {
      setScanning(false);
    }
  }, []);

  const inspectRef = useRef(inspect);
  inspectRef.current = inspect;

  useEffect(() => {
    inspect();
    api
      .getFirmwareProgress()
      .then((p) => {
        if (p.busy || p.done || Boolean(p.error)) {
          setProgress(p);
        }
      })
      .catch(() => {});
  }, [inspect]);

  // Non-overlapping polling loop while an operation is active.
  // Refs keep inline parent callbacks from tearing down polling mid-operation.
  useEffect(() => {
    if (!progress?.busy) return;
    let cancelled = false;
    let timer: number | undefined;

    const poll = async () => {
      try {
        const next = await api.getFirmwareProgress();
        if (cancelled) return;
        setProgress(next);
        if (!next.busy) {
          try {
            await onDeviceUpdatedRef.current();
          } catch {
            // ignore if disconnected or legacy dongle cannot serve full snapshots
          }
          if (!cancelled) {
            await inspectRef.current().catch(() => {});
          }
          return;
        }
      } catch {
        // ignore transient poll errors and retry
      }
      if (!cancelled) {
        timer = window.setTimeout(poll, 250);
      }
    };

    timer = window.setTimeout(poll, 250);
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [progress?.busy]);

  const startKitPrep = async () => {
    try {
      await api.prepareFirmwareKit(localInstaller.trim() || undefined);
      setProgress(await api.getFirmwareProgress());
    } catch (e) {
      setProgress({
        busy: false,
        operation: 'prepare_kit',
        stage: 'error',
        percent: 0,
        currentPhase: null,
        message: String(e),
        logLines: [],
        error: String(e),
        wroteToFlash: false,
        recoveryHint: null,
        done: false,
      });
    }
  };

  const startOp = async (op: 'controller' | 'receiver' | 'rollback_main' | 'rollback_si') => {
    try {
      await api.runFirmwareOperation(op);
      setConfirmWired(false);
      setConfirmReceiver(false);
      setConfirmRollback(false);
      setProgress(await api.getFirmwareProgress());
    } catch (e) {
      setProgress({
        busy: false,
        operation: op,
        stage: 'error',
        percent: 0,
        currentPhase: null,
        message: String(e),
        logLines: [],
        error: String(e),
        wroteToFlash: false,
        recoveryHint:
          'Nothing was written to flash. Unplug USB-C, hold Start for 8 seconds until the LED turns off, wait 20 seconds, reconnect directly to a motherboard USB port, and click Re-scan & Resume.',
        done: false,
      });
    }
  };

  const busy = Boolean(progress?.busy);
  const showProgressStrip = Boolean(
    progress && (progress.busy || progress.done || Boolean(progress.error))
  );
  const showProgressBar = Boolean(
    progress &&
      (progress.busy ||
        progress.done ||
        (progress.operation !== 'rescan' && progress.operation !== 'restart_admin'))
  );
  const info = status?.info;
  const kitReady = Boolean(status?.kit.ready);
  const singleF5 = (status?.usb.vaderCount ?? 0) === 1;
  const pendingControllerSteps = (status?.controllerPlan ?? []).filter((p) => !p.skipped);
  const pendingReceiverSteps = (status?.receiverPlan ?? []).filter((p) => !p.skipped);
  const isAdmin = Boolean(status?.isAdmin);
  const needsAdminForUpgrade = pendingControllerSteps.some((p) => p.kind === 'si') && !isAdmin;
  const needsAdminForRollbackSi = Boolean(status?.canRollbackSi) && !isAdmin;

  const handleRestartAdmin = async () => {
    try {
      await api.restartAsAdministrator();
    } catch (e) {
      setProgress({
        busy: false,
        operation: 'restart_admin',
        stage: 'error',
        percent: 0,
        currentPhase: null,
        message: String(e),
        logLines: [],
        error: String(e),
        wroteToFlash: false,
        recoveryHint: null,
        done: false,
      });
    }
  };

  return (
    <div className="flex flex-1 flex-col overflow-hidden bg-transparent">
      {/* Header */}
      <div className="flex shrink-0 items-center justify-between border-b border-white/8 bg-black/20 px-6 py-4">
        <div className="flex items-center gap-3.5">
          <button
            disabled={busy}
            onClick={onClose}
            className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-35"
            title="Back"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            Back
          </button>
          <div>
            <h2 className="text-base font-bold text-white">
              Official Firmware Upgrade &amp; Rollback Wizard
            </h2>
            <p className="text-xs text-zinc-400">
              SHA-256 verified official Flydigi 7.1.5.4 ↔ 7.2.2.8 transitions (zero unsigned firmware)
            </p>
          </div>
        </div>
        <button
          disabled={busy || scanning}
          onClick={async () => {
            setProgress(null);
            try {
              await onDeviceUpdated();
            } catch {
              // Continue to inspect() even if full profile read fails (e.g. old dongle).
            }
            const s = await api.inspectFirmwareWizard().catch(() => null);
            if (s) {
              setStatus(s);
              if (!s.connected) {
                const msg =
                  s.usb.vaderCount === 0
                    ? 'No Vader 5 Pro or 2.4 GHz receiver USB device detected. Plug in USB-C or the 2.4 GHz dongle, then click Re-scan & Resume.'
                    : 'Vader 5 Pro USB device detected, but controller did not reply. Switch the controller on / wake it up, then click Re-scan & Resume.';
                setProgress({
                  busy: false,
                  operation: 'rescan',
                  stage: 'error',
                  percent: 0,
                  currentPhase: null,
                  message: msg,
                  logLines: [],
                  error: 'Device not detected.',
                  wroteToFlash: false,
                  recoveryHint: null,
                  done: false,
                });
              }
            }
          }}
          className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium disabled:opacity-45"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${scanning ? 'animate-spin' : ''}`} />
          Re-scan &amp; Resume
        </button>
      </div>

      {/* Pinned Live Progress / Error Recovery Strip (hidden when idle) */}
      {showProgressStrip && progress && (
        <div className="shrink-0 border-b border-white/8 bg-[#16191D] px-6 py-3">
          <div className="mx-auto flex w-full max-w-[1200px] flex-col gap-2">
            <div className="flex items-center justify-between text-xs">
              <div className="flex items-center gap-2 font-medium text-white">
                {progress.busy ? (
                  <Loader2 className="h-4 w-4 shrink-0 animate-spin text-[#1E90FF]" />
                ) : progress.error ? (
                  <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-rose-400" />
                ) : (
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                )}
                <span className="truncate">{progress.message}</span>
              </div>
              {showProgressBar && (
                <span className="ml-2 shrink-0 font-mono text-[11px] text-zinc-400">
                  {Math.round(progress.percent)}%
                </span>
              )}
            </div>
            {showProgressBar && (
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/10">
                <div
                  className={`h-full transition-all duration-200 ${
                    progress.error
                      ? 'bg-rose-500'
                      : progress.done
                        ? 'bg-emerald-400'
                        : 'bg-[#1E90FF]'
                  }`}
                  style={{ width: `${Math.max(2, Math.min(100, progress.percent))}%` }}
                />
              </div>
            )}

            {progress.recoveryHint && (
              <div className="rounded-lg bg-amber-500/10 p-2.5 text-[11px] leading-relaxed text-amber-100">
                <strong>Recovery Steps:</strong> {progress.recoveryHint}
              </div>
            )}

            {progress.logLines.length > 0 && (
              <div>
                <button
                  onClick={() => setShowLog((v) => !v)}
                  className="text-[11px] text-zinc-400 hover:text-zinc-200"
                >
                  {showLog ? 'Hide diagnostic log' : `Show diagnostic log (${progress.logLines.length})`}
                </button>
                {showLog && (
                  <pre className="mt-1.5 max-h-36 overflow-y-auto rounded-lg bg-black/50 p-2.5 font-mono text-[10px] text-zinc-300">
                    {progress.logLines.join('\n')}
                  </pre>
                )}
              </div>
            )}
          </div>
        </div>
      )}

      {/* Scrollable Body */}
      <div className="flex flex-1 flex-col overflow-y-auto px-6 py-5">
        <div className="mx-auto flex w-full max-w-[1200px] flex-col gap-4">
          {/* Mode Tabs */}
          <div className="grid grid-cols-2 gap-2">
            <button
              disabled={busy}
              onClick={() => setMode('upgrade')}
              className={`rounded-xl py-2.5 text-xs font-semibold transition ${
                mode === 'upgrade'
                  ? 'bg-[#1E90FF] text-white shadow-[0_0_14px_rgba(30,144,255,0.4)]'
                  : 'os-btn-ghost'
              }`}
            >
              Upgrade to Official 7.2.2.8
            </button>
            <button
              disabled={busy}
              onClick={() => setMode('rollback')}
              className={`rounded-xl py-2.5 text-xs font-semibold transition ${
                mode === 'rollback'
                  ? 'bg-[#1E90FF] text-white shadow-[0_0_14px_rgba(30,144,255,0.4)]'
                  : 'os-btn-ghost'
              }`}
            >
              Rollback to Official 7.1.5.4
            </button>
          </div>

          {/* Live Device & USB Snapshot */}
          <div className="os-card grid grid-cols-5 gap-2 rounded-xl p-3.5 text-xs">
            <div>
              <div className="text-[10px] uppercase tracking-wider text-zinc-500">Main</div>
              <div className="font-mono font-semibold text-[#7FC4FF]">
                {info?.firmware ?? '—'}
              </div>
            </div>
            <div>
              <div className="text-[10px] uppercase tracking-wider text-zinc-500">SI / BR23</div>
              <div className="font-mono font-semibold text-white">
                {info?.si_firmware ?? '—'}
              </div>
            </div>
            <div>
              <div className="text-[10px] uppercase tracking-wider text-zinc-500">RF</div>
              <div className="font-mono font-semibold text-white">
                {info?.rf_firmware ?? '—'}
              </div>
            </div>
            <div>
              <div className="text-[10px] uppercase tracking-wider text-zinc-500">Receiver</div>
              <div className="font-mono font-semibold text-white">
                {info?.receiver_firmware ?? '—'}
              </div>
            </div>
            <div>
              <div className="text-[10px] uppercase tracking-wider text-zinc-500">Connection</div>
              <div className="flex items-center gap-1 font-semibold text-white">
                {status?.isCable ? (
                  <>
                    <Usb className="h-3.5 w-3.5 text-emerald-400" /> USB-C
                  </>
                ) : status?.isReceiver ? (
                  <>
                    <Wifi className="h-3.5 w-3.5 text-amber-400" /> Dongle
                  </>
                ) : (
                  <span className="text-zinc-500">Disconnected</span>
                )}
                {isAdmin && (
                  <span className="ml-1 text-[10px] font-medium text-emerald-400">· Admin</span>
                )}
              </div>
            </div>
          </div>

          {/* Pre-Flight Safety Reminder */}
          <div className="flex items-start gap-2.5 rounded-xl bg-amber-500/8 p-3.5 text-[11px] leading-relaxed text-amber-100/90">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <strong>Before starting:</strong> On laptops, plug into <strong>AC wall power</strong>{' '}
              and prefer a <strong>direct USB-A port</strong> (or direct motherboard USB-C port,
              bypassing docks/hubs) to prevent Windows 11 USB power-management drops during BR23.{' '}
              <strong>Unplug the 2.4 GHz receiver</strong> for wired controller steps, and close
              Steam, Space Station, and games.
              {status && status.usb.vaderCount > 1 && (
                <div className="mt-1 font-semibold text-rose-300">
                  Detected {status.usb.vaderCount} Vader 5 Pro USB devices attached — unplug the
                  2.4 GHz receiver before continuing.
                </div>
              )}
            </div>
          </div>

          {/* Step 1: Official Verified Kit */}
          <div className="os-card flex flex-col gap-2.5 rounded-xl p-4">
            <div className="flex items-center justify-between gap-4">
              <div className="flex items-center gap-2.5">
                {kitReady ? (
                  <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                ) : (
                  <Download className="h-4 w-4 shrink-0 text-[#1E90FF]" />
                )}
                <div>
                  <div className="text-xs font-semibold text-white">
                    Step 1: Verified Official Firmware Kit
                  </div>
                  <div className="text-[11px] text-zinc-400">
                    {kitReady
                      ? `All ${status?.kit.verifiedCount}/${status?.kit.totalCount} official files verified${status?.kit.rollbackReady ? ' (including Main 7.1.5.4 rollback)' : ''}.`
                      : 'Downloads innoextract + official Space Station 4.2.2.3 archive (unpacked, never installed) and CDN chip images.'}
                  </div>
                </div>
              </div>
              <button
                disabled={busy}
                onClick={startKitPrep}
                className="os-btn-primary shrink-0 rounded-lg px-3.5 py-2 text-xs font-semibold disabled:opacity-45"
              >
                {kitReady ? 'Re-verify Kit' : 'Download & Verify Kit'}
              </button>
            </div>
            <button
              onClick={() => setShowLocal((v) => !v)}
              className="self-start text-[11px] text-[#7FC4FF] hover:underline"
            >
              {showLocal ? 'Hide' : 'Already have Space Station 4.2.2.3 setup exe?'}
            </button>
            {showLocal && (
              <input
                value={localInstaller}
                onChange={(e) => setLocalInstaller(e.target.value)}
                placeholder="Optional local path to Flydigi Space Station_setup_4.2.2.3.exe"
                className="rounded-lg border border-white/12 bg-[#16191D] px-3 py-1.5 text-xs text-white outline-none focus:border-[#1E90FF]"
              />
            )}
          </div>

          {/* Upgrade Mode */}
          {mode === 'upgrade' && (
            <>
              <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                {/* Step 2: Wired Controller Update */}
                <div className="os-card flex flex-col gap-3 rounded-xl p-4">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <div className="text-xs font-semibold text-white">
                        Step 2: Wired Controller Update (SI → RF → Main)
                      </div>
                      <div className="text-[11px] text-zinc-400">
                        Automatically skips chips already on target version.
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-[11px] text-zinc-400">
                      USB-C Only
                    </span>
                  </div>

                  {status?.controllerPlanError ? (
                    <div className="rounded-lg bg-black/25 px-3 py-2 text-xs text-zinc-300">
                      {!status.connected
                        ? status.usb.vaderCount === 0
                          ? 'No Vader 5 Pro or 2.4 GHz receiver USB device detected. Plug in USB-C or the 2.4 GHz dongle, then click Re-scan & Resume.'
                          : 'Vader 5 Pro USB device detected, but controller did not reply. Switch the controller on / wake it up, then click Re-scan & Resume.'
                        : status.controllerPlanError}
                    </div>
                  ) : (
                    <div className="flex flex-col gap-1.5">
                      {(status?.controllerPlan ?? []).map((p) => (
                        <div
                          key={p.kind}
                          className="flex items-center justify-between rounded-lg bg-black/25 px-3 py-2 text-xs"
                        >
                          <div>
                            <span className="font-medium text-white">{p.label}</span>
                            <span className="ml-2 text-[11px] text-zinc-400">{p.reason}</span>
                          </div>
                          <span
                            className={`text-[11px] font-semibold ${
                              p.skipped ? 'text-emerald-400' : 'text-[#7FC4FF]'
                            }`}
                          >
                            {p.skipped ? 'Already Up to Date' : 'Pending'}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}

                  {pendingControllerSteps.length > 0 && (
                    <div className="mt-auto flex flex-col gap-2.5">
                      {needsAdminForUpgrade && (
                        <div className="flex items-center justify-between gap-3 rounded-lg bg-amber-500/10 px-3 py-2.5 text-[11px] text-amber-100">
                          <span>
                            <strong>Administrator required:</strong> Windows 11 requires elevation to
                            access the SI (BR23) bootloader volume safely.
                          </span>
                          <button
                            disabled={busy}
                            onClick={handleRestartAdmin}
                            className="os-btn-primary shrink-0 rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-45"
                          >
                            Restart as Administrator
                          </button>
                        </div>
                      )}
                      <label className="flex cursor-pointer items-center gap-2 text-xs text-zinc-300">
                        <input
                          type="checkbox"
                          checked={confirmWired}
                          onChange={(e) => setConfirmWired(e.target.checked)}
                          className="accent-[#1E90FF]"
                        />
                        Connected directly to a motherboard USB port (AC power on laptops) with 2.4 GHz receiver unplugged.
                      </label>
                      <button
                        disabled={
                          busy ||
                          !kitReady ||
                          !status?.isCable ||
                          !singleF5 ||
                          !confirmWired ||
                          needsAdminForUpgrade
                        }
                        onClick={() => startOp('controller')}
                        className="os-btn-primary rounded-lg py-2 text-xs font-semibold disabled:opacity-40"
                      >
                        Start Wired Controller Update ({pendingControllerSteps.length} step
                        {pendingControllerSteps.length > 1 ? 's' : ''})
                      </button>
                    </div>
                  )}
                </div>

                {/* Step 3: Separate Receiver Update */}
                <div className="os-card flex flex-col gap-3 rounded-xl p-4">
                  <div className="flex items-center justify-between gap-2">
                    <div>
                      <div className="text-xs font-semibold text-white">
                        Step 3: Separate USB Receiver Update (0.4.8.5)
                      </div>
                      <div className="text-[11px] text-zinc-400">
                        After Step 2 finishes: unplug USB-C, plug in the 2.4 GHz dongle with the
                        controller awake, then click Re-scan &amp; Resume.
                      </div>
                    </div>
                    <span className="shrink-0 font-mono text-[11px] text-zinc-400">
                      Dongle Only
                    </span>
                  </div>

                  {status?.receiverPlanError ? (
                    <div className="rounded-lg bg-black/25 px-3 py-2 text-xs text-zinc-300">
                      {status.receiverPlanError}
                    </div>
                  ) : (
                    <div className="flex flex-col gap-1.5">
                      {(status?.receiverPlan ?? []).map((p) => (
                        <div
                          key={p.kind}
                          className="flex items-center justify-between rounded-lg bg-black/25 px-3 py-2 text-xs"
                        >
                          <div>
                            <span className="font-medium text-white">{p.label}</span>
                            <span className="ml-2 text-[11px] text-zinc-400">{p.reason}</span>
                          </div>
                          <span
                            className={`text-[11px] font-semibold ${
                              p.skipped ? 'text-emerald-400' : 'text-[#7FC4FF]'
                            }`}
                          >
                            {p.skipped ? 'Already Up to Date' : 'Pending'}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}

                  {pendingReceiverSteps.length > 0 && (
                    <div className="mt-auto flex flex-col gap-2.5">
                      <label className="flex cursor-pointer items-center gap-2 text-xs text-zinc-300">
                        <input
                          type="checkbox"
                          checked={confirmReceiver}
                          onChange={(e) => setConfirmReceiver(e.target.checked)}
                          className="accent-[#1E90FF]"
                        />
                        USB-C cable is unplugged; only the 2.4 GHz receiver is connected with controller awake.
                      </label>
                      <button
                        disabled={
                          busy || !kitReady || !status?.isReceiver || !singleF5 || !confirmReceiver
                        }
                        onClick={() => startOp('receiver')}
                        className="os-btn-primary rounded-lg py-2 text-xs font-semibold disabled:opacity-40"
                      >
                        Update Receiver to 0.4.8.5
                      </button>
                    </div>
                  )}
                </div>
              </div>

              {/* Post-Upgrade Calibration Guidance */}
              <div className="os-card flex items-start gap-3 rounded-xl border border-[#1E90FF]/25 bg-[#1E90FF]/6 p-4 text-xs">
                <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#1E90FF]" />
                <div className="flex flex-col gap-1">
                  <div className="font-semibold text-white">
                    Post-Upgrade Stick &amp; Trigger Calibration (Recommended after 7.1.x → 7.2.x)
                  </div>
                  <p className="text-[11px] leading-relaxed text-zinc-300">
                    Because 7.2.x stores stick and trigger calibration in a new flash record, newly
                    upgraded controllers may read sticks/triggers off-center until calibrated once:
                    switch both trigger locks to <strong>analog/linear</strong> mode,{' '}
                    <strong>hold View + Menu + D-Pad Up for 3 seconds</strong> (vibrates once),
                    slowly rotate both sticks in full circles 2–3× and pull both LT/RT triggers all
                    the way 2–3×, rest the controller flat for 1–2 seconds, then{' '}
                    <strong>tap View + Menu + D-Pad Up</strong> to save (vibrates once).
                  </p>
                </div>
              </div>
            </>
          )}

          {/* Rollback Mode */}
          {mode === 'rollback' && (
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              <div className="os-card flex flex-col gap-2.5 rounded-xl p-4">
                <div className="flex items-center gap-2 text-xs font-semibold text-white">
                  <ShieldCheck className="h-4 w-4 text-[#1E90FF]" />
                  Main-Only Rollback (7.2.2.8 → 7.1.5.4)
                </div>
                <p className="text-[11px] text-zinc-400">
                  Writes official Main 7.1.5.4 to the Megahunt spare slot and performs a full
                  byte-for-byte read-back before activating it. Keeps SI 3.6.0.5 + RF 1.0.4.8 intact
                  and restores Space Station 4 compatibility.
                </p>
                {!status?.canRollbackMain && (
                  <div className="rounded-lg bg-black/25 px-3 py-2 text-xs text-zinc-400">
                    {status?.rollbackMainReason}
                  </div>
                )}
                <div className="mt-auto flex flex-col gap-2.5 pt-2">
                  <label className="flex cursor-pointer items-center gap-2 text-xs text-zinc-300">
                    <input
                      type="checkbox"
                      checked={confirmRollback}
                      onChange={(e) => setConfirmRollback(e.target.checked)}
                      className="accent-[#1E90FF]"
                    />
                    Connected directly via wired USB-C with 2.4 GHz receiver unplugged.
                  </label>
                  <button
                    disabled={
                      busy ||
                      !status?.kit.rollbackReady ||
                      !status?.canRollbackMain ||
                      !singleF5 ||
                      !confirmRollback
                    }
                    onClick={() => startOp('rollback_main')}
                    className="os-btn-ghost flex items-center justify-center gap-2 rounded-lg py-2 text-xs font-semibold text-white disabled:opacity-40"
                  >
                    <RotateCcw className="h-3.5 w-3.5" /> Roll Back Main to 7.1.5.4
                  </button>
                </div>
              </div>

              <div className="os-card flex flex-col gap-2.5 rounded-xl p-4">
                <div className="text-xs font-semibold text-white">
                  Optional SI Rollback (3.6.0.5 → 3.5.1.8)
                </div>
                <p className="text-[11px] text-zinc-400">
                  Only available after Main is confirmed back on 7.1.5.4. Uses the SHA-256-verified
                  official si_chip_V3518.ufw via FirmwareConsole.exe.
                </p>
                {!status?.canRollbackSi && (
                  <div className="rounded-lg bg-black/25 px-3 py-2 text-xs text-zinc-400">
                    {status?.rollbackSiReason}
                  </div>
                )}
                <div className="mt-auto flex flex-col gap-2.5 pt-2">
                  {needsAdminForRollbackSi && (
                    <div className="flex items-center justify-between gap-3 rounded-lg bg-amber-500/10 px-3 py-2.5 text-[11px] text-amber-100">
                      <span>
                        <strong>Administrator required:</strong> Windows 11 requires elevation to
                        access the SI (BR23) bootloader volume safely.
                      </span>
                      <button
                        disabled={busy}
                        onClick={handleRestartAdmin}
                        className="os-btn-primary shrink-0 rounded-lg px-3 py-1.5 text-xs font-semibold disabled:opacity-45"
                      >
                        Restart as Administrator
                      </button>
                    </div>
                  )}
                  <button
                    disabled={
                      busy ||
                      !kitReady ||
                      !status?.canRollbackSi ||
                      !singleF5 ||
                      !confirmRollback ||
                      needsAdminForRollbackSi
                    }
                    onClick={() => startOp('rollback_si')}
                    className="os-btn-ghost rounded-lg py-2 text-xs font-semibold text-white disabled:opacity-40"
                  >
                    Roll Back SI to 3.5.1.8
                  </button>
                </div>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
