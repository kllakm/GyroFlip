import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Vibrate } from 'lucide-react';
import { api } from '../api';
import vaderFront from '../assets/vader5pro-front.png';
import {
  ALL_REMAPPABLE,
  type ControllerKey,
  type DeviceCapabilities,
  type InputState,
  KEY_LABELS,
  type ProfileDto,
  type TriggerGear,
  type TriggerHapticModes,
  type TriggerTravel,
} from '../types';

interface Props {
  profile: ProfileDto;
  liveInput: InputState | null;
  capabilities: DeviceCapabilities;
  triggerHaptics?: TriggerHapticModes | null;
  onToggleTriggerHaptic?: (side: 'left' | 'right', enabled: boolean) => Promise<void> | void;
  onChange: (next: ProfileDto) => void;
}

type TriggerSelection = 'left' | 'right' | 'both';

const TRAVEL_PRESETS: { label: string; travel: TriggerTravel }[] = [
  { label: 'Full Travel', travel: { start: 0, end: 255 } },
  { label: 'Short Pull', travel: { start: 0, end: 100 } },
  { label: 'Hair Trigger', travel: { start: 0, end: 40 } },
];

const TICK_COUNT = 36;
const ARCH_START_DEG = -195;
const ARCH_SWEEP_DEG = 210;

interface ArchProps {
  label: string;
  cx: number;
  cy: number;
  r: number;
  travel: TriggerTravel;
  liveValue: number;
  selected: boolean;
  pulsing: boolean;
  onClick: () => void;
}

const TriggerArch: React.FC<ArchProps> = ({
  label,
  cx,
  cy,
  r,
  travel,
  liveValue,
  selected,
  pulsing,
  onClick,
}) => {
  const startFrac = travel.start / 255;
  const endFrac = travel.end / 255;
  const clamped = Math.max(0, Math.min(1, liveValue));
  const pct = Math.round(clamped * 100);
  const rInner = r - 17;
  const rOuter = r + 17;

  const startRad = (ARCH_START_DEG * Math.PI) / 180;
  const endRad = ((ARCH_START_DEG + ARCH_SWEEP_DEG) * Math.PI) / 180;
  const glowPath = [
    `M ${cx + Math.cos(startRad) * r} ${cy + Math.sin(startRad) * r}`,
    `A ${r} ${r} 0 1 1 ${cx + Math.cos(endRad) * r} ${cy + Math.sin(endRad) * r}`,
  ].join(' ');

  return (
    <g onClick={onClick} className="cursor-pointer" style={{ pointerEvents: 'all' }}>
      {/* Subtle curved horseshoe backdrop glow (only on selected or rumble pulse) */}
      {(selected || pulsing) && (
        <path
          d={glowPath}
          fill="none"
          stroke={pulsing ? 'rgba(56, 189, 248, 0.55)' : 'rgba(30, 144, 255, 0.08)'}
          strokeWidth={pulsing ? 32 : 14}
          strokeLinecap="round"
          filter="url(#triggerGlow)"
        />
      )}

      {/* Radial tick marks: muted neutral track vs vivid live actuation */}
      {Array.from({ length: TICK_COUNT }, (_, i) => {
        const frac = i / (TICK_COUNT - 1);
        const deg = ARCH_START_DEG + frac * ARCH_SWEEP_DEG;
        const rad = (deg * Math.PI) / 180;
        const x1 = cx + Math.cos(rad) * rInner;
        const y1 = cy + Math.sin(rad) * rInner;
        const x2 = cx + Math.cos(rad) * rOuter;
        const y2 = cy + Math.sin(rad) * rOuter;

        const inWindow = frac >= startFrac - 0.001 && frac <= endFrac + 0.001;
        const isLiveLit = clamped > 0.01 && frac <= clamped + 0.001;

        let stroke = 'rgba(255,255,255,0.07)';
        let width = 4;
        let filter: string | undefined;

        if (pulsing) {
          stroke = '#38BDF8';
          width = 8;
          filter = 'url(#liveTickGlow)';
        } else if (isLiveLit) {
          stroke = frac > 0.72 ? '#38BDF8' : '#1E90FF';
          width = 8.5;
          filter = 'url(#liveTickGlow)';
        } else if (inWindow) {
          stroke = selected ? 'rgba(148,163,184,0.45)' : 'rgba(255,255,255,0.18)';
          width = 4.5;
        }

        return (
          <line
            key={i}
            x1={x1}
            y1={y1}
            x2={x2}
            y2={y2}
            stroke={stroke}
            strokeWidth={width}
            strokeLinecap="round"
            filter={filter}
          />
        );
      })}

      {/* Transparent click target */}
      <circle cx={cx} cy={cy} r={rOuter + 14} fill="transparent" />

      {/* Center label */}
      <text
        x={cx}
        y={cy - 10}
        textAnchor="middle"
        fill={selected || pulsing ? '#FFFFFF' : '#8B95A5'}
        fontSize="42"
        fontWeight="700"
        letterSpacing="2"
      >
        {label}
      </text>
      {(selected || pulsing) && (
        <rect
          x={cx - 28}
          y={cy + 2}
          width={56}
          height={3.5}
          rx={2}
          fill={pulsing ? '#38BDF8' : '#1E90FF'}
          opacity={0.85}
        />
      )}
      <text
        x={cx}
        y={cy + 36}
        textAnchor="middle"
        fill={clamped > 0.01 ? '#38BDF8' : selected ? '#CBD5E1' : '#5D6673'}
        fontSize="26"
        fontWeight="600"
        fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
      >
        {pct}%
      </text>
    </g>
  );
};

