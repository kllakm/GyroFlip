import React, { useEffect, useRef, useState } from 'react';
import { AlertTriangle, Info, Link2, Lock, MousePointer2, RotateCcw, Unlink2 } from 'lucide-react';
import {
  type ControllerKey,
  type DeviceCapabilities,
  GYRO_ENABLE_KEYS,
  type GyroActivation,
  type GyroCurveSettings,
  type GyroGateKey,
  type GyroTarget,
  type GyroTurnAxis,
  type InputState,
  KEY_LABELS,
  type ProfileDto,
  type XInputStateDto,
} from '../types';

interface Props {
  profile: ProfileDto;
  liveInput: InputState | null;
  mappedOutput: XInputStateDto | null;
  capabilities: DeviceCapabilities;
  onChange: (next: ProfileDto) => void;
}

const DEFAULT_GYRO_CURVE: GyroCurveSettings = {
  start_x: 0,
  end_x: 255,
  end_y: 255,
  count: 0,
  p1: [85, 85],
  p2: [170, 170],
};

const CURVE_PRESETS: {
  id: 'linear' | 'fast' | 'instant' | 'delayed';
  label: string;
  apply: (cur: GyroCurveSettings) => GyroCurveSettings;
}[] = [
  {
    id: 'linear',
    label: 'Linear',
    apply: (cur) => ({ ...cur, count: 0, p1: [85, 85], p2: [170, 170] }),
  },
  {
    id: 'fast',
    label: 'Fast Ramp',
    apply: (cur) => ({ ...cur, count: 2, p1: [40, 115], p2: [120, 210] }),
  },
  {
    id: 'instant',
    label: 'Instant',
    apply: (cur) => ({ ...cur, count: 2, p1: [25, 130], p2: [90, 220] }),
  },
  {
    id: 'delayed',
    label: 'Delayed',
    apply: (cur) => ({ ...cur, count: 2, p1: [90, 45], p2: [180, 145] }),
  },
];

