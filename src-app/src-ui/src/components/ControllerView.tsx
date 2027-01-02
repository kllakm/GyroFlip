import React, { useEffect, useState } from 'react';
import {
  Download,
  RefreshCw,
  ShieldCheck,
  Sparkles,
  Trash2,
  Upload,
} from 'lucide-react';
import { api } from '../api';
import {
  type BackupInfoDto,
  type DeviceStateDto,
  FEATURE_LABELS,
  type FirmwareCheckDto,
  PRECISION_CHOICES,
  SENSITIVITY_CHOICES,
  SLEEP_CHOICES,
} from '../types';

interface Props {
  device: DeviceStateDto;
  onStateUpdate: (s: DeviceStateDto) => void;
  notify: (msg: string, kind?: 'ok' | 'err') => void;
  onOpenFirmwareWizard: () => void;
}

export const ControllerView: React.FC<Props> = ({
  device,
  onStateUpdate,
  notify,
  onOpenFirmwareWizard,
}) => {
  const [nickname, setNickname] = useState(device.nickname ?? '');
  const [backups, setBackups] = useState<BackupInfoDto[]>([]);
  const [switchFace, setSwitchFace] = useState<'positions' | 'letters'>('positions');
  const [fwResult, setFwResult] = useState<FirmwareCheckDto | null>(null);
  const [checkingFw, setCheckingFw] = useState(false);

  useEffect(() => {
    setNickname(device.nickname ?? '');
  }, [device.nickname]);

  const loadBackups = () => {
    api.listBackups().then(setBackups).catch(() => {});
  };

  useEffect(() => {
    loadBackups();
  }, []);

  const info = device.info;
  const hw = device.hardware;
  const dr = device.dataReport;

  const runAction = async (fn: () => Promise<DeviceStateDto>, okMsg: string) => {
    try {
      const next = await fn();
      onStateUpdate(next);
      notify(okMsg, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  return (
    <div className="grid h-full grid-cols-2 gap-4 overflow-y-auto pr-1">
      {/* Identity & Nickname */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <h2 className="text-base font-semibold text-white">Device Identity</h2>
        <div className="grid grid-cols-2 gap-2 text-xs">
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">Connection</div>
            <div className="font-semibold text-white">{device.connectionKind ?? 'Unknown'}</div>
          </div>
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">Battery</div>
            <div className="font-semibold text-white">
              {info
                ? `${info.gpa6 ? Math.min(100, info.battery_level * 10) : Math.min(100, info.battery_level * 20)}% (${info.battery_state})`
                : '—'}
            </div>
          </div>
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">Controller FW</div>
            <div className="font-mono font-semibold text-[#7FC4FF]">{info?.firmware ?? '—'}</div>
          </div>
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">Receiver FW</div>
            <div className="font-mono font-semibold text-white">{info?.receiver_firmware ?? '—'}</div>
          </div>
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">SI / RF Chips</div>
            <div className="font-mono text-white">
              {info?.si_firmware ?? '—'} / {info?.rf_firmware ?? '—'}
            </div>
          </div>
          <div className="rounded-lg bg-white/4 p-2.5">
            <div className="text-zinc-400">UID</div>
            <div className="truncate font-mono text-[11px] text-zinc-200">{device.uid ?? '—'}</div>
          </div>
        </div>

        <div className="flex items-center gap-2 pt-1">
          <input
            value={nickname}
            maxLength={26}
            placeholder="Controller nickname"
            onChange={(e) => setNickname(e.target.value)}
            className="flex-1 rounded-lg border border-white/12 bg-[#16191D] px-3 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
          />
          <button
            onClick={() => runAction(() => api.setNickname(nickname), 'Nickname updated')}
            className="os-btn-primary rounded-lg px-3 py-2 text-xs font-medium"
          >
            Rename
          </button>
        </div>
      </div>

      {/* Hardware Settings */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <h2 className="text-base font-semibold text-white">Hardware Settings</h2>
        <div className="grid grid-cols-3 gap-2">
          <div className="flex flex-col gap-1">
            <label className="text-[11px] text-zinc-400">Sleep Timer</label>
            <select
              value={hw?.sleep_minutes ?? 15}
              onChange={(e) =>
                runAction(() => api.setSleepTime(Number(e.target.value)), 'Sleep timer updated')
              }
              className="rounded-lg border border-white/12 bg-[#16191D] px-2 py-1.5 text-xs text-white"
            >
              {SLEEP_CHOICES.map((c) => (
                <option key={c.value} value={c.value}>
                  {c.label}
                </option>
              ))}
            </select>
          </div>
          <div className="flex flex-col gap-1">
            <label className="text-[11px] text-zinc-400">Stick Precision</label>
            <select
              disabled={!hw || hw.joystick_precision === 0}
              value={hw?.joystick_precision ?? 3}
              onChange={(e) =>
                runAction(() => api.setStickPrecision(Number(e.target.value)), 'Stick precision updated')
              }
              className="rounded-lg border border-white/12 bg-[#16191D] px-2 py-1.5 text-xs text-white disabled:opacity-45"
            >
              {PRECISION_CHOICES.map((c) => (
                <option key={c.code} value={c.code}>
                  {c.label}
                </option>
              ))}
            </select>
          </div>
          <div className="flex flex-col gap-1">
            <label className="text-[11px] text-zinc-400">Center Sensitivity</label>
            <select
              disabled={!hw || hw.joystick_sensitivity === 0}
              value={hw?.joystick_sensitivity ?? 17}
              onChange={(e) =>
                runAction(
                  () => api.setStickSensitivity(Number(e.target.value)),
                  'Center sensitivity updated'
                )
              }
              className="rounded-lg border border-white/12 bg-[#16191D] px-2 py-1.5 text-xs text-white disabled:opacity-45"
            >
              {SENSITIVITY_CHOICES.map((c) => (
                <option key={c.value} value={c.value}>
                  {c.label}
                </option>
              ))}
            </select>
          </div>
        </div>

        {/* Supported feature toggles (hide Apex screen toggles when controller has no screen) */}
        <div className="grid grid-cols-2 gap-1.5">
          {(hw?.supported ?? [])
            .filter(
              (feat) =>
                Boolean(info?.screen_firmware) ||
                (feat !== 'ScreenStatusBar' && feat !== 'ScreenOff')
            )
            .map((feat) => {
              const on = hw?.enabled.includes(feat) ?? false;
              return (
                <button
                  key={feat}
                  onClick={() =>
                    runAction(
                      () => api.setFeature(feat, !on),
                      `${FEATURE_LABELS[feat]} ${!on ? 'enabled' : 'disabled'}`
                    )
                  }
                  className={`flex items-center justify-between rounded-lg border px-2.5 py-2 text-[11px] transition ${
                    on
                      ? 'border-[#1E90FF]/45 bg-[#1E90FF]/12 text-white'
                      : 'border-white/8 bg-white/3 text-zinc-400'
                  }`}
                >
                  <span className="truncate">{FEATURE_LABELS[feat]}</span>
                  <span className={`ml-2 h-2 w-2 rounded-full ${on ? 'bg-[#1E90FF]' : 'bg-zinc-600'}`} />
                </button>
              );
            })}
        </div>

        {/* Third-party / Steam takeover */}
        <div className="flex items-center justify-between rounded-xl border border-white/8 bg-white/3 px-3 py-2.5">
          <div>
            <div className="text-xs font-medium text-white">Third-Party Control (Steam / SDL)</div>
            <div className="text-[11px] text-zinc-400">
              Holder: {dr?.controlled_by || 'None'}
            </div>
          </div>
          <button
            onClick={() =>
              runAction(
                () => api.setThirdParty(!(dr?.third_party_control ?? false)),
                'Updated third-party control flag'
              )
            }
            className={`h-5 w-10 rounded-full p-0.5 transition ${
              dr?.third_party_control ? 'bg-[#1E90FF]' : 'bg-white/15'
            }`}
          >
            <div
              className={`h-4 w-4 rounded-full bg-white transition-transform ${
                dr?.third_party_control ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
        </div>
      </div>

      {/* Backups & Switch Mode */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center justify-between gap-2">
          <h2 className="text-base font-semibold text-white">Backups & Switch Sync</h2>
          <div className="flex items-center gap-1.5">
            {backups.filter((b) => b.filename.startsWith('auto-')).length > 5 && (
              <button
                onClick={async () => {
                  try {
                    const removed = await api.cleanupAutoBackups();
                    loadBackups();
                    notify(
                      removed > 0
                        ? `Removed ${removed} duplicate / old auto-backup${removed === 1 ? '' : 's'}`
                        : 'Auto-backups are already clean',
                      'ok'
                    );
                  } catch (e) {
                    notify(String(e), 'err');
                  }
                }}
                className="os-btn-ghost flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-xs"
                title="Remove duplicate and excess auto-backups (keeps latest 5 unique)"
              >
                <Trash2 className="h-3.5 w-3.5" /> Prune Old
              </button>
            )}
            <button
              onClick={async () => {
                try {
                  await api.createBackup('manual');
                  loadBackups();
                  notify('Full backup saved to %APPDATA%\\OpenStation\\Backups', 'ok');
                } catch (e) {
                  notify(String(e), 'err');
                }
              }}
              className="os-btn-primary flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium"
            >
              <Download className="h-3.5 w-3.5" /> Backup Now
            </button>
          </div>
        </div>

        <div className="flex max-h-[140px] flex-col gap-1.5 overflow-y-auto">
          {backups.length === 0 ? (
            <div className="text-xs text-zinc-400">No backups found yet.</div>
          ) : (
            backups.map((b) => (
              <div
                key={b.filename}
                className="flex items-center justify-between rounded-lg border border-white/8 bg-white/3 px-3 py-2 text-xs"
              >
                <div className="min-w-0 flex-1">
                  <div className="truncate font-medium text-white">{b.filename}</div>
                  <div className="truncate text-[10px] text-zinc-400">
                    FW {b.firmware ?? '—'} · {b.profileNames.join(', ')}
                  </div>
                </div>
                <div className="ml-2 flex shrink-0 items-center gap-1">
                  <button
                    onClick={() =>
                      runAction(
                        () => api.restoreBackup(b.filename),
                        `Restored all profiles from ${b.filename}`
                      )
                    }
                    className="os-btn-ghost flex items-center gap-1 rounded px-2 py-1 text-[11px]"
                  >
                    <Upload className="h-3 w-3" /> Restore
                  </button>
                  <button
                    onClick={async () => {
                      try {
                        await api.deleteBackup(b.filename);
                        loadBackups();
                        notify(`Deleted ${b.filename}`, 'ok');
                      } catch (e) {
                        notify(String(e), 'err');
                      }
                    }}
                    className="os-btn-ghost flex items-center justify-center rounded p-1 text-zinc-400 hover:border-rose-500/40 hover:bg-rose-500/15 hover:text-rose-300"
                    title={`Delete ${b.filename}`}
                  >
                    <Trash2 className="h-3 w-3" />
                  </button>
                </div>
              </div>
            ))
          )}
        </div>

        <div className="mt-1 flex items-center justify-between gap-2 border-t border-white/8 pt-3">
          <select
            value={switchFace}
            onChange={(e) => setSwitchFace(e.target.value as 'positions' | 'letters')}
            className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-1.5 text-xs text-white"
          >
            <option value="positions">Switch: Xbox positions</option>
            <option value="letters">Switch: Printed letters</option>
          </select>
          <button
            onClick={async () => {
              try {
                await api.copyToSwitchMode(device.activeProfile, switchFace);
                notify(`Copied Profile ${device.activeProfile + 1} to Switch mode bank`, 'ok');
              } catch (e) {
                notify(String(e), 'err');
              }
            }}
            className="os-btn-ghost rounded-lg px-3 py-1.5 text-xs font-medium"
          >
            Sync Active Profile to Switch
          </button>
        </div>
      </div>

      {/* Firmware Update Check + Phase 3 Status */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold text-white">Firmware & Updates</h2>
          <button
            disabled={checkingFw}
            onClick={async () => {
              setCheckingFw(true);
              try {
                const res = await api.checkFirmwareUpdates();
                setFwResult(res);
                notify('Checked Flydigi update service', 'ok');
              } catch (e) {
                notify(String(e), 'err');
              } finally {
                setCheckingFw(false);
              }
            }}
            className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${checkingFw ? 'animate-spin' : ''}`} />
            {checkingFw ? 'Checking...' : 'Check Updates'}
          </button>
        </div>

        <div className="flex items-start gap-2.5 rounded-xl border border-[#1E90FF]/25 bg-[#1E90FF]/8 p-3 text-xs">
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-[#1E90FF]" />
          <div>
            {device.capabilities.dialect === 'gpa6' ? (
              <>
                <div className="font-semibold text-white">
                  GPA6 / XMUL v10 (7.2.x) — Hardware Gyro Inversion Active
                </div>
                <p className="mt-0.5 text-[11px] text-zinc-300">
                  Official 7.2.x firmware detected. Native hardware Gyro X/Y inversion, onboard
                  Gyro-to-Mouse, 4 activation keys, and stick inversion are unlocked.
                </p>
              </>
            ) : (
              <>
                <div className="font-semibold text-white">
                  Legacy 3.2 (7.1.x) — Upgrade to Official 7.2.2.8 Ready
                </div>
                <p className="mt-0.5 text-[11px] text-zinc-300">
                  OpenStation supports both official firmware lines. Use the guided Firmware
                  Upgrade &amp; Rollback Wizard below for SHA-256-verified transitions with
                  automatic rollback safety.
                </p>
              </>
            )}
          </div>
        </div>

        {fwResult ? (
          <div className="flex flex-col gap-2 text-xs">
            <div className="text-[11px] font-semibold text-zinc-300">Space Station 4 Line (Desktop)</div>
            {fwResult.desktop.map((c) => (
              <div
                key={`d-${c.chip}`}
                className="flex items-center justify-between rounded-lg bg-white/4 px-2.5 py-1.5"
              >
                <span>{c.label}</span>
                <span className="font-mono">
                  {c.installed ?? '—'} →{' '}
                  <strong className={c.isNewer ? 'text-amber-300' : 'text-emerald-400'}>
                    {c.latest}
                  </strong>
                </span>
              </div>
            ))}
            {fwResult.webApp.length > 0 && (
              <>
                <div className="mt-1 text-[11px] font-semibold text-zinc-300">
                  Space Station 5.0 Line (Web App)
                </div>
                {fwResult.webApp.slice(0, 3).map((c) => (
                  <div
                    key={`w-${c.chip}`}
                    className="flex items-center justify-between rounded-lg bg-white/4 px-2.5 py-1.5"
                  >
                    <span>{c.label}</span>
                    <span className="font-mono text-zinc-300">{c.latest}</span>
                  </div>
                ))}
              </>
            )}
          </div>
        ) : (
          <div className="flex items-center gap-2 rounded-xl bg-white/3 p-3 text-[11px] text-zinc-400">
            <Sparkles className="h-4 w-4 text-zinc-500" />
            Click Check Updates to compare your installed versions against Flydigi's official servers.
          </div>
        )}

        <button
          onClick={onOpenFirmwareWizard}
          className="os-btn-primary mt-auto flex items-center justify-center gap-2 rounded-xl py-2.5 text-xs font-semibold"
        >
          <ShieldCheck className="h-4 w-4" />
          Firmware Upgrade &amp; Rollback Wizard
        </button>
      </div>
    </div>
  );
};
