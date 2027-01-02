import React, { useEffect, useMemo, useRef, useState } from 'react';
import { Lightbulb } from 'lucide-react';
import { api } from '../api';
import vaderFront from '../assets/vader5pro-front.png';
import ledBarMask from '../assets/led-bar-mask.png';
import ledBarHighlight from '../assets/led-bar-highlight.png';
import type { FlowDirection, LightingDto, LightingEffect, ProfileDto } from '../types';

interface Props {
  profile: ProfileDto;
  onChange: (next: ProfileDto) => void;
}

const EFFECTS: { id: LightingEffect; label: string; colorSlots: number; hasDir?: boolean }[] = [
  { id: 'steady', label: 'Steady', colorSlots: 1 },
  { id: 'breathing', label: 'Breathing', colorSlots: 4 },
  { id: 'strobe', label: 'Strobe', colorSlots: 2 },
  { id: 'gradient', label: 'Color cycle', colorSlots: 4 },
  { id: 'rainbowFade', label: 'Rainbow fade', colorSlots: 0 },
  { id: 'flow', label: 'Rainbow flow', colorSlots: 0, hasDir: true },
  { id: 'comet', label: 'Comet', colorSlots: 1, hasDir: true },
  { id: 'scanner', label: 'Scanner', colorSlots: 1 },
  { id: 'fire', label: 'Fire', colorSlots: 0 },
  { id: 'off', label: 'Off', colorSlots: 0 },
];

const BLACK_ROW = Array<string>(10).fill('#000000');

function parseHex(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  if (clean.length !== 6) return [30, 144, 255];
  const r = parseInt(clean.slice(0, 2), 16);
  const g = parseInt(clean.slice(2, 4), 16);
  const b = parseInt(clean.slice(4, 6), 16);
  return [
    Number.isFinite(r) ? r : 0,
    Number.isFinite(g) ? g : 0,
    Number.isFinite(b) ? b : 0,
  ];
}

function lerpHex(a: string, b: string, t: number): string {
  const [ar, ag, ab] = parseHex(a);
  const [br, bg, bb] = parseHex(b);
  const r = Math.round(ar + (br - ar) * t);
  const g = Math.round(ag + (bg - ag) * t);
  const bl = Math.round(ab + (bb - ab) * t);
  return `#${r.toString(16).padStart(2, '0')}${g.toString(16).padStart(2, '0')}${bl.toString(16).padStart(2, '0')}`;
}

function normalizeRow(row: string[] | undefined): string[] {
  const out = new Array<string>(10);
  for (let i = 0; i < 10; i++) {
    out[i] = row?.[i] ?? row?.[0] ?? '#1E90FF';
  }
  return out;
}