const GyroCurveEditor: React.FC<{
  curve: GyroCurveSettings;
  onChange: (next: GyroCurveSettings) => void;
}> = ({ curve, onChange }) => {
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [dragging, setDragging] = useState<'p1' | 'p2' | null>(null);

  const W = 260;
  const H = 180;
  const PAD = 16;
  const IW = W - PAD * 2;
  const IH = H - PAD * 2;

  const toSvg = (x: number, y: number): [number, number] => [
    PAD + (Math.max(0, Math.min(255, x)) / 255) * IW,
    PAD + IH - (Math.max(0, Math.min(255, y)) / 255) * IH,
  ];

  const fromClient = (clientX: number, clientY: number): [number, number] => {
    const rect = svgRef.current?.getBoundingClientRect();
    if (!rect) return [0, 0];
    const x = Math.round(((clientX - rect.left - PAD) / IW) * 255);
    const y = Math.round(((rect.bottom - PAD - clientY) / IH) * 255);
    return [Math.max(0, Math.min(255, x)), Math.max(0, Math.min(255, y))];
  };

  const handlePointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    if (!dragging) return;
    const [vx, vy] = fromClient(e.clientX, e.clientY);
    if (dragging === 'p1') {
      const clampedX = Math.max(curve.start_x, Math.min(curve.p2[0], vx));
      onChange({ ...curve, count: 2, p1: [clampedX, vy] });
    } else {
      const clampedX = Math.max(curve.p1[0], Math.min(curve.end_x, vx));
      onChange({ ...curve, count: 2, p2: [clampedX, vy] });
    }
  };

  const pts: [number, number][] = [
    [0, 0],
    [curve.start_x, 0],
    ...(curve.count >= 1 ? [curve.p1] : []),
    ...(curve.count >= 2 ? [curve.p2] : []),
    [curve.end_x, curve.end_y],
    [255, curve.end_y],
  ];
  const polyline = pts.map(([x, y]) => toSvg(x, y).join(',')).join(' ');
  const area = `${toSvg(0, 0).join(',')} ${polyline} ${toSvg(255, 0).join(',')}`;
  const [p1x, p1y] = toSvg(curve.p1[0], curve.p1[1]);
  const [p2x, p2y] = toSvg(curve.p2[0], curve.p2[1]);
  const [ex, ey] = toSvg(curve.end_x, curve.end_y);

  const matchPreset = () => {
    if (curve.count === 0) return 'linear';
    if (curve.count === 2 && curve.p1[0] === 40 && curve.p1[1] === 115 && curve.p2[0] === 120 && curve.p2[1] === 210)
      return 'fast';
    if (curve.count === 2 && curve.p1[0] === 25 && curve.p1[1] === 130 && curve.p2[0] === 90 && curve.p2[1] === 220)
      return 'instant';
    if (curve.count === 2 && curve.p1[0] === 90 && curve.p1[1] === 45 && curve.p2[0] === 180 && curve.p2[1] === 145)
      return 'delayed';
    return 'custom';
  };
  const activePreset = matchPreset();

  return (
    <div className="flex flex-col gap-3 rounded-xl bg-white/3 p-3.5">
      <div className="flex items-center justify-between">
        <div>
          <div className="text-xs font-semibold text-zinc-200">Gyro Response Curve (XMUL v10)</div>
          <p className="text-[11px] text-zinc-500">
            Lower input ceiling or pick Fast Ramp for quicker stick turn-in.
          </p>
        </div>
        <span className="rounded-md bg-[#1E90FF]/15 px-2 py-0.5 text-[10px] font-medium capitalize text-[#7FC4FF]">
          {activePreset}
        </span>
      </div>

      <div className="grid grid-cols-4 gap-1.5">
        {CURVE_PRESETS.map((p) => (
          <button
            key={p.id}
            onClick={() => onChange(p.apply(curve))}
            className={`rounded-lg py-1.5 text-[11px] font-medium transition ${
              activePreset === p.id ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
            }`}
          >
            {p.label}
          </button>
        ))}
      </div>

      <div className="flex gap-4 items-center">
        <svg
          ref={svgRef}
          width={W}
          height={H}
          onPointerMove={handlePointerMove}
          onPointerUp={() => setDragging(null)}
          onPointerLeave={() => setDragging(null)}
          className="shrink-0 select-none rounded-xl bg-[#121417] touch-none"
        >
          {[0.25, 0.5, 0.75].map((f) => (
            <React.Fragment key={f}>
              <line
                x1={PAD + IW * f}
                y1={PAD}
                x2={PAD + IW * f}
                y2={PAD + IH}
                stroke="rgba(255,255,255,0.06)"
              />
              <line
                x1={PAD}
                y1={PAD + IH * f}
                x2={PAD + IW}
                y2={PAD + IH * f}
                stroke="rgba(255,255,255,0.06)"
              />
            </React.Fragment>
          ))}
          <polygon points={area} fill="rgba(30,144,255,0.12)" />
          <polyline
            points={polyline}
            fill="none"
            stroke="#1E90FF"
            strokeWidth={2.5}
            strokeLinejoin="round"
            strokeLinecap="round"
          />
          <circle cx={ex} cy={ey} r={4} fill="#7FC4FF" />
          {curve.count >= 1 && (
            <circle
              cx={p1x}
              cy={p1y}
              r={7}
              fill="#1E90FF"
              stroke="#fff"
              strokeWidth={2}
              className="cursor-grab active:cursor-grabbing"
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                setDragging('p1');
              }}
            />
          )}
          {curve.count >= 2 && (
            <circle
              cx={p2x}
              cy={p2y}
              r={7}
              fill="#1E90FF"
              stroke="#fff"
              strokeWidth={2}
              className="cursor-grab active:cursor-grabbing"
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                setDragging('p2');
              }}
            />
          )}
        </svg>

        <div className="flex flex-1 flex-col gap-3">
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-[11px] text-zinc-400">
              <span>Deadzone (start X)</span>
              <span className="font-mono text-white">{curve.start_x}</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              value={curve.start_x}
              onChange={(e) => {
                const start_x = Number(e.target.value);
                const end_x = Math.max(start_x + 1, curve.end_x);
                onChange({ ...curve, start_x, end_x });
              }}
            />
          </div>
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-[11px] text-zinc-400">
              <span>Rate Ceiling (end X)</span>
              <span className="font-mono text-white">{curve.end_x}</span>
            </div>
            <input
              type="range"
              min={Math.max(1, curve.start_x + 1)}
              max={255}
              value={curve.end_x}
              onChange={(e) => {
                const end_x = Number(e.target.value);
                onChange({
                  ...curve,
                  end_x,
                  p1: [Math.min(curve.p1[0], end_x), curve.p1[1]],
                  p2: [Math.min(curve.p2[0], end_x), curve.p2[1]],
                });
              }}
            />
          </div>
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-[11px] text-zinc-400">
              <span>Max Output (end Y)</span>
              <span className="font-mono text-white">{curve.end_y}</span>
            </div>
            <input
              type="range"
              min={1}
              max={255}
              value={curve.end_y}
              onChange={(e) => onChange({ ...curve, end_y: Number(e.target.value) })}
            />
          </div>
          <div className="font-mono text-[10px] text-zinc-500">
            {curve.count > 0
              ? `P1 (${curve.p1[0]}, ${curve.p1[1]}) · P2 (${curve.p2[0]}, ${curve.p2[1]})`
              : 'Linear (0 midpoints) — pick a preset to drag midpoints'}
          </div>
        </div>
      </div>
    </div>
  );
};

