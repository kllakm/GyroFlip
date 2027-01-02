import React, { useEffect, useMemo, useRef, useState } from 'react';
import { AlertTriangle, Minus, Plus, RotateCcw } from 'lucide-react';
import { api } from '../api';
import vaderFront from '../assets/vader5pro-front.png';
import { BTN_OVERLAYS } from '../assets/btn-overlays/manifest';
import {
  type ControllerKey,
  type InputState,
  type ProtocolDialect,
  type XInputStateDto,
} from '../types';

interface Props {
  liveInput: InputState | null;
  mappedOutput: XInputStateDto | null;
  streamActive: boolean;
  hz: number;
  xinputHz: number;
  dialect: ProtocolDialect;
  rawStreamOptIn: boolean;
  onToggleRawStream: (enabled: boolean) => void;
}

type OutputMode = 'mapping' | 'original';

const SECTORS = 36;

// Pixel-verified centers on raw 2000×1250 vader5pro-front.png (inside shared stage transform)
const FACE_BUTTONS: {
  key: ControllerKey;
  kind: 'circle' | 'pill';
  cx: number;
  cy: number;
  r?: number;
  w?: number;
  h?: number;
  rot?: number;
  label?: string;
}[] = [
  { key: 'y', kind: 'circle', cx: 1295, cy: 428, r: 42, label: 'Y' },
  { key: 'x', kind: 'circle', cx: 1216, cy: 506, r: 42, label: 'X' },
  { key: 'b', kind: 'circle', cx: 1374, cy: 506, r: 42, label: 'B' },
  { key: 'a', kind: 'circle', cx: 1295, cy: 584, r: 42, label: 'A' },
  { key: 'z', kind: 'circle', cx: 1412, cy: 646, r: 33, label: 'Z' },
  { key: 'c', kind: 'circle', cx: 1345, cy: 705, r: 33, label: 'C' },
  { key: 'up', kind: 'circle', cx: 838, cy: 612, r: 28 },
  { key: 'down', kind: 'circle', cx: 838, cy: 740, r: 28 },
  { key: 'left', kind: 'circle', cx: 774, cy: 676, r: 28 },
  { key: 'right', kind: 'circle', cx: 902, cy: 676, r: 28 },
  { key: 'select', kind: 'pill', cx: 905, cy: 474, w: 68, h: 42, rot: 40 },
  { key: 'start', kind: 'pill', cx: 1092, cy: 474, w: 68, h: 42, rot: -40 },
  { key: 'home', kind: 'circle', cx: 998, cy: 396, r: 62 },
];

// Thumbstick ring centers on raw 2000×1250 vader5pro-front.png (inside shared stage transform)
const STICK_COORDS = {
  left: { cx: 695, cy: 494, r: 104 },
  right: { cx: 1143, cy: 682, r: 104 },
};

const HIDDEN_KEYS = new Set<ControllerKey>([
  'lt',
  'rt',
  'lb',
  'rb',
  'lm',
  'rm',
  'm1',
  'm2',
  'm3',
  'm4',
]);

const HIDDEN_OVERLAYS = BTN_OVERLAYS.filter((o) => HIDDEN_KEYS.has(o.key)).map((o) => {
  const topOffset =
    o.key === 'lt' || o.key === 'rt' ? -1.4 : o.key === 'm3' || o.key === 'm4' ? 0.8 : 0;
  return { ...o, top: o.top + topOffset };
});

function computeAvgError(sectors: number[]): number | null {
  const samples = sectors.filter((v) => v > 0.25);
  if (samples.length < 12) return null;
  const sum = samples.reduce((acc, r) => acc + Math.abs(r - 1.0), 0);
  return (sum / samples.length) * 100;
}

