import React, { useRef, useState } from 'react';
import vaderFront from '../assets/vader5pro-front.png';
import {
  type DeviceCapabilities,
  type HostStickMode,
  type InputState,
  type ProfileDto,
  type StickCurve,
  type StickSettings,
} from '../types';

interface Props {
  profile: ProfileDto;
  liveInput: InputState | null;
  capabilities: DeviceCapabilities;
  onChange: (next: ProfileDto) => void;
}

type StickSelection = 'left' | 'right' | 'both';

const PRESETS: {
  id: StickCurve;
  label: string;
  p1: { x: number; y: number };
  p2: { x: number; y: number };
}[] = [
  { id: 'standard', label: 'Linear', p1: { x: 63, y: 63 }, p2: { x: 127, y: 127 } },
  { id: 'instant', label: 'Instant', p1: { x: 64, y: 96 }, p2: { x: 127, y: 127 } },
  { id: 'delay', label: 'Delayed', p1: { x: 64, y: 32 }, p2: { x: 127, y: 127 } },
  { id: 'custom', label: 'Custom', p1: { x: 63, y: 63 }, p2: { x: 127, y: 127 } },
];

// Exact thumbstick ring centers after the shared translate(1.65%, -3.36%) scale(1.018) stage transform
const STICK_GEOMETRY = {
  left: { cx: 724.0, cy: 462.4, r: 106, pillX: 724.0, pillY: 322 },
  right: { cx: 1180.6, cy: 646.6, r: 106, pillX: 1180.6, pillY: 790 },
};

const StickOverlay: React.FC<{
  label: string;
  geom: { cx: number; cy: number; r: number; pillX: number; pillY: number };
  stick: StickSettings;
  hostMode: HostStickMode;
  liveXY: [number, number];
  selected: boolean;
  onClick: () => void;
}> = ({ label, geom, stick, hostMode, liveXY, selected, onClick }) => {
  const { cx, cy, r, pillX, pillY } = geom;
  const innerR = (stick.dead_zone / 100) * r;
  const outerR = Math.max(innerR + 6, ((100 - stick.outer_dead_zone) / 100) * r);
  const dotX = cx + liveXY[0] * r;
  const dotY = cy - liveXY[1] * r;
  const deflected = Math.hypot(liveXY[0], liveXY[1]) > 0.03;

  return (
    <g onClick={onClick} className="cursor-pointer" style={{ pointerEvents: 'all' }}>
      {/* Outer selection halo */}
      {selected && (
        <circle
          cx={cx}
          cy={cy}
          r={r + 18}
          fill="none"
          stroke="#1E90FF"
          strokeWidth={6}
          opacity={0.9}
          filter="url(#stickGlow)"
        />
      )}

      {/* Active boundary ring */}
      <circle
        cx={cx}
        cy={cy}
        r={outerR}
        fill={selected ? 'rgba(30,144,255,0.12)' : 'rgba(255,255,255,0.04)'}
        stroke={selected ? '#38BDF8' : 'rgba(255,255,255,0.35)'}
        strokeWidth={selected ? 4 : 2.5}
        strokeDasharray={selected ? undefined : '10 8'}
      />

      {/* Crosshair */}
      <line x1={cx - r} y1={cy} x2={cx + r} y2={cy} stroke="rgba(255,255,255,0.18)" strokeWidth={2} />
      <line x1={cx} y1={cy - r} x2={cx} y2={cy + r} stroke="rgba(255,255,255,0.18)" strokeWidth={2} />

      {/* Inner deadzone ring */}
      {stick.dead_zone > 0 && (
        <circle
          cx={cx}
          cy={cy}
          r={Math.max(4, innerR)}
          fill="rgba(245, 158, 11, 0.24)"
          stroke="rgba(251, 191, 36, 0.85)"
          strokeWidth={2.5}
        />
      )}

      {/* Vector line & live stick dot */}
      {deflected && (
        <line
          x1={cx}
          y1={cy}
          x2={dotX}
          y2={dotY}
          stroke="#38BDF8"
          strokeWidth={4}
          strokeLinecap="round"
        />
      )}
      <circle
        cx={dotX}
        cy={dotY}
        r={deflected ? 15 : 11}
        fill={deflected ? '#38BDF8' : selected ? '#1E90FF' : '#94A3B8'}
        stroke="#FFFFFF"
        strokeWidth={3.5}
      />

      {/* Transparent hit area */}
      <circle cx={cx} cy={cy} r={r + 24} fill="transparent" />

      {/* Floating readout pill */}
      <g transform={`translate(${pillX}, ${pillY})`}>
        <rect
          x={-110}
          y={-22}
          width={220}
          height={44}
          rx={22}
          fill={selected ? 'rgba(30,144,255,0.92)' : 'rgba(24,28,34,0.88)'}
          stroke={selected ? '#7FC4FF' : 'rgba(255,255,255,0.18)'}
          strokeWidth={2.5}
        />
        <text
          x={0}
          y={8}
          textAnchor="middle"
          fill="#FFFFFF"
          fontSize="22"
          fontWeight="700"
          fontFamily="ui-monospace, SFMono-Regular, Menlo, monospace"
        >
          {label} {(Math.abs(liveXY[0]) < 0.005 ? 0 : liveXY[0]).toFixed(2)},
          {(Math.abs(liveXY[1]) < 0.005 ? 0 : liveXY[1]).toFixed(2)}
        </text>
      </g>

      {/* Host PC mode badge */}
      {hostMode.mode !== 'off' && (
        <g transform={`translate(${pillX}, ${pillY + (label === 'LS' ? -42 : 42)})`}>
          <rect x={-72} y={-14} width={144} height={28} rx={14} fill="rgba(16,185,129,0.2)" stroke="#34D399" strokeWidth={2} />
          <text
            x={0}
            y={6}
            textAnchor="middle"
            fill="#6EE7B7"
            fontSize="16"
            fontWeight="700"
          >
            PC: {hostMode.mode.toUpperCase()}
          </text>
        </g>
      )}
    </g>
  );
};

