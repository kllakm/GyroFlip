import React, { useEffect, useState } from 'react';
import { Activity, AlertTriangle, RotateCcw } from 'lucide-react';
import {
  ALL_REMAPPABLE,
  type ControllerKey,
  type InputState,
  KEY_LABELS,
  type ProtocolDialect,
  type XInputStateDto,
} from '../types';

interface Props {
  liveInput: InputState | null;
  mappedOutput: XInputStateDto | null;
  streamActive: boolean;
  hz: number;
  dialect: ProtocolDialect;
  rawStreamOptIn: boolean;
  onToggleRawStream: (enabled: boolean) => void;
}

const XINPUT_BUTTONS: ControllerKey[] = [
  'a', 'b', 'x', 'y', 'home',
  'lb', 'rb', 'l3', 'r3', 'select',
  'start', 'up', 'down', 'left', 'right',
];

const StickPad: React.FC<{
  title: string;
  xy: [number, number];
  trace: [number, number][];
  accent?: string;
}> = ({ title, xy, trace, accent = '#10B981' }) => {
  const S = 180;
  const R = 74;
  const cx = S / 2;
  const cy = S / 2;
  const path =
    trace.length > 1
      ? trace
          .map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${cx + x * R} ${cy - y * R}`)
          .join(' ')
      : '';

  return (
    <div className="os-card flex flex-1 flex-col items-center gap-2 rounded-2xl p-4">
      <div className="flex w-full items-center justify-between">
        <span className="text-sm font-semibold text-white">{title}</span>
        <span className="font-mono text-xs text-zinc-400">
          {xy[0].toFixed(2)}, {xy[1].toFixed(2)}
        </span>
      </div>
      <svg width={S} height={S} className="rounded-xl bg-[#121417]">
        <circle cx={cx} cy={cy} r={R} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={1.5} />
        <line x1={cx - R} y1={cy} x2={cx + R} y2={cy} stroke="rgba(255,255,255,0.08)" />
        <line x1={cx} y1={cy - R} x2={cx} y2={cy + R} stroke="rgba(255,255,255,0.08)" />
        {path && <path d={path} fill="none" stroke={accent} strokeOpacity={0.45} strokeWidth={1.5} />}
        <circle
          cx={cx + xy[0] * R}
          cy={cy - xy[1] * R}
          r={8}
          fill={accent}
          stroke="#fff"
          strokeWidth={2}
        />
      </svg>
    </div>
  );
};

export const LiveTestView: React.FC<Props> = ({
  liveInput,
  mappedOutput,
  streamActive,
  hz,
  dialect,
  rawStreamOptIn,
  onToggleRawStream,
}) => {
  const [lTrace, setLTrace] = useState<[number, number][]>([]);
  const [rTrace, setRTrace] = useState<[number, number][]>([]);

  useEffect(() => {
    if (!mappedOutput) return;
    const [lx, ly] = mappedOutput.leftStick;
    const [rx, ry] = mappedOutput.rightStick;
    if (Math.hypot(lx, ly) > 0.08) {
      setLTrace((prev) => [...prev.slice(-180), [lx, ly]]);
    }
    if (Math.hypot(rx, ry) > 0.08) {
      setRTrace((prev) => [...prev.slice(-180), [rx, ry]]);
    }
  }, [mappedOutput]);

  const pressed = new Set(liveInput?.buttons ?? []);
  const mappedPressed = new Set(mappedOutput?.buttons ?? []);
  const isGpa6 = dialect === 'gpa6';
  const showRawData = !isGpa6 || rawStreamOptIn;

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto pr-1">
      {/* Header */}
      <div className="os-card flex items-center justify-between rounded-2xl px-4 py-3">
        <div className="flex items-center gap-2.5">
          <Activity className={`h-4 w-4 ${mappedOutput ? 'text-emerald-400' : 'text-zinc-500'}`} />
          <span className="text-sm font-semibold text-white">Live Controller Tester</span>
          <span
            className={`rounded-full px-2 py-0.5 text-[11px] font-medium ${
              mappedOutput ? 'bg-emerald-500/15 text-emerald-300' : 'bg-white/8 text-zinc-400'
            }`}
          >
            {mappedOutput ? `XInput Player ${mappedOutput.slot + 1}` : 'No XInput controller detected'}
          </span>
        </div>
        <button
          onClick={() => {
            setLTrace([]);
            setRTrace([]);
          }}
          className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs"
        >
          <RotateCcw className="h-3.5 w-3.5" /> Reset Traces
        </button>
      </div>

      {/* Mapped Output (XInput — Safe, Zero RF Side Effects, Includes Hardware Gyro-to-Stick!) */}
      <div className="flex gap-4">
        <StickPad
          title="Mapped Left Stick (XInput)"
          xy={mappedOutput?.leftStick ?? [0, 0]}
          trace={lTrace}
        />
        <StickPad
          title="Mapped Right Stick (XInput)"
          xy={mappedOutput?.rightStick ?? [0, 0]}
          trace={rTrace}
        />
        <div className="os-card flex w-[280px] shrink-0 flex-col justify-center gap-4 rounded-2xl p-4">
          <div className="text-sm font-semibold text-white">Mapped Triggers (XInput)</div>
          {(
            [
              ['Mapped LT', mappedOutput?.leftTrigger ?? 0],
              ['Mapped RT', mappedOutput?.rightTrigger ?? 0],
            ] as const
          ).map(([lbl, val]) => (
            <div key={lbl} className="flex flex-col gap-1">
              <div className="flex justify-between text-xs text-zinc-400">
                <span>{lbl}</span>
                <span className="font-mono text-white">{Math.round(val * 100)}%</span>
              </div>
              <div className="h-3 w-full overflow-hidden rounded-full bg-black/40">
                <div
                  className="h-full bg-emerald-400 transition-[width] duration-75"
                  style={{ width: `${Math.min(100, val * 100)}%` }}
                />
              </div>
            </div>
          ))}
          <p className="text-[11px] leading-relaxed text-zinc-400">
            Shows the real XInput output games receive — including remaps, turbo, and hardware
            gyro-to-stick deflection — with zero vendor HID traffic.
          </p>
        </div>
      </div>

      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="text-xs font-semibold text-white">
          Mapped Output Buttons (XInput — What Games See)
        </div>
        <div className="grid grid-cols-5 gap-2">
          {XINPUT_BUTTONS.map((k) => {
            const down = mappedPressed.has(k);
            return (
              <div
                key={k}
                className={`rounded-lg py-2 text-center text-xs font-semibold transition ${
                  down
                    ? 'bg-emerald-500 text-white shadow-[0_0_14px_rgba(16,185,129,0.75)] scale-105'
                    : 'bg-white/4 text-zinc-400'
                }`}
              >
                {k === 'home' ? 'Guide' : KEY_LABELS[k]}
              </div>
            );
          })}
        </div>
      </div>

      {/* Raw Hardware Telemetry (0xEF) — Opt-in on GPA6 7.2.2.8 */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center justify-between gap-4">
          <div className="flex items-center gap-2.5">
            <div className="text-xs font-semibold text-zinc-200">
              Raw Hardware Telemetry (0xEF — Unmapped)
            </div>
            {showRawData && (
              <span
                className={`rounded-full px-2 py-0.5 text-[10px] font-medium ${
                  streamActive ? 'bg-[#1E90FF]/20 text-[#7FC4FF]' : 'bg-white/8 text-zinc-400'
                }`}
              >
                {streamActive ? `${hz} Hz` : 'Waiting'}
              </span>
            )}
          </div>
          {isGpa6 && (
            <button
              onClick={() => onToggleRawStream(!rawStreamOptIn)}
              className={`flex items-center gap-2 rounded-lg px-3 py-1.5 text-[11px] font-medium transition ${
                rawStreamOptIn
                  ? 'bg-[#1E90FF] text-white'
                  : 'os-btn-ghost text-zinc-200'
              }`}
            >
              {rawStreamOptIn ? 'Stop Raw 0xEF Stream' : 'Enable Raw 0xEF Stream (USB-C recommended)'}
            </button>
          )}
        </div>

        {isGpa6 && !rawStreamOptIn ? (
          <div className="flex items-start gap-2.5 rounded-xl bg-white/4 p-3 text-[11px] leading-relaxed text-zinc-400">
            <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
            <span>
              Disabled by default on firmware 7.2.x. On stock RF 1.0.4.8 over the 2.4 GHz dongle,
              enabling raw <code className="text-zinc-200">0xEF</code> streaming can cause phantom
              Guide or right-click events. Use <strong>Mapped Output (XInput)</strong> above for
              wireless testing, or plug in via <strong>USB-C</strong> to inspect raw buttons and
              sensors.
            </span>
          </div>
        ) : (
          <>
            <div className="grid grid-cols-6 gap-2 rounded-xl bg-black/25 p-2.5 font-mono text-[11px] text-zinc-300">
              <div>GX: {(liveInput?.gyro[0] ?? 0).toFixed(1)}</div>
              <div>GY: {(liveInput?.gyro[1] ?? 0).toFixed(1)}</div>
              <div>GZ: {(liveInput?.gyro[2] ?? 0).toFixed(1)}</div>
              <div>AX: {(liveInput?.accel[0] ?? 0).toFixed(2)}</div>
              <div>AY: {(liveInput?.accel[1] ?? 0).toFixed(2)}</div>
              <div>AZ: {(liveInput?.accel[2] ?? 0).toFixed(2)}</div>
            </div>
            <div className="grid grid-cols-8 gap-2">
              {([...ALL_REMAPPABLE, 'home'] as ControllerKey[]).map((k) => {
                const down = pressed.has(k);
                return (
                  <div
                    key={k}
                    className={`rounded-lg py-2 text-center text-xs font-semibold transition ${
                      down
                        ? 'bg-[#1E90FF] text-white shadow-[0_0_14px_rgba(30,144,255,0.8)] scale-105'
                        : 'bg-white/4 text-zinc-400'
                    }`}
                  >
                    {KEY_LABELS[k]}
                  </div>
                );
              })}
            </div>
          </>
        )}
      </div>
    </div>
  );
};