const SculptedOverlayBtn: React.FC<{
  src: string;
  label: string;
  left: number;
  top: number;
  width: number;
  height: number;
  pressed: boolean;
  analog?: number;
}> = ({ src, label, left, top, width, height, pressed, analog }) => {
  const isAnalog = analog !== undefined;
  const fillRatio = isAnalog ? Math.max(0, Math.min(1, analog)) : pressed ? 1 : 0;
  const lit = pressed || fillRatio > 0.04;
  return (
    <div
      style={{
        left: `${left}%`,
        top: `${top}%`,
        width: `${width}%`,
        height: `${height}%`,
        transform: 'scale(1.15)',
        transformOrigin: 'center center',
      }}
      className="pointer-events-none absolute select-none"
    >
      {isAnalog ? (
        <>
          <img
            src={src}
            alt={label}
            draggable={false}
            className="h-full w-full object-contain"
            style={{
              opacity: 0.58,
              filter: 'grayscale(1) brightness(0.58) contrast(1.25)',
            }}
          />
          {fillRatio > 0.01 && (
            <div
              className="pointer-events-none absolute inset-0"
              style={{
                filter: 'drop-shadow(0 0 8px rgba(30,144,255,0.9))',
              }}
            >
              <img
                src={src}
                alt=""
                aria-hidden="true"
                draggable={false}
                className="h-full w-full object-contain transition-[clip-path] duration-75"
                style={{
                  clipPath:
                    fillRatio < 0.99
                      ? `inset(${Math.round((1 - fillRatio) * 100)}% 0 0 0)`
                      : undefined,
                  filter: 'brightness(1.15)',
                }}
              />
            </div>
          )}
        </>
      ) : (
        <img
          src={src}
          alt={label}
          draggable={false}
          className="h-full w-full object-contain transition-all duration-75"
          style={{
            opacity: lit ? 1 : 0.58,
            filter: lit
              ? 'brightness(1.15) drop-shadow(0 0 10px rgba(30,144,255,0.92))'
              : 'grayscale(1) brightness(0.58) contrast(1.25)',
          }}
        />
      )}
    </div>
  );
};

interface StickOverlayTestProps {
  clipId: string;
  cx: number;
  cy: number;
  r: number;
  xy: [number, number];
  pressed: boolean;
  zoom: number;
  testCircularity: boolean;
  sectors: number[];
}

const StickOverlayTest: React.FC<StickOverlayTestProps> = ({
  clipId,
  cx,
  cy,
  r,
  xy,
  pressed,
  zoom,
  testCircularity,
  sectors,
}) => {
  const scaledR = r * zoom;
  const polyPath = useMemo(() => {
    if (!testCircularity) return '';
    const pts: string[] = [];
    for (let i = 0; i < SECTORS; i++) {
      const val = sectors[i];
      if (val <= 0.01) continue;
      const ang = (i / SECTORS) * Math.PI * 2;
      const px = cx + Math.cos(ang) * val * scaledR;
      const py = cy - Math.sin(ang) * val * scaledR;
      pts.push(`${px.toFixed(1)},${py.toFixed(1)}`);
    }
    return pts.length >= 3 ? pts.join(' ') : '';
  }, [testCircularity, sectors, scaledR, cx, cy]);

  const rawDx = xy[0] * scaledR;
  const rawDy = -xy[1] * scaledR;
  const dist = Math.hypot(rawDx, rawDy);
  const clampFactor = dist > r ? r / dist : 1;
  const dotX = cx + rawDx * clampFactor;
  const dotY = cy + rawDy * clampFactor;
  const deflected = Math.hypot(xy[0], xy[1]) > 0.025;

  return (
    <g>
      {/* Outer ring (doubles as L3/R3 click highlight) */}
      <circle
        cx={cx}
        cy={cy}
        r={r}
        fill={pressed ? 'rgba(30,144,255,0.32)' : 'rgba(10,14,20,0.28)'}
        stroke={pressed ? '#60C5FF' : 'rgba(255,255,255,0.30)'}
        strokeWidth={pressed ? 8 : 3}
      />

      {/* Clipped interior so zoomed circularity polygon stays inside the stick ring */}
      <g clipPath={`url(#${clipId})`}>
        {zoom > 1 && (
          <circle
            cx={cx}
            cy={cy}
            r={r * 0.5}
            fill="none"
            stroke="rgba(255,255,255,0.16)"
            strokeWidth={2}
            strokeDasharray="6 6"
          />
        )}
        <line
          x1={cx - r}
          y1={cy}
          x2={cx + r}
          y2={cy}
          stroke="rgba(255,255,255,0.20)"
          strokeWidth={2}
        />
        <line
          x1={cx}
          y1={cy - r}
          x2={cx}
          y2={cy + r}
          stroke="rgba(255,255,255,0.20)"
          strokeWidth={2}
        />

        {polyPath && (
          <polygon
            points={polyPath}
            fill="rgba(30,144,255,0.22)"
            stroke="#38BDF8"
            strokeWidth={3}
          />
        )}
      </g>

      {/* Deflection vector + live stick indicator dot */}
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
        r={deflected ? 13 : 11}
        fill={deflected ? '#38BDF8' : '#1E90FF'}
        stroke="#FFFFFF"
        strokeWidth={3.5}
      />
    </g>
  );
};