export const SticksView: React.FC<Props> = ({
  profile,
  liveInput,
  capabilities,
  onChange,
}) => {
  const [target, setTarget] = useState<StickSelection>('right');
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [dragging, setDragging] = useState<'p1' | 'p2' | null>(null);

  const activeStick = target === 'left' ? profile.leftStick : profile.rightStick;
  const activeLive =
    target === 'left' ? (liveInput?.left_stick ?? [0, 0]) : (liveInput?.right_stick ?? [0, 0]);
  const activeHost: HostStickMode =
    target === 'left' ? profile.hostMappings.leftStick : profile.hostMappings.rightStick;

  const updateStick = (next: StickSettings) => {
    if (target === 'both') {
      onChange({ ...profile, leftStick: next, rightStick: next });
    } else if (target === 'left') {
      onChange({ ...profile, leftStick: next });
    } else {
      onChange({ ...profile, rightStick: next });
    }
  };

  const updateHost = (h: HostStickMode) => {
    if (target === 'left') {
      onChange({ ...profile, hostMappings: { ...profile.hostMappings, leftStick: h } });
    } else if (target === 'right') {
      onChange({ ...profile, hostMappings: { ...profile.hostMappings, rightStick: h } });
    }
  };

  // Interactive curve editor geometry
  const SIZE = 210;
  const PAD = 18;
  const span = SIZE - PAD * 2;
  const toX = (v: number) => PAD + (v / 127) * span;
  const toY = (v: number) => SIZE - PAD - (v / 127) * span;
  const fromClient = (clientX: number, clientY: number) => {
    const rect = svgRef.current?.getBoundingClientRect();
    if (!rect) return { x: 63, y: 63 };
    const sx = SIZE / rect.width;
    const sy = SIZE / rect.height;
    const nx = Math.max(0, Math.min(1, ((clientX - rect.left) * sx - PAD) / span));
    const ny = Math.max(0, Math.min(1, 1 - ((clientY - rect.top) * sy - PAD) / span));
    return { x: Math.round(nx * 127), y: Math.round(ny * 127) };
  };

  const dzPx = (activeStick.dead_zone / 100) * 127;
  const outPx = ((100 - activeStick.outer_dead_zone) / 100) * 127;
  const polyline = [
    `${toX(0)},${toY(0)}`,
    `${toX(dzPx)},${toY(0)}`,
    `${toX(activeStick.point1.x)},${toY(activeStick.point1.y)}`,
    `${toX(activeStick.point2.x)},${toY(activeStick.point2.y)}`,
    `${toX(outPx)},${toY(127)}`,
    `${toX(127)},${toY(127)}`,
  ].join(' ');
  const liveMag = Math.min(1, Math.hypot(activeLive[0], activeLive[1])) * 127;

  const handlePointerMove = (e: React.PointerEvent<SVGSVGElement>) => {
    if (!dragging) return;
    const pt = fromClient(e.clientX, e.clientY);
    if (dragging === 'p1') {
      const clampedX = Math.min(pt.x, activeStick.point2.x);
      updateStick({ ...activeStick, curve: 'custom', point1: { x: clampedX, y: pt.y } });
    } else {
      const clampedX = Math.max(pt.x, activeStick.point1.x);
      updateStick({ ...activeStick, curve: 'custom', point2: { x: clampedX, y: pt.y } });
    }
  };

  const selectionTitle =
    target === 'both'
      ? 'Both Sticks (LS & RS)'
      : target === 'left'
        ? 'Left Stick (LS)'
        : 'Right Stick (RS)';

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Hero Controller + Live Thumbstick Rings */}
      <div className="os-card flex flex-1 flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
        <div className="flex w-full min-h-[42px] items-center justify-between">
          <div>
            <h2 className="text-base font-semibold text-white">Analog Sticks</h2>
            <p className="text-xs text-zinc-400">
              Click either thumbstick ring to edit response curves and deadzones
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
                <filter id="stickGlow" x="-40%" y="-40%" width="180%" height="180%">
                  <feGaussianBlur stdDeviation="10" result="blur" />
                  <feMerge>
                    <feMergeNode in="blur" />
                    <feMergeNode in="SourceGraphic" />
                  </feMerge>
                </filter>
              </defs>
              <StickOverlay
                label="LS"
                geom={STICK_GEOMETRY.left}
                stick={profile.leftStick}
                hostMode={profile.hostMappings.leftStick}
                liveXY={liveInput?.left_stick ?? [0, 0]}
                selected={target === 'left' || target === 'both'}
                onClick={() => setTarget('left')}
              />
              <StickOverlay
                label="RS"
                geom={STICK_GEOMETRY.right}
                stick={profile.rightStick}
                hostMode={profile.hostMappings.rightStick}
                liveXY={liveInput?.right_stick ?? [0, 0]}
                selected={target === 'right' || target === 'both'}
                onClick={() => setTarget('right')}
              />
            </svg>
          </div>
        </div>

        <div className="flex h-5 w-full items-center justify-between text-[11px] text-zinc-400">
          <span>
            LS: <strong className="text-zinc-200">{profile.leftStick.circular ? 'Circular' : 'Square'}</strong> · DZ{' '}
            <strong className="text-zinc-200">{profile.leftStick.dead_zone}%</strong>
          </span>
          <span className="text-zinc-500">Amber ring = inner deadzone</span>
          <span>
            RS: <strong className="text-zinc-200">{profile.rightStick.circular ? 'Circular' : 'Square'}</strong> · DZ{' '}
            <strong className="text-zinc-200">{profile.rightStick.dead_zone}%</strong>
          </span>
        </div>
      </div>

      {/* Right: Stick Inspector */}
      <div className="os-card flex w-[360px] shrink-0 flex-col gap-3.5 overflow-y-auto rounded-2xl p-4">
        {/* Target selector */}
        <div className="grid grid-cols-3 gap-1.5">
          {(
            [
              { id: 'both', label: 'Both' },
              { id: 'left', label: 'Left LS' },
              { id: 'right', label: 'Right RS' },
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

        {/* Range shape */}
        <div className="grid grid-cols-2 gap-1.5">
          {[
            { circular: true, label: 'Circular Range' },
            { circular: false, label: 'Square Range' },
          ].map((opt) => (
            <button
              key={opt.label}
              onClick={() => updateStick({ ...activeStick, circular: opt.circular })}
              className={`rounded-lg py-1.5 text-xs font-medium ${
                activeStick.circular === opt.circular
                  ? 'border border-[#1E90FF]/55 bg-[#1E90FF]/20 text-[#7FC4FF]'
                  : 'os-btn-ghost'
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>

        {/* Hardware Stick Axis Inversion (7.2.x XMUL v10) */}
        {capabilities.supportsStickInvert && (
          <div className="grid grid-cols-2 gap-1.5">
            <button
              onClick={() =>
                updateStick({ ...activeStick, invert_x: !activeStick.invert_x })
              }
              className={`rounded-lg py-1.5 text-xs font-medium transition ${
                activeStick.invert_x
                  ? 'bg-[#1E90FF] text-white shadow-[0_0_10px_rgba(30,144,255,0.4)]'
                  : 'os-btn-ghost'
              }`}
            >
              Invert X {activeStick.invert_x ? '(ON)' : ''}
            </button>
            <button
              onClick={() =>
                updateStick({ ...activeStick, invert_y: !activeStick.invert_y })
              }
              className={`rounded-lg py-1.5 text-xs font-medium transition ${
                activeStick.invert_y
                  ? 'bg-[#1E90FF] text-white shadow-[0_0_10px_rgba(30,144,255,0.4)]'
                  : 'os-btn-ghost'
              }`}
            >
              Invert Y {activeStick.invert_y ? '(ON)' : ''}
            </button>
          </div>
        )}

        {/* Curve presets */}
        <div className="grid grid-cols-4 gap-1.5">
          {PRESETS.map((p) => (
            <button
              key={p.id}
              onClick={() =>
                updateStick({
                  ...activeStick,
                  curve: p.id,
                  ...(p.id !== 'custom' ? { point1: p.p1, point2: p.p2 } : {}),
                })
              }
              className={`rounded-lg py-1.5 text-xs font-medium transition ${
                activeStick.curve === p.id ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
              }`}
            >
              {p.label}
            </button>
          ))}
        </div>

        {/* Interactive SVG Response Curve */}
        <div className="flex flex-col items-center gap-2 rounded-xl border border-white/8 bg-white/3 p-3">
          <svg
            ref={svgRef}
            viewBox={`0 0 ${SIZE} ${SIZE}`}
            onPointerMove={handlePointerMove}
            onPointerUp={() => setDragging(null)}
            onPointerLeave={() => setDragging(null)}
            className="w-full max-w-[220px] rounded-xl border border-white/10 bg-[#121519] touch-none"
          >
            {[0.25, 0.5, 0.75].map((f) => (
              <React.Fragment key={f}>
                <line
                  x1={PAD + span * f}
                  y1={PAD}
                  x2={PAD + span * f}
                  y2={SIZE - PAD}
                  stroke="rgba(255,255,255,0.06)"
                  strokeWidth={1}
                />
                <line
                  x1={PAD}
                  y1={PAD + span * f}
                  x2={SIZE - PAD}
                  y2={PAD + span * f}
                  stroke="rgba(255,255,255,0.06)"
                  strokeWidth={1}
                />
              </React.Fragment>
            ))}
            <line
              x1={toX(0)}
              y1={toY(0)}
              x2={toX(127)}
              y2={toY(127)}
              stroke="rgba(255,255,255,0.16)"
              strokeDasharray="4 4"
              strokeWidth={1}
            />
            {liveMag > 2 && (
              <line
                x1={toX(liveMag)}
                y1={PAD}
                x2={toX(liveMag)}
                y2={SIZE - PAD}
                stroke="rgba(52,211,153,0.65)"
                strokeWidth={1.5}
              />
            )}
            <polyline
              points={polyline}
              fill="none"
              stroke="#1E90FF"
              strokeWidth={2.5}
              strokeLinejoin="round"
            />
            <circle
              cx={toX(activeStick.point1.x)}
              cy={toY(activeStick.point1.y)}
              r={7.5}
              fill="#1E90FF"
              stroke="#fff"
              strokeWidth={2}
              className="cursor-grab"
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                setDragging('p1');
              }}
            />
            <circle
              cx={toX(activeStick.point2.x)}
              cy={toY(activeStick.point2.y)}
              r={7.5}
              fill="#38BDF8"
              stroke="#fff"
              strokeWidth={2}
              className="cursor-grab"
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId);
                setDragging('p2');
              }}
            />
          </svg>
          <div className="text-[11px] text-zinc-400">
            P1: <strong className="text-zinc-200">({activeStick.point1.x}, {activeStick.point1.y})</strong> · P2:{' '}
            <strong className="text-zinc-200">({activeStick.point2.x}, {activeStick.point2.y})</strong>
          </div>
        </div>

        {/* Deadzone Sliders */}
        <div className="flex flex-col gap-2.5 rounded-xl border border-white/8 bg-white/3 p-3">
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Inner Deadzone</span>
              <span className="font-semibold text-white">{activeStick.dead_zone}%</span>
            </div>
            <input
              type="range"
              min={0}
              max={50}
              value={activeStick.dead_zone}
              onChange={(e) => updateStick({ ...activeStick, dead_zone: Number(e.target.value) })}
            />
          </div>
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Outer Deadzone</span>
              <span className="font-semibold text-white">{activeStick.outer_dead_zone}%</span>
            </div>
            <input
              type="range"
              min={0}
              max={40}
              value={activeStick.outer_dead_zone}
              onChange={(e) => updateStick({ ...activeStick, outer_dead_zone: Number(e.target.value) })}
            />
          </div>
        </div>

        {/* PC Host Stick Mode */}
        <div className="flex flex-col gap-2.5 rounded-xl border border-white/8 bg-white/3 p-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold text-zinc-200">PC Host Stick Mode</span>
            {target !== 'both' && activeHost.mode !== 'off' && (
              <span className="rounded bg-emerald-500/15 px-1.5 py-0.5 text-[10px] font-medium text-emerald-300">
                Silences game stick
              </span>
            )}
          </div>
          {target === 'both' ? (
            <p className="text-[11px] text-zinc-400">
              Select <strong>Left LS</strong> or <strong>Right RS</strong> individually to assign PC
              keyboard/mouse stick modes.
            </p>
          ) : (
            <>
              <select
                value={activeHost.mode}
                onChange={(e) => {
                  const m = e.target.value as HostStickMode['mode'];
                  if (m === 'off') updateHost({ mode: 'off' });
                  else if (m === 'mouse') updateHost({ mode: 'mouse', speed: 45, deadZone: 12 });
                  else if (m === 'wasd') updateHost({ mode: 'wasd', deadZone: 18 });
                  else if (m === 'arrows') updateHost({ mode: 'arrows', deadZone: 18 });
                  else updateHost({ mode: 'scroll', speed: 40, deadZone: 14 });
                }}
                className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
              >
                <option value="off">Off (Standard controller stick)</option>
                <option value="mouse">Mouse pointer (Windows)</option>
                <option value="wasd">WASD keys (Windows)</option>
                <option value="arrows">Arrow keys (Windows)</option>
                <option value="scroll">Mouse scroll (Windows)</option>
              </select>

              {activeHost.mode !== 'off' && (
                <div className="grid grid-cols-2 gap-3">
                  {'speed' in activeHost && (
                    <div className="flex flex-col gap-1">
                      <div className="flex justify-between text-[11px] text-zinc-400">
                        <span>Speed</span>
                        <span className="text-white">{Math.round(activeHost.speed)}</span>
                      </div>
                      <input
                        type="range"
                        min={5}
                        max={100}
                        value={activeHost.speed}
                        onChange={(e) =>
                          updateHost({ ...activeHost, speed: Number(e.target.value) })
                        }
                      />
                    </div>
                  )}
                  <div className="flex flex-col gap-1">
                    <div className="flex justify-between text-[11px] text-zinc-400">
                      <span>Host Deadzone</span>
                      <span className="text-white">{Math.round(activeHost.deadZone)}%</span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={45}
                      value={activeHost.deadZone}
                      onChange={(e) =>
                        updateHost({ ...activeHost, deadZone: Number(e.target.value) })
                      }
                    />
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
};