export const GyroView: React.FC<Props> = ({
  profile,
  liveInput,
  mappedOutput,
  capabilities,
  onChange,
}) => {
  const g = profile.gyro;
  const hm = profile.hostMappings.gyroMouse;

  const isGpa6 = capabilities.dialect === 'gpa6';
  const isMouse = g.target === 'mouse';
  const isStick = g.target === 'leftStick' || g.target === 'rightStick';
  const hwGyroInvert = capabilities.supportsHwGyroInvert;
  const hwGyroMouse = capabilities.supportsHwGyroMouse;
  const fourKeys = capabilities.supportsGyroFourKeys;
  const extraKeys = g.extra_keys ?? [];

  const activeCurve: GyroCurveSettings = g.curve ?? {
    ...DEFAULT_GYRO_CURVE,
    start_x: g.dead_zone,
    end_y: Math.max(1, Math.round((g.sensitivity_x * 255) / 100)),
  };

  const [showMouseCurve, setShowMouseCurve] = useState(false);
  const [gyroStickTrace, setGyroStickTrace] = useState<[number, number][]>([]);
  const targetStickXY: [number, number] =
    g.target === 'leftStick'
      ? mappedOutput?.leftStick ?? [0, 0]
      : mappedOutput?.rightStick ?? [0, 0];

  useEffect(() => {
    if (!isStick || !mappedOutput) return;
    const [sx, sy] = g.target === 'leftStick' ? mappedOutput.leftStick : mappedOutput.rightStick;
    if (Math.hypot(sx, sy) > 0.08) {
      setGyroStickTrace((prev) => [...prev.slice(-140), [sx, sy]]);
    }
  }, [isStick, g.target, mappedOutput]);

  const updateExtraKey = (idx: number, patch: Partial<GyroGateKey> | null) => {
    const next = [...extraKeys];
    if (patch === null) {
      next.splice(idx, 1);
    } else if (idx < next.length) {
      next[idx] = { ...next[idx], ...patch };
    } else if (patch.key) {
      next.push({ key: patch.key, activation: patch.activation ?? 'hold' });
    }
    setGyro({ extra_keys: next.slice(0, 2) });
  };

  const [linkMouseXY, setLinkMouseXY] = useState(
    Math.abs((hm.sensitivityX ?? 40) - (hm.sensitivityY ?? 40)) < 0.01
  );
  const [linkStickXY, setLinkStickXY] = useState(g.sensitivity_x === g.sensitivity_y);

  const setGyro = (patch: Partial<typeof g>) => onChange({ ...profile, gyro: { ...g, ...patch } });
  const setGyroCurve = (next: GyroCurveSettings) => {
    const sensPct = Math.max(1, Math.min(100, Math.round((next.end_y * 100) / 255)));
    setGyro({
      curve: next,
      dead_zone: Math.min(100, next.start_x),
      sensitivity_x: sensPct,
      sensitivity_y: sensPct,
    });
  };
  const setHostGyro = (patch: Partial<typeof hm>) =>
    onChange({
      ...profile,
      hostMappings: {
        ...profile.hostMappings,
        gyroMouse: { ...hm, ...patch, configured: true },
      },
    });

  const gyroVec = liveInput?.gyro ?? [0, 0, 0];
  const accelVec = liveInput?.accel ?? [0, 0, 0];

  const renderAxisBar = (label: string, val: number, maxAbs: number, unit: string) => {
    const pct = Math.max(-100, Math.min(100, (val / maxAbs) * 100));
    return (
      <div className="flex flex-col gap-1">
        <div className="flex justify-between text-[11px] text-zinc-400">
          <span>{label}</span>
          <span className="font-mono text-zinc-200">
            {val >= 0 ? '+' : ''}
            {val.toFixed(1)} {unit}
          </span>
        </div>
        <div className="relative h-2 w-full overflow-hidden rounded-full bg-black/40">
          <div className="absolute bottom-0 left-1/2 top-0 w-px bg-white/20" />
          <div
            className="absolute bottom-0 top-0 rounded-full bg-[#1E90FF]"
            style={{
              left: pct < 0 ? `${50 + pct / 2}%` : '50%',
              width: `${Math.abs(pct) / 2}%`,
            }}
          />
        </div>
      </div>
    );
  };

  const renderUnifiedSensitivity = () => (
    <div className="flex flex-col gap-2 rounded-xl bg-white/3 p-3">
      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-zinc-200">
          Sensitivity (Shared X &amp; Y)
        </span>
        <span className="font-mono text-xs font-semibold text-white">{g.sensitivity_x}</span>
      </div>
      <input
        type="range"
        min={1}
        max={100}
        value={g.sensitivity_x}
        onChange={(e) => {
          const v = Number(e.target.value);
          const end_y = Math.max(1, Math.round((v * 255) / 100));
          setGyro({
            sensitivity_x: v,
            sensitivity_y: v,
            curve: { ...activeCurve, end_y },
          });
        }}
      />
      <p className="text-[10px] text-zinc-500">
        Onboard 7.2.x XMUL v10 shares one response curve across both axes — matching Space Station 5.
      </p>
    </div>
  );

  const renderDualSensitivity = (
    sx: number,
    sy: number,
    linked: boolean,
    min: number,
    max: number,
    onToggleLink: () => void,
    onUpdateX: (v: number) => void,
    onUpdateY: (v: number) => void
  ) => (
    <div className="flex flex-col gap-2.5 rounded-xl bg-white/3 p-3">
      <div className="flex items-center justify-between">
        <span className="text-xs font-semibold text-zinc-200">Sensitivity</span>
        <button
          onClick={onToggleLink}
          className={`flex items-center gap-1 rounded-md px-2 py-1 text-[11px] font-medium transition ${
            linked
              ? 'bg-[#1E90FF]/20 text-[#7FC4FF]'
              : 'os-btn-ghost'
          }`}
          title="Link horizontal and vertical sensitivity sliders"
        >
          {linked ? <Link2 className="h-3 w-3" /> : <Unlink2 className="h-3 w-3" />}
          {linked ? 'Linked X & Y' : 'Independent X / Y'}
        </button>
      </div>
      <div className="grid grid-cols-2 gap-4">
        <div className="flex flex-col gap-1">
          <div className="flex justify-between text-xs text-zinc-400">
            <span>Horizontal (X)</span>
            <span className="font-semibold text-white">{Math.round(sx)}</span>
          </div>
          <input
            type="range"
            min={min}
            max={max}
            value={sx}
            onChange={(e) => {
              const v = Number(e.target.value);
              onUpdateX(v);
              if (linked) onUpdateY(v);
            }}
          />
        </div>
        <div className="flex flex-col gap-1">
          <div className="flex justify-between text-xs text-zinc-400">
            <span>Vertical (Y)</span>
            <span className="font-semibold text-white">{Math.round(sy)}</span>
          </div>
          <input
            type="range"
            min={min}
            max={max}
            value={sy}
            onChange={(e) => {
              const v = Number(e.target.value);
              onUpdateY(v);
              if (linked) onUpdateX(v);
            }}
          />
        </div>
      </div>
    </div>
  );

  const S = 180;
  const R = 74;
  const cx = S / 2;
  const cy = S / 2;
  const tracePath =
    gyroStickTrace.length > 1
      ? gyroStickTrace
          .map(([x, y], i) => `${i === 0 ? 'M' : 'L'} ${cx + x * R} ${cy - y * R}`)
          .join(' ')
      : '';

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Mode-aware Gyro Configuration */}
      <div className="os-card flex flex-1 flex-col gap-4 overflow-y-auto rounded-2xl p-4">
        <div>
          <h2 className="text-base font-semibold text-white">Gyroscope Settings</h2>
          <p className="text-xs text-zinc-400">
            {hwGyroMouse
              ? 'Configure native onboard gyro aiming, response curves, hardware X/Y inversion, and Gyro-to-Mouse'
              : 'Configure onboard gyro-to-stick aiming or Windows Gyro-to-Mouse translation'}
          </p>
        </div>

        {/* Target Selector */}
        <div className="flex flex-col gap-2">
          <span className="text-xs font-medium text-zinc-300">Drive Target</span>
          <div className="grid grid-cols-4 gap-1.5">
            {(
              [
                { id: 'off', label: 'Off' },
                { id: 'leftStick', label: 'Left Stick' },
                { id: 'rightStick', label: 'Right Stick' },
                { id: 'mouse', label: hwGyroMouse ? 'Mouse (Hardware)' : 'Mouse (PC)' },
              ] as { id: GyroTarget; label: string }[]
            ).map((opt) => (
              <button
                key={opt.id}
                onClick={() => {
                  setGyroStickTrace([]);
                  if (opt.id === 'mouse') {
                    onChange({
                      ...profile,
                      gyro: { ...g, target: 'mouse' },
                      hostMappings: {
                        ...profile.hostMappings,
                        gyroMouse: { ...hm, enabled: !hwGyroMouse },
                      },
                    });
                  } else {
                    onChange({
                      ...profile,
                      gyro: { ...g, target: opt.id },
                      hostMappings: {
                        ...profile.hostMappings,
                        gyroMouse: { ...hm, enabled: false },
                      },
                    });
                  }
                }}
                className={`rounded-lg py-2 text-xs font-medium transition ${
                  g.target === opt.id
                    ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.4)]'
                    : 'os-btn-ghost'
                }`}
              >
                {opt.label}
              </button>
            ))}
          </div>
        </div>

        {/* OFF State */}
        {g.target === 'off' && (
          <div className="flex flex-1 flex-col items-center justify-center rounded-xl bg-white/2 p-8 text-center">
            <p className="text-sm font-medium text-zinc-300">Gyroscope aiming is disabled</p>
            <p className="mt-1 max-w-md text-xs text-zinc-500">
              Choose Left Stick or Right Stick for onboard controller gyro aiming, or Mouse for
              Gyro-to-Mouse.
            </p>
          </div>
        )}

        {/* MOUSE (Hardware 7.2.x) State */}
        {isMouse && hwGyroMouse && (
          <>
            <div className="flex items-start gap-2.5 rounded-xl bg-[#1E90FF]/8 p-3 text-xs">
              <Info className="mt-0.5 h-4 w-4 shrink-0 text-[#7FC4FF]" />
              <p className="text-[11px] leading-relaxed text-zinc-200">
                <strong>Native onboard Gyro-to-Mouse (7.2.x):</strong> Runs directly on the
                controller as a USB HID mouse. No background PC app is required.
              </p>
            </div>

            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Primary Activation Key</label>
                <select
                  value={g.enable_key ?? ''}
                  onChange={(e) =>
                    setGyro({ enable_key: (e.target.value || null) as ControllerKey | null })
                  }
                  className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                >
                  <option value="">None (disabled)</option>
                  {GYRO_ENABLE_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Activation Mode</label>
                <div className="grid grid-cols-2 gap-1.5">
                  {(['hold', 'toggle'] as GyroActivation[]).map((m) => (
                    <button
                      key={m}
                      onClick={() => setGyro({ activation: m })}
                      className={`rounded-lg py-2 text-xs font-medium ${
                        g.activation === m ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {m === 'hold' ? 'Hold' : 'Toggle'}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="flex flex-col gap-1">
              <label className="text-xs text-zinc-400">Second Activation Key</label>
              <select
                value={g.second_key ?? ''}
                onChange={(e) =>
                  setGyro({ second_key: (e.target.value || null) as ControllerKey | null })
                }
                className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
              >
                <option value="">None</option>
                {GYRO_ENABLE_KEYS.map((k) => (
                  <option key={k} value={k}>
                    {KEY_LABELS[k]}
                  </option>
                ))}
              </select>
            </div>

            {fourKeys && (
              <div className="grid grid-cols-2 gap-3">
                {[0, 1].map((slot) => {
                  const ek = extraKeys[slot];
                  return (
                    <div key={slot} className="flex flex-col gap-1">
                      <label className="text-xs text-zinc-400">Key {slot + 3} (optional)</label>
                      <div className="flex gap-1.5">
                        <select
                          value={ek?.key ?? ''}
                          onChange={(e) => {
                            const val = e.target.value as ControllerKey | '';
                            if (!val) updateExtraKey(slot, null);
                            else
                              updateExtraKey(slot, {
                                key: val,
                                activation: ek?.activation ?? 'hold',
                              });
                          }}
                          className="min-w-0 flex-1 rounded-lg bg-[#16191D] px-2 py-1.5 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                        >
                          <option value="">None</option>
                          {GYRO_ENABLE_KEYS.map((k) => (
                            <option key={k} value={k}>
                              {KEY_LABELS[k]}
                            </option>
                          ))}
                        </select>
                        {ek && (
                          <button
                            onClick={() =>
                              updateExtraKey(slot, {
                                activation: ek.activation === 'hold' ? 'toggle' : 'hold',
                              })
                            }
                            className="os-btn-ghost shrink-0 rounded-lg px-2 py-1.5 text-[11px] capitalize"
                          >
                            {ek.activation}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {renderUnifiedSensitivity()}

            <div className="grid grid-cols-2 gap-4">
              <div className="flex flex-col gap-1">
                <div className="flex justify-between text-xs text-zinc-400">
                  <span>Deadzone</span>
                  <span className="font-semibold text-white">{activeCurve.start_x}</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={activeCurve.start_x}
                  onChange={(e) => {
                    const start_x = Number(e.target.value);
                    setGyroCurve({
                      ...activeCurve,
                      start_x,
                      end_x: Math.max(start_x + 1, activeCurve.end_x),
                    });
                  }}
                />
              </div>
              <div className="flex flex-col gap-1">
                <div className="flex justify-between text-xs text-zinc-400">
                  <span>Smoothing Margin</span>
                  <span className="font-semibold text-white">{g.mouse_margin ?? 32}</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={120}
                  value={g.mouse_margin ?? 32}
                  onChange={(e) => setGyro({ mouse_margin: Number(e.target.value) })}
                />
              </div>
            </div>

            <button
              onClick={() => setShowMouseCurve((v) => !v)}
              className="os-btn-ghost self-start rounded-lg px-3 py-1.5 text-[11px] font-medium text-[#7FC4FF]"
            >
              {showMouseCurve ? 'Hide Response Curve' : 'Edit Response Curve'}
            </button>
            {showMouseCurve && (
              <GyroCurveEditor curve={activeCurve} onChange={setGyroCurve} />
            )}

            <div className="flex flex-col gap-2.5 rounded-xl bg-[#1E90FF]/8 p-3">
              <div>
                <div className="text-xs font-semibold text-white">
                  Hardware Gyro Axis Inversion (Onboard 7.2.x)
                </div>
                <p className="mt-0.5 text-[11px] text-zinc-400">
                  Stored directly inside the controller&apos;s XMUL v10 profile.
                </p>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <button
                  onClick={() => setGyro({ invert_x: !g.invert_x })}
                  className={`rounded-lg py-2 text-xs font-medium ${
                    g.invert_x ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                  }`}
                >
                  Invert X {g.invert_x ? '(ON)' : ''}
                </button>
                <button
                  onClick={() => setGyro({ invert_y: !g.invert_y })}
                  className={`rounded-lg py-2 text-xs font-medium ${
                    g.invert_y ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                  }`}
                >
                  Invert Y {g.invert_y ? '(ON)' : ''}
                </button>
              </div>
            </div>
          </>
        )}

        {/* MOUSE (PC Software 7.1.x) State */}
        {isMouse && !hwGyroMouse && (
          <>
            {!hm.configured ? (
              <div className="flex items-start gap-2.5 rounded-xl bg-amber-500/10 p-3 text-xs">
                <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                <p className="text-[11px] leading-relaxed text-amber-100/90">
                  <strong>Not stored on controller (PC-only setting):</strong> Flydigi Space Station
                  never writes Gyro-to-Mouse trigger keys or mouse sensitivities into the
                  controller&apos;s onboard flash on 7.1.x. Showing OpenStation&apos;s default PC
                  settings until you customize and click <strong>Save</strong>.
                </p>
              </div>
            ) : (
              <div className="flex items-start gap-2.5 rounded-xl bg-[#1E90FF]/8 p-3 text-xs">
                <Info className="mt-0.5 h-4 w-4 shrink-0 text-[#7FC4FF]" />
                <p className="text-[11px] leading-relaxed text-zinc-200">
                  Custom Gyro-to-Mouse settings are saved locally on this PC (
                  <code className="text-zinc-100">%APPDATA%\OpenStation\host_mappings.json</code>
                  ).
                </p>
              </div>
            )}

            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Primary Activation Key</label>
                <select
                  value={hm.enableKey ?? ''}
                  onChange={(e) =>
                    setHostGyro({
                      enableKey: (e.target.value || null) as ControllerKey | null,
                    })
                  }
                  className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                >
                  <option value="">Always active</option>
                  {GYRO_ENABLE_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Activation Mode</label>
                <div className="grid grid-cols-2 gap-1.5">
                  {(['hold', 'toggle'] as GyroActivation[]).map((m) => (
                    <button
                      key={m}
                      onClick={() => setHostGyro({ activation: m })}
                      className={`rounded-lg py-2 text-xs font-medium ${
                        hm.activation === m ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {m === 'hold' ? 'Hold' : 'Toggle'}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {hm.activation === 'hold' && hm.enableKey && (
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Second Activation Key</label>
                <select
                  value={hm.secondKey ?? ''}
                  onChange={(e) =>
                    setHostGyro({
                      secondKey: (e.target.value || null) as ControllerKey | null,
                    })
                  }
                  className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                >
                  <option value="">None</option>
                  {GYRO_ENABLE_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
            )}

            {renderDualSensitivity(
              hm.sensitivityX,
              hm.sensitivityY,
              linkMouseXY,
              1,
              100,
              () => {
                const next = !linkMouseXY;
                setLinkMouseXY(next);
                if (next) setHostGyro({ sensitivityY: hm.sensitivityX });
              },
              (v) =>
                setHostGyro(
                  linkMouseXY ? { sensitivityX: v, sensitivityY: v } : { sensitivityX: v }
                ),
              (v) =>
                setHostGyro(
                  linkMouseXY ? { sensitivityX: v, sensitivityY: v } : { sensitivityY: v }
                )
            )}

            <div className="grid grid-cols-2 gap-4">
              <div className="flex flex-col gap-1">
                <div className="flex justify-between text-xs text-zinc-400">
                  <span>Tightening / Deadzone</span>
                  <span className="font-semibold text-white">{hm.deadZone.toFixed(1)} °/s</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={20}
                  step={0.5}
                  value={hm.deadZone}
                  onChange={(e) => setHostGyro({ deadZone: Number(e.target.value) })}
                />
              </div>
              <div className="flex flex-col gap-1">
                <span className="text-xs text-zinc-400">Turn Axis</span>
                <div className="grid grid-cols-3 gap-1.5">
                  {(['yaw', 'roll', 'both'] as GyroTurnAxis[]).map((axis) => (
                    <button
                      key={axis}
                      onClick={() => setHostGyro({ turnAxis: axis })}
                      className={`rounded-lg py-1.5 text-xs font-medium capitalize ${
                        hm.turnAxis === axis ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {axis}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div className="flex flex-col gap-2.5 rounded-xl bg-[#1E90FF]/6 p-3">
              <div>
                <div className="text-xs font-semibold text-white">
                  Windows Mouse Pointer Inversion (Software — works on stock 7.1.x)
                </div>
                <p className="mt-0.5 text-[11px] text-zinc-400">
                  Applies to Windows cursor movement in Mouse (PC) mode. Onboard stick gyro
                  hardware inversion requires official 7.2.2.8 firmware.
                </p>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <button
                  onClick={() => setHostGyro({ invertX: !hm.invertX })}
                  className={`rounded-lg py-2 text-xs font-medium ${
                    hm.invertX ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                  }`}
                >
                  Invert X {hm.invertX ? '(ON)' : ''}
                </button>
                <button
                  onClick={() => setHostGyro({ invertY: !hm.invertY })}
                  className={`rounded-lg py-2 text-xs font-medium ${
                    hm.invertY ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                  }`}
                >
                  Invert Y {hm.invertY ? '(ON)' : ''}
                </button>
              </div>
            </div>
          </>
        )}

        {/* ONBOARD STICK State */}
        {isStick && (
          <>
            <div className="grid grid-cols-2 gap-3">
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Primary Activation Key</label>
                <select
                  value={g.enable_key ?? ''}
                  onChange={(e) =>
                    setGyro({ enable_key: (e.target.value || null) as ControllerKey | null })
                  }
                  className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                >
                  <option value="">Always active</option>
                  {GYRO_ENABLE_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Activation Mode</label>
                <div className="grid grid-cols-2 gap-1.5">
                  {(['hold', 'toggle'] as GyroActivation[]).map((m) => (
                    <button
                      key={m}
                      onClick={() => setGyro({ activation: m })}
                      className={`rounded-lg py-2 text-xs font-medium ${
                        g.activation === m ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {m === 'hold' ? 'Hold' : 'Toggle'}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            {g.activation === 'hold' && g.enable_key && (
              <div className="flex flex-col gap-1">
                <label className="text-xs text-zinc-400">Second Hold Key</label>
                <select
                  value={g.second_key ?? ''}
                  onChange={(e) =>
                    setGyro({ second_key: (e.target.value || null) as ControllerKey | null })
                  }
                  className="rounded-lg bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                >
                  <option value="">None</option>
                  {GYRO_ENABLE_KEYS.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
            )}

            {isGpa6 ? (
              <>
                {renderUnifiedSensitivity()}
                <GyroCurveEditor curve={activeCurve} onChange={setGyroCurve} />
              </>
            ) : (
              <>
                {renderDualSensitivity(
                  g.sensitivity_x,
                  g.sensitivity_y,
                  linkStickXY,
                  0,
                  100,
                  () => {
                    const next = !linkStickXY;
                    setLinkStickXY(next);
                    if (next) setGyro({ sensitivity_y: g.sensitivity_x });
                  },
                  (v) =>
                    setGyro(
                      linkStickXY ? { sensitivity_x: v, sensitivity_y: v } : { sensitivity_x: v }
                    ),
                  (v) =>
                    setGyro(
                      linkStickXY ? { sensitivity_x: v, sensitivity_y: v } : { sensitivity_y: v }
                    )
                )}

                <div className="flex flex-col gap-1">
                  <div className="flex justify-between text-xs text-zinc-400">
                    <span>Deadzone</span>
                    <span className="font-semibold text-white">{g.dead_zone}</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    value={g.dead_zone}
                    onChange={(e) => setGyro({ dead_zone: Number(e.target.value) })}
                  />
                </div>
              </>
            )}

            {fourKeys && (
              <div className="grid grid-cols-2 gap-3">
                {[0, 1].map((slot) => {
                  const ek = extraKeys[slot];
                  return (
                    <div key={slot} className="flex flex-col gap-1">
                      <label className="text-xs text-zinc-400">Key {slot + 3} (optional)</label>
                      <div className="flex gap-1.5">
                        <select
                          value={ek?.key ?? ''}
                          onChange={(e) => {
                            const val = e.target.value as ControllerKey | '';
                            if (!val) updateExtraKey(slot, null);
                            else
                              updateExtraKey(slot, {
                                key: val,
                                activation: ek?.activation ?? 'hold',
                              });
                          }}
                          className="min-w-0 flex-1 rounded-lg bg-[#16191D] px-2 py-1.5 text-xs text-white outline-none focus:ring-1 focus:ring-[#1E90FF]"
                        >
                          <option value="">None</option>
                          {GYRO_ENABLE_KEYS.map((k) => (
                            <option key={k} value={k}>
                              {KEY_LABELS[k]}
                            </option>
                          ))}
                        </select>
                        {ek && (
                          <button
                            onClick={() =>
                              updateExtraKey(slot, {
                                activation: ek.activation === 'hold' ? 'toggle' : 'hold',
                              })
                            }
                            className="os-btn-ghost shrink-0 rounded-lg px-2 py-1.5 text-[11px] capitalize"
                          >
                            {ek.activation}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}

            {/* Hardware Gyro Axis Inversion (7.2.x native vs locked on 7.1.x) */}
            {hwGyroInvert ? (
              <div className="flex flex-col gap-2.5 rounded-xl bg-[#1E90FF]/8 p-3.5">
                <div>
                  <div className="text-sm font-medium text-white">
                    Hardware Gyro Axis Inversion (Onboard 7.2.x)
                  </div>
                  <p className="mt-0.5 text-[11px] text-zinc-400">
                    Stored directly in the controller&apos;s XMUL v10 profile — works across PC,
                    Steam, and consoles with no background app.
                  </p>
                </div>
                <div className="grid grid-cols-2 gap-2">
                  <button
                    onClick={() => setGyro({ invert_x: !g.invert_x })}
                    className={`rounded-lg py-2 text-xs font-medium ${
                      g.invert_x ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    Invert X {g.invert_x ? '(ON)' : ''}
                  </button>
                  <button
                    onClick={() => setGyro({ invert_y: !g.invert_y })}
                    className={`rounded-lg py-2 text-xs font-medium ${
                      g.invert_y ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    Invert Y {g.invert_y ? '(ON)' : ''}
                  </button>
                </div>
              </div>
            ) : (
              <div
                title="Requires official 7.2.2.8 firmware. Legacy 7.1.x firmware does not support hardware gyro Y-axis inversion."
                className="flex items-center justify-between rounded-xl bg-amber-500/8 p-3.5"
              >
                <div className="flex items-start gap-2.5">
                  <Lock className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                  <div>
                    <div className="flex items-center gap-2 text-sm font-medium text-white">
                      Invert Gyro Y-Axis (Hardware)
                      <span className="rounded bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-300">
                        Official 7.2.2.8 FW
                      </span>
                    </div>
                    <p className="mt-0.5 text-[11px] text-zinc-400">
                      Requires official 7.2.2.8 firmware. Legacy 7.1.x does not support hardware
                      gyro Y-axis inversion.
                    </p>
                  </div>
                </div>
                <button
                  disabled
                  className="h-6 w-11 shrink-0 cursor-not-allowed rounded-full bg-white/10 p-0.5 opacity-45"
                >
                  <div className="h-5 w-5 rounded-full bg-zinc-400" />
                </button>
              </div>
            )}
          </>
        )}
      </div>

      {/* Right: Live Gyro Stick Output & Motion Sensor */}
      <div className="flex w-[300px] shrink-0 flex-col gap-4 overflow-y-auto">
        {isStick && (
          <div className="os-card flex flex-col items-center gap-2.5 rounded-2xl p-4">
            <div className="flex w-full items-center justify-between">
              <div className="text-xs font-semibold text-white">
                Gyro {g.target === 'leftStick' ? 'Left' : 'Right'} Stick Output
              </div>
              <button
                onClick={() => setGyroStickTrace([])}
                className="os-btn-ghost flex items-center gap-1 rounded-md px-2 py-1 text-[10px]"
              >
                <RotateCcw className="h-3 w-3" /> Clear
              </button>
            </div>
            <svg width={S} height={S} className="rounded-xl bg-[#121417]">
              <circle cx={cx} cy={cy} r={R} fill="none" stroke="rgba(255,255,255,0.14)" strokeWidth={1.5} />
              <line x1={cx - R} y1={cy} x2={cx + R} y2={cy} stroke="rgba(255,255,255,0.08)" />
              <line x1={cx} y1={cy - R} x2={cx} y2={cy + R} stroke="rgba(255,255,255,0.08)" />
              {tracePath && (
                <path d={tracePath} fill="none" stroke="rgba(16,185,129,0.5)" strokeWidth={1.5} />
              )}
              <circle
                cx={cx + targetStickXY[0] * R}
                cy={cy - targetStickXY[1] * R}
                r={8}
                fill="#10B981"
                stroke="#fff"
                strokeWidth={2}
              />
            </svg>
            <div className="flex w-full justify-between font-mono text-[11px] text-zinc-400">
              <span>X: {targetStickXY[0].toFixed(2)}</span>
              <span>Y: {targetStickXY[1].toFixed(2)}</span>
            </div>
            <p className="text-center text-[10px] text-zinc-500">
              Live XInput output (zero RF interference). Hold your activation key and tilt to test
              the curve.
            </p>
          </div>
        )}

        {isMouse && (
          <div className="os-card flex flex-col gap-2 rounded-2xl p-4">
            <div className="flex items-center gap-1.5 text-sm font-semibold text-white">
              <MousePointer2 className="h-4 w-4 text-[#1E90FF]" />{' '}
              {hwGyroMouse ? 'Hardware Gyro Mouse' : 'Active PC Engine'}
            </div>
            <p className="text-[11px] leading-relaxed text-zinc-400">
              {hwGyroMouse ? (
                <>
                  Runs natively inside the controller&apos;s 7.2.x firmware. OpenStation disables
                  software <code className="text-zinc-200">SendInput</code> mouse injection so the
                  cursor is never doubled.
                </>
              ) : (
                <>
                  Runs in OpenStation (or minimized to tray) using Windows{' '}
                  <code className="text-zinc-200">SendInput</code> with auto bias calibration and
                  Jibb Smart tightening.
                </>
              )}
            </p>
          </div>
        )}

        <div className="os-card flex flex-col gap-2.5 rounded-2xl p-4">
          <div className="flex items-center justify-between">
            <div className="text-xs font-semibold text-zinc-200">Live Motion Sensor</div>
            {isGpa6 && <span className="text-[10px] text-zinc-500">0xEF opt-in</span>}
          </div>
          {isGpa6 && !liveInput ? (
            <p className="text-[11px] leading-relaxed text-zinc-500">
              Raw gyro/accel readings stay off by default on 7.2.x to avoid 2.4 GHz RF glitches.
              Enable Raw 0xEF Stream in <strong>Live Test</strong> (USB-C recommended) if needed.
            </p>
          ) : (
            <>
              {renderAxisBar('Pitch (X)', gyroVec[0], 250, '°/s')}
              {renderAxisBar('Roll (Y)', gyroVec[1], 250, '°/s')}
              {renderAxisBar('Yaw (Z)', gyroVec[2], 250, '°/s')}
              <div className="my-1 h-px bg-white/8" />
              {renderAxisBar('Accel X', accelVec[0], 2, 'g')}
              {renderAxisBar('Accel Y', accelVec[1], 2, 'g')}
              {renderAxisBar('Accel Z', accelVec[2], 2, 'g')}
            </>
          )}
        </div>
      </div>
    </div>
  );
};