export const LiveTestView: React.FC<Props> = ({
  liveInput,
  mappedOutput,
  streamActive,
  hz,
  xinputHz,
  dialect,
  rawStreamOptIn,
  onToggleRawStream,
}) => {
  const [mode, setMode] = useState<OutputMode>('mapping');
  const [zoom, setZoom] = useState(1);
  const [testCircularity, setTestCircularity] = useState(false);
  const [gripVibOn, setGripVibOn] = useState(false);
  const [lSectors, setLSectors] = useState<number[]>(() => Array(SECTORS).fill(0));
  const [rSectors, setRSectors] = useState<number[]>(() => Array(SECTORS).fill(0));
  const vibTimerRef = useRef<number | null>(null);

  const isGpa6 = dialect === 'gpa6';

  const handleModeSwitch = (next: OutputMode) => {
    setMode(next);
    if (isGpa6) {
      if (next === 'original' && !rawStreamOptIn) {
        onToggleRawStream(true);
      } else if (next === 'mapping' && rawStreamOptIn) {
        onToggleRawStream(false);
      }
    }
  };

  useEffect(() => {
    if (vibTimerRef.current !== null) {
      window.clearInterval(vibTimerRef.current);
      vibTimerRef.current = null;
    }
    if (!gripVibOn) {
      api.rumbleTest(0, 0, 0, 0).catch(() => {});
      return;
    }
    api.rumbleTest(160, 160, 0, 0).catch(() => {});
    vibTimerRef.current = window.setInterval(() => {
      api.rumbleTest(160, 160, 0, 0).catch(() => {});
    }, 75);
    return () => {
      if (vibTimerRef.current !== null) {
        window.clearInterval(vibTimerRef.current);
        vibTimerRef.current = null;
      }
      api.rumbleTest(0, 0, 0, 0).catch(() => {});
    };
  }, [gripVibOn]);

  const activeButtons = useMemo(() => {
    if (mode === 'original') return new Set(liveInput?.buttons ?? []);
    return new Set(mappedOutput?.buttons ?? []);
  }, [mode, liveInput, mappedOutput]);

  const leftStick: [number, number] =
    mode === 'original'
      ? liveInput?.left_stick ?? [0, 0]
      : mappedOutput?.leftStick ?? [0, 0];
  const rightStick: [number, number] =
    mode === 'original'
      ? liveInput?.right_stick ?? [0, 0]
      : mappedOutput?.rightStick ?? [0, 0];
  const ltVal =
    mode === 'original'
      ? liveInput?.left_trigger ?? 0
      : mappedOutput?.leftTrigger ?? 0;
  const rtVal =
    mode === 'original'
      ? liveInput?.right_trigger ?? 0
      : mappedOutput?.rightTrigger ?? 0;
  const activeHz = mode === 'original' ? (streamActive ? hz : 0) : xinputHz;

  useEffect(() => {
    if (!testCircularity) return;
    const record = (
      xy: [number, number],
      setter: React.Dispatch<React.SetStateAction<number[]>>
    ) => {
      const r = Math.hypot(xy[0], xy[1]);
      if (r < 0.35) return;
      let ang = Math.atan2(xy[1], xy[0]);
      if (ang < 0) ang += Math.PI * 2;
      const idx = Math.floor((ang / (Math.PI * 2)) * SECTORS) % SECTORS;
      setter((prev) => {
        if (r <= prev[idx]) return prev;
        const next = prev.slice();
        next[idx] = Math.min(1.25, r);
        return next;
      });
    };
    record(leftStick, setLSectors);
    record(rightStick, setRSectors);
  }, [testCircularity, leftStick, rightStick]);

  const lAvgError = useMemo(() => computeAvgError(lSectors), [lSectors]);
  const rAvgError = useMemo(() => computeAvgError(rSectors), [rSectors]);

  const resetCircularity = () => {
    setLSectors(Array(SECTORS).fill(0));
    setRSectors(Array(SECTORS).fill(0));
  };

  return (
    <div className="os-card flex h-full w-full flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
      {/* Top Bar: Output Toggle + Status + Compact Polling Rate Pill */}
      <div className="flex w-full min-h-[42px] items-center justify-between gap-3">
        <div className="flex items-center gap-2.5 flex-wrap">
          <span className="text-xs font-medium text-zinc-400">Output</span>
          <div className="flex rounded-lg border border-white/10 bg-[#14171C] p-0.5">
            {(
              [
                ['mapping', 'Mapping'],
                ['original', 'Original'],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => handleModeSwitch(id)}
                className={`rounded-md px-3.5 py-1 text-xs font-medium transition ${
                  mode === id
                    ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.45)]'
                    : 'text-zinc-400 hover:text-zinc-200'
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          {mode === 'original' && isGpa6 ? (
            <span className="flex items-center gap-1.5 rounded-full border border-amber-400/25 bg-amber-500/10 px-2.5 py-1 text-[10px] font-medium text-amber-300">
              <AlertTriangle className="h-3 w-3 shrink-0" />
              USB-C recommended on 7.2.x wireless
            </span>
          ) : (
            <span
              className={`rounded-full px-2.5 py-1 text-[10px] font-medium ${
                mode === 'mapping'
                  ? mappedOutput
                    ? 'bg-emerald-500/15 text-emerald-300'
                    : 'bg-white/6 text-zinc-400'
                  : streamActive
                    ? 'bg-[#1E90FF]/18 text-[#7FC4FF]'
                    : 'bg-white/6 text-zinc-400'
              }`}
            >
              {mode === 'mapping'
                ? mappedOutput
                  ? `XInput Player ${mappedOutput.slot + 1}`
                  : 'No XInput device'
                : streamActive
                  ? 'Raw 0xEF active'
                  : 'Waiting for 0xEF'}
            </span>
          )}
        </div>

        {/* Compact Polling Rate Pill */}
        <div className="flex items-center gap-2 rounded-xl border border-white/10 bg-[#14171C] px-3 py-1.5 shrink-0">
          <span className="text-[11px] font-medium text-zinc-400">Polling rate</span>
          <span className="rounded bg-white/6 px-1.5 py-0.5 text-[9px] text-zinc-400">
            {mode === 'original' ? 'Raw 0xEF' : 'XInput'}
          </span>
          <span className="font-mono text-xs font-semibold text-white">{activeHz}Hz</span>
        </div>
      </div>

      {/* Center Unified Controller Stage (with live stick & circularity overlays) */}
      <div
        className="relative flex w-full flex-1 items-center justify-center min-h-0 p-4 xl:p-6 overflow-visible"
        style={{ containerType: 'size' }}
      >
        <div
          className="relative select-none"
          style={{
            width: 'min(94cqw, calc(94cqh * 1.6), 900px)',
            height: 'min(94cqh, calc(94cqw / 1.6), 562.5px)',
          }}
        >
          {/* Real Controller PNG + Face Button & Thumbstick Test SVG */}
          <div
            className="pointer-events-none absolute inset-0"
            style={{ transform: 'translate(1.65%, -3.36%) scale(1.018)' }}
          >
            <img
              src={vaderFront}
              alt="Flydigi Vader 5 Pro"
              draggable={false}
              className="h-full w-full object-contain"
            />
            <svg viewBox="0 0 2000 1250" className="absolute inset-0 h-full w-full">
              <defs>
                <clipPath id="liveLeftStickClip">
                  <circle cx={STICK_COORDS.left.cx} cy={STICK_COORDS.left.cy} r={114} />
                </clipPath>
                <clipPath id="liveRightStickClip">
                  <circle cx={STICK_COORDS.right.cx} cy={STICK_COORDS.right.cy} r={114} />
                </clipPath>
              </defs>

              {FACE_BUTTONS.map((btn) => {
                const down = activeButtons.has(btn.key);
                if (btn.kind === 'pill') {
                  const w = btn.w ?? 68;
                  const h = btn.h ?? 40;
                  return (
                    <rect
                      key={btn.key}
                      x={btn.cx - w / 2}
                      y={btn.cy - h / 2}
                      width={w}
                      height={h}
                      rx={h / 2}
                      transform={`rotate(${btn.rot ?? 0} ${btn.cx} ${btn.cy})`}
                      fill={down ? 'rgba(30,144,255,0.65)' : 'rgba(255,255,255,0.02)'}
                      stroke={down ? '#60C5FF' : 'rgba(255,255,255,0.18)'}
                      strokeWidth={down ? 6 : 2.5}
                    />
                  );
                }
                return (
                  <g key={btn.key}>
                    <circle
                      cx={btn.cx}
                      cy={btn.cy}
                      r={btn.r ?? 40}
                      fill={down ? 'rgba(30,144,255,0.62)' : 'rgba(255,255,255,0)'}
                      stroke={down ? '#60C5FF' : 'rgba(255,255,255,0.18)'}
                      strokeWidth={down ? 6 : 2.5}
                    />
                    {btn.label && (
                      <text
                        x={btn.cx}
                        y={btn.cy + 10}
                        textAnchor="middle"
                        fontSize="30"
                        fontWeight="700"
                        fill={down ? '#FFFFFF' : 'rgba(255,255,255,0.45)'}
                      >
                        {btn.label}
                      </text>
                    )}
                  </g>
                );
              })}

              {/* Left & Right Stick Test Overlays */}
              <StickOverlayTest
                clipId="liveLeftStickClip"
                cx={STICK_COORDS.left.cx}
                cy={STICK_COORDS.left.cy}
                r={STICK_COORDS.left.r}
                xy={leftStick}
                pressed={activeButtons.has('l3')}
                zoom={zoom}
                testCircularity={testCircularity}
                sectors={lSectors}
              />
              <StickOverlayTest
                clipId="liveRightStickClip"
                cx={STICK_COORDS.right.cx}
                cy={STICK_COORDS.right.cy}
                r={STICK_COORDS.right.r}
                xy={rightStick}
                pressed={activeButtons.has('r3')}
                zoom={zoom}
                testCircularity={testCircularity}
                sectors={rSectors}
              />
            </svg>
          </div>

          {/* Compact LT / RT numeric pills flanking triggers */}
          <div
            className="pointer-events-none absolute flex w-[76px] items-center justify-between rounded-md border border-white/10 bg-[#14171C]/90 px-2 py-0.5 font-mono text-[10px]"
            style={{ right: '75.5%', top: '3.2%' }}
          >
            <span className="text-zinc-400">LT</span>
            <span className="font-semibold text-white">{Math.round(ltVal * 255)}</span>
          </div>
          <div
            className="pointer-events-none absolute flex w-[76px] items-center justify-between rounded-md border border-white/10 bg-[#14171C]/90 px-2 py-0.5 font-mono text-[10px]"
            style={{ left: '75.8%', top: '3.2%' }}
          >
            <span className="text-zinc-400">RT</span>
            <span className="font-semibold text-white">{Math.round(rtVal * 255)}</span>
          </div>

          {/* Flanking LS / RS coordinate pills */}
          <div
            className="pointer-events-none absolute flex flex-col items-end gap-1"
            style={{ right: '79%', top: '36%' }}
          >
            <div className="flex items-center gap-1.5 whitespace-nowrap rounded-lg border border-white/10 bg-[#14171C]/90 px-2.5 py-1 font-mono text-[10px] text-zinc-200">
              <span className="font-sans text-[9px] font-semibold uppercase tracking-wider text-zinc-400">
                LS
              </span>
              <span className="tabular-nums">
                {leftStick[0].toFixed(5)},{leftStick[1].toFixed(5)}
              </span>
            </div>
            {testCircularity && lAvgError !== null && (
              <span className="rounded-md border border-[#1E90FF]/40 bg-[#12151A]/90 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#7FC4FF]">
                {lAvgError.toFixed(1)}% err
              </span>
            )}
          </div>
          <div
            className="pointer-events-none absolute flex flex-col items-start gap-1"
            style={{ left: '80%', top: '50%' }}
          >
            <div className="flex items-center gap-1.5 whitespace-nowrap rounded-lg border border-white/10 bg-[#14171C]/90 px-2.5 py-1 font-mono text-[10px] text-zinc-200">
              <span className="font-sans text-[9px] font-semibold uppercase tracking-wider text-zinc-400">
                RS
              </span>
              <span className="tabular-nums">
                {rightStick[0].toFixed(5)},{rightStick[1].toFixed(5)}
              </span>
            </div>
            {testCircularity && rAvgError !== null && (
              <span className="rounded-md border border-[#1E90FF]/40 bg-[#12151A]/90 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#7FC4FF]">
                {rAvgError.toFixed(1)}% err
              </span>
            )}
          </div>

          {/* Borderless Sculpted Shoulder & Rear Overlay Buttons */}
          {HIDDEN_OVERLAYS.map((ov) => {
            const isLt = ov.key === 'lt';
            const isRt = ov.key === 'rt';
            const analog = isLt ? ltVal : isRt ? rtVal : undefined;
            const pressed = isLt
              ? ltVal > 0.08
              : isRt
                ? rtVal > 0.08
                : activeButtons.has(ov.key);
            return (
              <SculptedOverlayBtn
                key={ov.key}
                src={ov.src}
                label={ov.key.toUpperCase()}
                left={ov.left}
                top={ov.top}
                width={ov.width}
                height={ov.height}
                pressed={pressed}
                analog={analog}
              />
            );
          })}
        </div>
      </div>

      {/* Optional compact IMU readout when inspecting Raw 0xEF */}
      {mode === 'original' && (
        <div className="mb-2 grid w-full max-w-[540px] grid-cols-6 gap-2 rounded-lg border border-white/6 bg-[#14171C] px-3 py-1.5 text-center font-mono text-[10px] text-zinc-300">
          <div>GX {(liveInput?.gyro[0] ?? 0).toFixed(1)}</div>
          <div>GY {(liveInput?.gyro[1] ?? 0).toFixed(1)}</div>
          <div>GZ {(liveInput?.gyro[2] ?? 0).toFixed(1)}</div>
          <div>AX {(liveInput?.accel[0] ?? 0).toFixed(2)}</div>
          <div>AY {(liveInput?.accel[1] ?? 0).toFixed(2)}</div>
          <div>AZ {(liveInput?.accel[2] ?? 0).toFixed(2)}</div>
        </div>
      )}

      {/* Bottom Controls Bar: Grip Vibration | Shared Stick Zoom | Circularity */}
      <div className="flex w-full items-center justify-between gap-4 border-t border-white/6 pt-3">
        <div className="flex items-center gap-2.5">
          <span className="text-xs font-medium text-zinc-300">Grip vibration test</span>
          <button
            onClick={() => setGripVibOn((v) => !v)}
            className={`h-5 w-10 rounded-full p-0.5 transition ${
              gripVibOn ? 'bg-[#1E90FF] shadow-[0_0_12px_rgba(30,144,255,0.5)]' : 'bg-white/15'
            }`}
          >
            <div
              className={`h-4 w-4 rounded-full bg-white transition-transform ${
                gripVibOn ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
        </div>

        <div className="flex items-center gap-2">
          <span className="text-xs text-zinc-400">Zoom</span>
          <button
            onClick={() => setZoom((z) => Math.max(1, z - 1))}
            className="flex h-5 w-5 items-center justify-center rounded border border-white/10 bg-white/5 text-zinc-300 hover:bg-white/10"
          >
            <Minus className="h-3 w-3" />
          </button>
          <input
            type="range"
            min={1}
            max={10}
            step={1}
            value={zoom}
            onChange={(e) => setZoom(Number(e.target.value))}
            className="h-1 w-28"
          />
          <button
            onClick={() => setZoom((z) => Math.min(10, z + 1))}
            className="flex h-5 w-5 items-center justify-center rounded border border-white/10 bg-white/5 text-zinc-300 hover:bg-white/10"
          >
            <Plus className="h-3 w-3" />
          </button>
          <span className="w-7 text-right font-mono text-xs text-zinc-300">{zoom}x</span>
        </div>

        <div className="flex items-center gap-2.5">
          {testCircularity && (
            <button
              onClick={resetCircularity}
              className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px]"
            >
              <RotateCcw className="h-3 w-3" /> Reset
            </button>
          )}
          <span className="text-xs font-medium text-zinc-300">Test circularity</span>
          <button
            onClick={() => {
              setTestCircularity((v) => {
                if (!v) resetCircularity();
                return !v;
              });
            }}
            className={`h-5 w-10 rounded-full p-0.5 transition ${
              testCircularity ? 'bg-[#1E90FF]' : 'bg-white/15'
            }`}
          >
            <div
              className={`h-4 w-4 rounded-full bg-white transition-transform ${
                testCircularity ? 'translate-x-5' : 'translate-x-0'
              }`}
            />
          </button>
        </div>
      </div>
    </div>
  );
};