export const LightingView: React.FC<Props> = ({ profile, onChange }) => {
  const l = profile.lighting;
  const meta = EFFECTS.find((e) => e.id === l.effect) ?? EFFECTS[0];

  const frames = useMemo(() => {
    if (l.effect === 'off') return [BLACK_ROW];
    if (l.effect === 'steady') {
      const solid = l.colors[0] ?? '#1E90FF';
      return [Array<string>(10).fill(solid)];
    }
    if (l.previewFrames.length > 0) return l.previewFrames.map(normalizeRow);
    const fallback = l.colors[0] ?? '#1E90FF';
    return [Array<string>(10).fill(fallback)];
  }, [l.effect, l.colors, l.previewFrames]);

  const [displayRow, setDisplayRow] = useState<string[]>(() => frames[0] ?? BLACK_ROW);
  const rafRef = useRef<number | null>(null);
  const reqIdRef = useRef(0);

  useEffect(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }

    if (l.effect === 'off') {
      setDisplayRow(BLACK_ROW);
      return;
    }

    // Rock-solid static color for Steady or single-frame patterns (zero flashing!)
    if (l.effect === 'steady' || frames.length <= 1) {
      setDisplayRow(frames[0] ?? BLACK_ROW);
      return;
    }

    const baseMs = Math.max(65, 320 - l.speedLevel * 22);
    const msPerFrame =
      l.effect === 'breathing' || l.effect === 'gradient' ? baseMs * 2.8 : baseMs;
    const isStrobe = l.effect === 'strobe';
    const count = frames.length;
    let start: number | null = null;

    const tick = (now: number) => {
      if (start === null) start = now;
      const elapsed = Math.max(0, now - start);
      const pos = (elapsed / msPerFrame) % count;
      const rawIdx = Math.floor(pos);
      const idx = ((rawIdx % count) + count) % count;
      const rowA = frames[idx] ?? BLACK_ROW;
      if (isStrobe) {
        setDisplayRow(rowA);
      } else {
        const nextIdx = (idx + 1) % count;
        const frac = Math.max(0, Math.min(1, pos - rawIdx));
        const rowB = frames[nextIdx] ?? BLACK_ROW;
        const blended = new Array<string>(10);
        for (let i = 0; i < 10; i++) {
          blended[i] = lerpHex(rowA[i], rowB[i], frac);
        }
        setDisplayRow(blended);
      }
      rafRef.current = requestAnimationFrame(tick);
    };

    rafRef.current = requestAnimationFrame(tick);
    return () => {
      if (rafRef.current !== null) {
        cancelAnimationFrame(rafRef.current);
        rafRef.current = null;
      }
    };
  }, [frames, l.effect, l.speedLevel]);

  const updateLighting = async (patch: Partial<LightingDto>) => {
    const reqId = ++reqIdRef.current;
    const next: LightingDto = { ...l, ...patch };
    onChange({ ...profile, lighting: next });
    try {
      const previewFrames = await api.previewLighting(
        next.effect,
        next.colors,
        next.direction,
        next.speedLevel,
        next.brightness
      );
      if (reqId !== reqIdRef.current) return;
      onChange({ ...profile, lighting: { ...next, previewFrames } });
    } catch {
      // keep optimistic update
    }
  };

  const isOff = l.effect === 'off' || l.brightness <= 0;
  const brightRatio = Math.max(0, Math.min(1, l.brightness / 100));
  const litOpacity = isOff ? 0 : Math.max(0.1, brightRatio);
  const outerGlowOpacity = isOff ? 0 : Math.min(0.85, brightRatio * 0.78);
  const tightGlowOpacity = isOff ? 0 : Math.min(0.95, brightRatio * 0.9);
  const speedEnabled = l.effect !== 'off' && l.effect !== 'steady';

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Hero Controller with Live 10-LED Bottom Strip */}
      <div className="os-card flex flex-1 flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
        <div className="flex w-full min-h-[42px] items-center justify-between">
          <div>
            <div className="flex items-center gap-2">
              <h2 className="text-base font-semibold text-white">RGB Lighting</h2>
              {l.effect === 'factory' && (
                <span className="rounded bg-white/10 px-2 py-0.5 text-[10px] font-medium text-zinc-300">
                  Factory animation
                </span>
              )}
            </div>
            <p className="text-xs text-zinc-400">
              Live preview on the controller&apos;s 10-LED bottom light strip
            </p>
          </div>
          <div className="flex items-center gap-2 rounded-lg border border-white/10 bg-white/4 px-2.5 py-1 text-xs font-medium text-zinc-200">
            <Lightbulb className={`h-3.5 w-3.5 ${isOff ? 'text-zinc-500' : 'text-[#1E90FF]'}`} />
            <span>{isOff ? 'Off' : `${l.brightness}%`}</span>
          </div>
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
            {/* Base Controller Photo */}
            <img
              src={vaderFront}
              alt="Flydigi Vader 5 Pro"
              draggable={false}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain"
              style={{ transform: 'translate(1.65%, -3.36%) scale(1.018)' }}
            />

            {/* 4-Layer Pixel-Accurate LED Bar Overlay */}
            <svg
              viewBox="0 0 2000 1250"
              className="pointer-events-none absolute inset-0 h-full w-full overflow-visible"
              style={{ transform: 'translate(1.65%, -3.36%) scale(1.018)' }}
            >
              <defs>
                <mask
                  id="ledBarMask"
                  maskUnits="userSpaceOnUse"
                  x="0"
                  y="0"
                  width="2000"
                  height="1250"
                >
                  <image href={ledBarMask} x="0" y="0" width="2000" height="1250" />
                </mask>
                <linearGradient
                  id="ledStripGrad"
                  gradientUnits="userSpaceOnUse"
                  x1="595"
                  y1="0"
                  x2="1405"
                  y2="0"
                >
                  {displayRow.map((hex, i) => (
                    <stop key={i} offset={`${(i / 9) * 100}%`} stopColor={hex} />
                  ))}
                </linearGradient>
                <filter id="ledOuterGlow" x="-20%" y="-40%" width="140%" height="200%">
                  <feGaussianBlur stdDeviation="16" />
                </filter>
                <filter id="ledTightGlow" x="-10%" y="-20%" width="120%" height="160%">
                  <feGaussianBlur stdDeviation="5.5" />
                </filter>
              </defs>

              {/* Layer 1: Dark matte diffuser base (neutralizes baked-in blue completely) */}
              <rect
                x="550"
                y="840"
                width="900"
                height="220"
                fill="#171A1F"
                mask="url(#ledBarMask)"
              />

              {/* Layer 2: Soft outer ambient bloom + tight halo */}
              {!isOff && (
                <>
                  <rect
                    x="550"
                    y="840"
                    width="900"
                    height="220"
                    fill="url(#ledStripGrad)"
                    mask="url(#ledBarMask)"
                    opacity={outerGlowOpacity}
                    filter="url(#ledOuterGlow)"
                    style={{ mixBlendMode: 'screen' }}
                  />
                  <rect
                    x="550"
                    y="840"
                    width="900"
                    height="220"
                    fill="url(#ledStripGrad)"
                    mask="url(#ledBarMask)"
                    opacity={tightGlowOpacity}
                    filter="url(#ledTightGlow)"
                    style={{ mixBlendMode: 'screen' }}
                  />
                </>
              )}

              {/* Layer 3: Main 10-LED gradient fill clipped tightly to arch mask */}
              {!isOff && (
                <rect
                  x="550"
                  y="840"
                  width="900"
                  height="220"
                  fill="url(#ledStripGrad)"
                  mask="url(#ledBarMask)"
                  opacity={litOpacity}
                />
              )}

              {/* Layer 4: Specular glossy diffuser sheen */}
              <image
                href={ledBarHighlight}
                x="0"
                y="0"
                width="2000"
                height="1250"
                opacity={isOff ? 0.14 : Math.max(0.25, brightRatio * 0.85)}
                style={{ mixBlendMode: 'screen' }}
              />
            </svg>
          </div>
        </div>

        <div className="flex h-5 w-full items-center justify-between text-[11px] text-zinc-400">
          <div className="flex items-center gap-2">
            <span className="font-medium text-zinc-200">
              {l.effect === 'factory' ? 'Factory animation' : meta.label}
            </span>
            <div className="flex items-center gap-1">
              {displayRow.map((hex, i) => {
                const lit = !isOff && hex.toUpperCase() !== '#000000';
                return (
                  <span
                    key={i}
                    className="h-2 w-2 rounded-full"
                    style={{
                      backgroundColor: lit ? hex : '#262B33',
                      opacity: lit ? Math.max(0.25, brightRatio) : 0.65,
                      boxShadow: lit ? `0 0 6px ${hex}` : 'none',
                    }}
                  />
                );
              })}
            </div>
          </div>
          <span>10 addressable LEDs · Brightness {l.brightness}%</span>
        </div>
      </div>

      {/* Right: Inspector Panel */}
      <div className="os-card flex w-[360px] shrink-0 flex-col gap-3.5 overflow-y-auto rounded-2xl p-4">
        {/* Effect Picker */}
        <div className="flex flex-col gap-2">
          <div className="text-xs font-semibold text-zinc-300">Effect</div>
          <div className="grid grid-cols-2 gap-1.5">
            {EFFECTS.map((ef) => (
              <button
                key={ef.id}
                onClick={() => updateLighting({ effect: ef.id })}
                className={`rounded-xl py-2 text-xs font-medium transition ${
                  l.effect === ef.id
                    ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.45)]'
                    : 'os-btn-ghost'
                }`}
              >
                {ef.label}
              </button>
            ))}
          </div>
        </div>

        {/* Parameters */}
        <div className="flex flex-col gap-3 rounded-xl border border-white/8 bg-white/3 p-3.5">
          <div className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Brightness</span>
              <span className="font-semibold text-white">{l.brightness}%</span>
            </div>
            <input
              type="range"
              min={0}
              max={100}
              value={l.brightness}
              onChange={(e) => updateLighting({ brightness: Number(e.target.value) })}
            />
          </div>

          <div className={`flex flex-col gap-1 ${speedEnabled ? '' : 'opacity-45 pointer-events-none'}`}>
            <div className="flex justify-between text-xs text-zinc-400">
              <span>Animation Speed</span>
              <span className="font-semibold text-white">Level {l.speedLevel}</span>
            </div>
            <input
              type="range"
              min={1}
              max={12}
              value={l.speedLevel}
              onChange={(e) => updateLighting({ speedLevel: Number(e.target.value) })}
            />
          </div>

          {meta.hasDir && (
            <div className="flex items-center justify-between pt-0.5">
              <span className="text-xs text-zinc-400">Flow Direction</span>
              <div className="flex gap-1.5">
                {(['left', 'right'] as FlowDirection[]).map((dir) => (
                  <button
                    key={dir}
                    onClick={() => updateLighting({ direction: dir })}
                    className={`rounded-lg px-3 py-1 text-xs capitalize ${
                      l.direction === dir ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    {dir}
                  </button>
                ))}
              </div>
            </div>
          )}

          <div className="flex items-center justify-between border-t border-white/8 pt-2.5">
            <span className="text-xs text-zinc-300">Sync with vibration</span>
            <button
              onClick={() => updateLighting({ gripSync: !l.gripSync })}
              className={`h-5 w-10 rounded-full p-0.5 transition ${
                l.gripSync ? 'bg-[#1E90FF]' : 'bg-white/15'
              }`}
            >
              <div
                className={`h-4 w-4 rounded-full bg-white transition-transform ${
                  l.gripSync ? 'translate-x-5' : 'translate-x-0'
                }`}
              />
            </button>
          </div>
        </div>

        {/* Palette Colors */}
        <div className="flex flex-col gap-2.5 rounded-xl border border-white/8 bg-white/3 p-3.5">
          <div className="text-xs font-semibold text-zinc-300">Palette Colors</div>
          {meta.colorSlots === 0 ? (
            <p className="text-xs text-zinc-400">
              This effect uses a built-in color palette.
            </p>
          ) : (
            <div className="flex flex-col gap-2">
              {Array.from({ length: meta.colorSlots }, (_, idx) => {
                const val = l.colors[idx] ?? '#1E90FF';
                return (
                  <div
                    key={idx}
                    className="flex items-center justify-between rounded-lg border border-white/8 bg-[#16191D]/80 px-3 py-1.5"
                  >
                    <span className="text-xs text-zinc-300">Color {idx + 1}</span>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-[11px] text-zinc-400">
                        {val.toUpperCase()}
                      </span>
                      <input
                        type="color"
                        value={val}
                        onChange={(e) => {
                          const colors = [...l.colors];
                          while (colors.length <= idx) colors.push('#1E90FF');
                          colors[idx] = e.target.value.toUpperCase();
                          updateLighting({ colors });
                        }}
                        className="h-6 w-9 cursor-pointer rounded border border-white/15 bg-transparent"
                      />
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
