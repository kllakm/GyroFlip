import React, { useEffect, useState } from 'react';
import { Lightbulb } from 'lucide-react';
import { api } from '../api';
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

export const LightingView: React.FC<Props> = ({ profile, onChange }) => {
  const l = profile.lighting;
  const [frameIdx, setFrameIdx] = useState(0);

  const meta = EFFECTS.find((e) => e.id === l.effect) ?? EFFECTS[0];
  const frames = l.previewFrames.length > 0 ? l.previewFrames : [Array(10).fill('#1E90FF')];

  useEffect(() => {
    const ms = Math.max(55, 280 - l.speedLevel * 18);
    const id = window.setInterval(() => {
      setFrameIdx((prev) => (prev + 1) % Math.max(1, frames.length));
    }, ms);
    return () => window.clearInterval(id);
  }, [frames.length, l.speedLevel]);

  const updateLighting = async (patch: Partial<LightingDto>) => {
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
      onChange({ ...profile, lighting: { ...next, previewFrames } });
    } catch {
      // keep optimistic update
    }
  };

  const activeRow = frames[frameIdx % frames.length] ?? Array(10).fill('#1E90FF');

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto pr-1">
      {/* Live 10-LED Preview Strip */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Lightbulb className="h-4 w-4 text-[#1E90FF]" />
            <h2 className="text-base font-semibold text-white">RGB Lighting Strip</h2>
            {l.effect === 'factory' && (
              <span className="rounded bg-white/10 px-2 py-0.5 text-[10px] text-zinc-300">
                Factory animation
              </span>
            )}
          </div>
          <span className="text-xs text-zinc-400">Brightness: {l.brightness}%</span>
        </div>

        <div className="flex items-center justify-between gap-2 rounded-xl border border-white/8 bg-[#121417] px-5 py-5">
          {activeRow.slice(0, 10).map((hex, i) => {
            const opacity = Math.max(0.15, l.brightness / 100);
            const lit = l.effect !== 'off' && hex.toUpperCase() !== '#000000';
            return (
              <div
                key={i}
                className="h-5 flex-1 rounded-full transition-colors duration-100"
                style={{
                  backgroundColor: lit ? hex : '#1E2228',
                  opacity: lit ? opacity : 0.45,
                  boxShadow: lit ? `0 0 18px ${hex}` : 'none',
                }}
              />
            );
          })}
        </div>
      </div>

      {/* Effect Picker */}
      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="text-xs font-semibold text-zinc-300">Effect</div>
        <div className="grid grid-cols-5 gap-2">
          {EFFECTS.map((ef) => (
            <button
              key={ef.id}
              onClick={() => updateLighting({ effect: ef.id })}
              className={`rounded-xl py-2.5 text-xs font-medium transition ${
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
      <div className="grid grid-cols-2 gap-4">
        <div className="os-card flex flex-col gap-4 rounded-2xl p-4">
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

          <div className="flex flex-col gap-1">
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
            <div className="flex items-center justify-between">
              <span className="text-xs text-zinc-400">Flow Direction</span>
              <div className="flex gap-1.5">
                {(['left', 'right'] as FlowDirection[]).map((dir) => (
                  <button
                    key={dir}
                    onClick={() => updateLighting({ direction: dir })}
                    className={`rounded-lg px-3 py-1.5 text-xs capitalize ${
                      l.direction === dir ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    {dir}
                  </button>
                ))}
              </div>
            </div>
          )}

          <div className="flex items-center justify-between border-t border-white/8 pt-3">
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

        <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
          <div className="text-xs font-semibold text-zinc-300">Palette Colors</div>
          {meta.colorSlots === 0 ? (
            <p className="text-xs text-zinc-400">
              This effect uses a built-in color palette.
            </p>
          ) : (
            <div className="flex flex-col gap-2.5">
              {Array.from({ length: meta.colorSlots }, (_, idx) => {
                const val = l.colors[idx] ?? '#1E90FF';
                return (
                  <div key={idx} className="flex items-center justify-between rounded-xl border border-white/8 bg-white/3 px-3 py-2">
                    <span className="text-xs text-zinc-300">Color {idx + 1}</span>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs text-zinc-400">{val.toUpperCase()}</span>
                      <input
                        type="color"
                        value={val}
                        onChange={(e) => {
                          const colors = [...l.colors];
                          while (colors.length <= idx) colors.push('#1E90FF');
                          colors[idx] = e.target.value.toUpperCase();
                          updateLighting({ colors });
                        }}
                        className="h-7 w-10 cursor-pointer rounded border border-white/15 bg-transparent"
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