function findToggleTurboSource(profile: ProfileDto, trigger: 'lt' | 'rt'): ControllerKey | null {
  for (const key of ALL_REMAPPABLE) {
    const b = profile.bindings[key];
    if (!b?.turbo || b.turbo.mode !== 'toggle') continue;
    const isTarget =
      (b.action.kind === 'remap' && b.action.value === trigger) ||
      (b.action.kind === 'standard' && key === trigger);
    if (isTarget) return key;
  }
  return null;
}

export const TriggersView: React.FC<Props> = ({
  profile,
  liveInput,
  capabilities,
  triggerHaptics,
  onToggleTriggerHaptic,
  onChange,
}) => {
  const [target, setTarget] = useState<TriggerSelection>('left');
  const [pulsing, setPulsing] = useState<{ left: boolean; right: boolean }>({
    left: false,
    right: false,
  });
  const [turboAlert, setTurboAlert] = useState<{ left: boolean; right: boolean }>({
    left: false,
    right: false,
  });

  const ltHistRef = useRef<{
    lastHigh: boolean;
    lastFlipAt: number;
    pulseStartAt: number | null;
    recentFlips: number[];
  }>({ lastHigh: false, lastFlipAt: 0, pulseStartAt: null, recentFlips: [] });
  const rtHistRef = useRef<{
    lastHigh: boolean;
    lastFlipAt: number;
    pulseStartAt: number | null;
    recentFlips: number[];
  }>({ lastHigh: false, lastFlipAt: 0, pulseStartAt: null, recentFlips: [] });

  const ltTurboSource = useMemo(() => findToggleTurboSource(profile, 'lt'), [profile]);
  const rtTurboSource = useMemo(() => findToggleTurboSource(profile, 'rt'), [profile]);

  // Detect sustained rapid 0 <-> 1 full-scale pulses (>= 3s) that may indicate toggle turbo
  useEffect(() => {
    if (!liveInput) return;
    const now = Date.now();
    const updateSide = (
      val: number,
      ref: {
        lastHigh: boolean;
        lastFlipAt: number;
        pulseStartAt: number | null;
        recentFlips: number[];
      }
    ) => {
      const high = val > 0.7;
      const low = val < 0.3;
      if ((high && !ref.lastHigh) || (low && ref.lastHigh)) {
        ref.lastHigh = high;
        ref.lastFlipAt = now;
        ref.recentFlips = ref.recentFlips.filter((t) => now - t < 900);
        ref.recentFlips.push(now);
        if (ref.recentFlips.length >= 2) {
          ref.pulseStartAt = ref.pulseStartAt ?? now;
        }
      }
      if (ref.pulseStartAt !== null && now - ref.lastFlipAt > 750) {
        ref.pulseStartAt = null;
        ref.recentFlips = [];
      }
      return ref.pulseStartAt !== null && now - ref.pulseStartAt >= 3000;
    };
    const l = updateSide(liveInput.left_trigger, ltHistRef.current);
    const r = updateSide(liveInput.right_trigger, rtHistRef.current);
    setTurboAlert((prev) => (prev.left === l && prev.right === r ? prev : { left: l, right: r }));
  }, [liveInput]);

  // Auto-clear alert shortly after pulsing stops
  useEffect(() => {
    if (!turboAlert.left && !turboAlert.right) return;
    const id = window.setInterval(() => {
      const now = Date.now();
      const checkClear = (ref: {
        lastFlipAt: number;
        pulseStartAt: number | null;
        recentFlips: number[];
      }) => {
        if (ref.pulseStartAt !== null && now - ref.lastFlipAt > 750) {
          ref.pulseStartAt = null;
          ref.recentFlips = [];
        }
        return ref.pulseStartAt !== null && now - ref.pulseStartAt >= 3000;
      };
      const l = checkClear(ltHistRef.current);
      const r = checkClear(rtHistRef.current);
      setTurboAlert((prev) => (prev.left === l && prev.right === r ? prev : { left: l, right: r }));
    }, 300);
    return () => window.clearInterval(id);
  }, [turboAlert.left, turboAlert.right]);

  const activeTravel = target === 'right' ? profile.rightTrigger : profile.leftTrigger;
  const activeLive =
    target === 'right' ? (liveInput?.right_trigger ?? 0) : (liveInput?.left_trigger ?? 0);
  const tv = profile.triggerVibration;
  const activeGear: TriggerGear = target === 'right' ? tv.right : tv.left;

  const updateTravel = (travel: TriggerTravel) => {
    if (target === 'both') {
      onChange({ ...profile, leftTrigger: travel, rightTrigger: travel });
    } else if (target === 'left') {
      onChange({ ...profile, leftTrigger: travel });
    } else {
      onChange({ ...profile, rightTrigger: travel });
    }
  };

  const updateGear = (gear: TriggerGear) => {
    if (target === 'both') {
      onChange({
        ...profile,
        triggerVibration: { ...tv, left: gear, right: gear },
      });
    } else if (target === 'left') {
      onChange({ ...profile, triggerVibration: { ...tv, left: gear } });
    } else {
      onChange({ ...profile, triggerVibration: { ...tv, right: gear } });
    }
  };

  const isGpa6 = capabilities.dialect === 'gpa6';
  const ltWaveOn = (triggerHaptics?.leftMode ?? 0) === 2;
  const rtWaveOn = (triggerHaptics?.rightMode ?? 0) === 2;
  const triggerVibOn = isGpa6
    ? target === 'left'
      ? ltWaveOn
      : target === 'right'
        ? rtWaveOn
        : ltWaveOn || rtWaveOn
    : tv.enabled;

  const testRumble = async () => {
    if (pulsing.left || pulsing.right) return;
    const l = target === 'right' ? 0 : 210;
    const r = target === 'left' ? 0 : 210;
    setPulsing({ left: l > 0, right: r > 0 });
    try {
      await api.testMotors(0, 0, l, r, 350);
    } finally {
      setPulsing({ left: false, right: false });
    }
  };

  // Response ramp graph math (0..255 input -> 0..255 output)
  const GW = 300;
  const GH = 156;
  const PAD = 18;
  const gx = (v: number) => PAD + (v / 255) * (GW - PAD * 2);
  const gy = (v: number) => GH - PAD - (v / 255) * (GH - PAD * 2);

  const rampPoints = [
    `${gx(0)},${gy(0)}`,
    `${gx(activeTravel.start)},${gy(0)}`,
    `${gx(activeTravel.end)},${gy(255)}`,
    `${gx(255)},${gy(255)}`,
  ].join(' ');
  const fillPoints = `${gx(0)},${gy(0)} ${rampPoints} ${gx(255)},${gy(0)}`;

  const liveOutput = Math.max(0, Math.min(1, activeLive)) * 255;
  const liveMarkerX =
    liveOutput <= 0.5
      ? activeTravel.start
      : activeTravel.start +
        (liveOutput / 255) * Math.max(1, activeTravel.end - activeTravel.start);

  const selectionTitle =
    target === 'both'
      ? 'Both Triggers (LT & RT)'
      : target === 'left'
        ? 'Left Trigger (LT)'
        : 'Right Trigger (RT)';

  const alertMessage = (() => {
    if (turboAlert.right) {
      return rtTurboSource
        ? `Continuous RT input · Turbo may be active (press ${KEY_LABELS[rtTurboSource]} to toggle off)`
        : 'Continuous RT input · Turbo may be active';
    }
    if (turboAlert.left) {
      return ltTurboSource
        ? `Continuous LT input · Turbo may be active (press ${KEY_LABELS[ltTurboSource]} to toggle off)`
        : 'Continuous LT input · Turbo may be active';
    }
    return null;
  })();

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Hero Controller + Radial LT/RT Arches (shared stage coordinates) */}
      <div className="os-card flex flex-1 flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
        <div className="flex w-full min-h-[42px] items-center justify-between">
          <div>
            <h2 className="text-base font-semibold text-white">Trigger Configuration</h2>
            <p className="text-xs text-zinc-400">
              Click either LT or RT arch to customize travel range and haptics
            </p>
          </div>
          <span className="rounded-lg border border-[#1E90FF]/35 bg-[#1E90FF]/12 px-2.5 py-1 text-xs font-medium text-[#7FC4FF]">
            {selectionTitle}
          </span>
        </div>

        <div
          className="relative flex w-full flex-1 items-center justify-center min-h-0 p-4 xl:p-7"
          style={{ containerType: 'size' }}
        >
          <div
            className="relative select-none"
            style={{
              width: 'min(94cqw, calc(94cqh * 1.6), 900px)',
              height: 'min(94cqh, calc(94cqw / 1.6), 562.5px)',
            }}
          >
            <img
              src={vaderFront}
              alt="Flydigi Vader 5 Pro"
              draggable={false}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain"
              style={{ transform: 'translate(1.65%, -3.36%) scale(1.018)' }}
            />
            <svg
              viewBox="0 0 2000 1250"
              className="pointer-events-none absolute inset-0 h-full w-full"
            >
              <defs>
                <filter id="triggerGlow" x="-40%" y="-40%" width="180%" height="180%">
                  <feGaussianBlur stdDeviation="10" result="blur" />
                  <feMerge>
                    <feMergeNode in="blur" />
                    <feMergeNode in="SourceGraphic" />
                  </feMerge>
                </filter>
                <filter id="liveTickGlow" x="-60%" y="-60%" width="220%" height="220%">
                  <feGaussianBlur stdDeviation="5" result="blur" />
                  <feMerge>
                    <feMergeNode in="blur" />
                    <feMergeNode in="SourceGraphic" />
                  </feMerge>
                </filter>
              </defs>
              <TriggerArch
                label="LT"
                cx={635}
                cy={205}
                r={126}
                travel={profile.leftTrigger}
                liveValue={liveInput?.left_trigger ?? 0}
                selected={target === 'left' || target === 'both'}
                pulsing={pulsing.left}
                onClick={() => setTarget('left')}
              />
              <TriggerArch
                label="RT"
                cx={1405}
                cy={205}
                r={126}
                travel={profile.rightTrigger}
                liveValue={liveInput?.right_trigger ?? 0}
                selected={target === 'right' || target === 'both'}
                pulsing={pulsing.right}
                onClick={() => setTarget('right')}
              />
            </svg>
          </div>

          {/* Non-shifting sustained pulse / possible turbo notice */}
          {alertMessage && (
            <div className="absolute bottom-3 left-1/2 -translate-x-1/2 flex items-center gap-2 rounded-lg bg-[#1E2229]/92 px-3.5 py-2 text-xs font-medium text-zinc-200 shadow-[0_8px_24px_rgba(0,0,0,0.45)] backdrop-blur-md">
              <span className="h-2 w-2 shrink-0 rounded-full bg-amber-400/90" />
              {alertMessage}
            </div>
          )}
        </div>

        <div className="flex h-5 w-full items-center justify-between text-[11px] text-zinc-400">
          <span>
            LT window:{' '}
            <strong className="text-zinc-200">
              {profile.leftTrigger.start} → {profile.leftTrigger.end}
            </strong>
          </span>
          <span className="text-zinc-500">Live arch sweep shows post-window output (0–100%)</span>
          <span>
            RT window:{' '}
            <strong className="text-zinc-200">
              {profile.rightTrigger.start} → {profile.rightTrigger.end}
            </strong>
          </span>
        </div>
      </div>

      {/* Right: Inspector Panel */}
      <div className="os-card flex w-[360px] shrink-0 flex-col gap-4 overflow-y-auto rounded-2xl p-4">
        <div className="grid grid-cols-3 gap-1.5">
          {(
            [
              { id: 'both', label: 'Both' },
              { id: 'left', label: 'Left LT' },
              { id: 'right', label: 'Right RT' },
            ] as const
          ).map((opt) => (
            <button
              key={opt.id}
              onClick={() => setTarget(opt.id)}
              className={`rounded-lg py-2 text-xs font-semibold transition ${
                target === opt.id
                  ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.45)]'
                  : 'os-btn-ghost'
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>

        <div className="flex flex-col gap-2 rounded-xl border border-white/8 bg-white/3 p-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold text-zinc-200">Response Curve</span>
            <span className="font-mono text-[11px] text-[#7FC4FF]">
              {activeTravel.start} – {activeTravel.end} / 255
            </span>
          </div>
          <svg
            viewBox={`0 0 ${GW} ${GH}`}
            className="w-full rounded-lg border border-white/8 bg-[#121519]"
          >
            {[0.25, 0.5, 0.75].map((f) => (
              <React.Fragment key={f}>
                <line
                  x1={PAD + (GW - PAD * 2) * f}
                  y1={PAD}
                  x2={PAD + (GW - PAD * 2) * f}
                  y2={GH - PAD}
                  stroke="rgba(255,255,255,0.06)"
                  strokeWidth={1}
                />
                <line
                  x1={PAD}
                  y1={PAD + (GH - PAD * 2) * f}
                  x2={GW - PAD}
                  y2={PAD + (GH - PAD * 2) * f}
                  stroke="rgba(255,255,255,0.06)"
                  strokeWidth={1}
                />
              </React.Fragment>
            ))}
            <line
              x1={gx(0)}
              y1={gy(0)}
              x2={gx(255)}
              y2={gy(255)}
              stroke="rgba(255,255,255,0.16)"
              strokeDasharray="4 4"
              strokeWidth={1}
            />
            <polygon points={fillPoints} fill="rgba(30,144,255,0.14)" />
            <polyline
              points={rampPoints}
              fill="none"
              stroke="#38BDF8"
              strokeWidth={2.5}
              strokeLinejoin="round"
            />
            <circle cx={gx(activeTravel.start)} cy={gy(0)} r={5} fill="#1E90FF" stroke="#fff" strokeWidth={1.5} />
            <circle cx={gx(activeTravel.end)} cy={gy(255)} r={5} fill="#38BDF8" stroke="#fff" strokeWidth={1.5} />
            {activeLive > 0.01 && (
              <circle cx={gx(liveMarkerX)} cy={gy(liveOutput)} r={5} fill="#34D399" stroke="#fff" strokeWidth={1.5} />
            )}
            <text x={PAD} y={13} fill="#71717A" fontSize="10">
              Output
            </text>
            <text x={GW - PAD} y={GH - 4} textAnchor="end" fill="#71717A" fontSize="10">
              Input →
            </text>
          </svg>
        </div>

        <div className="flex gap-1.5">
          {TRAVEL_PRESETS.map((p) => {
            const active =
              activeTravel.start === p.travel.start && activeTravel.end === p.travel.end;
            return (
              <button
                key={p.label}
                onClick={() => updateTravel(p.travel)}
                className={`flex-1 rounded-lg py-1.5 text-xs font-medium ${
                  active ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                }`}
              >
                {p.label}
              </button>
            );
          })}
        </div>

        <div className="flex flex-col gap-3 rounded-xl border border-white/8 bg-white/3 p-3">
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Start Point</span>
              <span className="font-mono text-white">
                {Math.round((activeTravel.start / 255) * 100)}% ({activeTravel.start})
              </span>
            </div>
            <input
              type="range"
              min={0}
              max={250}
              value={activeTravel.start}
              onChange={(e) => {
                const start = Number(e.target.value);
                updateTravel({ start, end: Math.max(start + 5, activeTravel.end) });
              }}
            />
          </div>
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Full Point</span>
              <span className="font-mono text-white">
                {Math.round((activeTravel.end / 255) * 100)}% ({activeTravel.end})
              </span>
            </div>
            <input
              type="range"
              min={5}
              max={255}
              value={activeTravel.end}
              onChange={(e) => {
                const end = Number(e.target.value);
                updateTravel({ start: Math.min(activeTravel.start, end - 5), end });
              }}
            />
          </div>
        </div>

        <div className="flex flex-col gap-3 rounded-xl border border-white/8 bg-white/3 p-3">
          <div className="flex items-center justify-between">
            <div>
              <span className="text-xs font-semibold text-zinc-200">Trigger Vibration</span>
              {isGpa6 && (
                <div className="text-[10px] text-zinc-400">
                  Follow Rumble (Wave) · {triggerVibOn ? 'Active' : 'Off'}
                </div>
              )}
            </div>
            <div className="flex items-center gap-2">
              <button
                disabled={pulsing.left || pulsing.right}
                onClick={testRumble}
                className="os-btn-ghost flex items-center gap-1 rounded-md px-2 py-1 text-[11px] disabled:opacity-55"
                title="Test only the selected trigger motor(s)"
              >
                <Vibrate className="h-3 w-3" />{' '}
                {pulsing.left || pulsing.right ? 'Testing…' : 'Test'}
              </button>
              <button
                onClick={async () => {
                  const nextOn = !triggerVibOn;
                  if (isGpa6 && onToggleTriggerHaptic) {
                    if (target === 'both') {
                      await onToggleTriggerHaptic('left', nextOn);
                      await onToggleTriggerHaptic('right', nextOn);
                    } else {
                      await onToggleTriggerHaptic(target, nextOn);
                    }
                  }
                  onChange({
                    ...profile,
                    triggerVibration: { ...tv, enabled: nextOn },
                  });
                }}
                className={`h-5 w-10 rounded-full p-0.5 transition ${
                  triggerVibOn ? 'bg-[#1E90FF]' : 'bg-white/15'
                }`}
              >
                <div
                  className={`h-4 w-4 rounded-full bg-white transition-transform ${
                    triggerVibOn ? 'translate-x-5' : 'translate-x-0'
                  }`}
                />
              </button>
            </div>
          </div>

          <div
            className={`grid grid-cols-2 gap-x-3 gap-y-2 ${
              triggerVibOn ? '' : 'opacity-45 pointer-events-none'
            }`}
          >
            {(
              isGpa6
                ? ([
                    ['Min', 'minimum'],
                    ['Max', 'maximum'],
                  ] as const)
                : ([
                    ['Min', 'minimum'],
                    ['Max', 'maximum'],
                    ['Filter', 'filter'],
                    ['Gain', 'scale'],
                  ] as const)
            ).map(([label, field]) => (
              <div key={field} className="flex flex-col gap-0.5">
                <div className="flex justify-between text-[11px] text-zinc-400">
                  <span>{label}</span>
                  <span className="text-white">{activeGear[field]}</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={255}
                  value={activeGear[field]}
                  onChange={(e) => updateGear({ ...activeGear, [field]: Number(e.target.value) })}
                />
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};
