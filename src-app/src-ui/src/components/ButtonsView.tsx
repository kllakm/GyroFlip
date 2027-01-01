import React, { useState } from 'react';
import { Keyboard, Mouse, RotateCcw, Sparkles, Zap } from 'lucide-react';
import vaderFront from '../assets/vader5pro-front.png';
import vaderMapping from '../assets/vader5pro-mapping.png';
import { BTN_OVERLAYS, REMAP_ICONS } from '../assets/btn-overlays/manifest';
import {
  type ButtonBinding,
  type ControllerKey,
  type HostAction,
  KEY_LABELS,
  type MouseBtn,
  type ProfileDto,
  REMAP_TARGETS,
  type ScrollDir,
  WINDOWS_VK_KEYS,
} from '../types';

interface Props {
  profile: ProfileDto;
  onChange: (next: ProfileDto) => void;
  onJumpToMacros: (trigger: ControllerKey) => void;
}

function bindingSummary(key: ControllerKey, b: ButtonBinding | undefined, host?: HostAction): string {
  if (!b) return KEY_LABELS[key];
  let base = KEY_LABELS[key];
  if (b.action.kind === 'remap') base = KEY_LABELS[b.action.value];
  else if (b.action.kind === 'macro') base = 'Macro';
  else if (b.action.kind === 'keyboardMouse') {
    if (!host) base = 'PC KM';
    else if (host.kind === 'key') base = host.label;
    else if (host.kind === 'mouseButton') base = `M:${host.button}`;
    else base = `Scr:${host.direction}`;
  }
  return b.turbo ? `${base} · T${b.turbo.frequency}` : base;
}

function isCustom(b: ButtonBinding | undefined): boolean {
  if (!b) return false;
  return b.action.kind !== 'standard' || b.turbo !== null;
}

export const ButtonsView: React.FC<Props> = ({ profile, onChange, onJumpToMacros }) => {
  const [selected, setSelected] = useState<ControllerKey>('m1');
  const [hovered, setHovered] = useState<ControllerKey | null>(null);
  const [capturingKey, setCapturingKey] = useState(false);

  const binding: ButtonBinding = profile.bindings[selected] ?? {
    action: { kind: 'standard' },
    turbo: null,
  };
  const hostAction = profile.hostMappings.buttons[selected];
  const linkedMacro = profile.macros.find((m) => m.trigger === selected);

  const updateBinding = (nextBinding: ButtonBinding, nextHost?: HostAction | null) => {
    const nextButtons = { ...profile.hostMappings.buttons };
    if (nextHost === null) {
      delete nextButtons[selected];
    } else if (nextHost !== undefined) {
      nextButtons[selected] = nextHost;
    } else if (nextBinding.action.kind !== 'keyboardMouse') {
      delete nextButtons[selected];
    }
    onChange({
      ...profile,
      bindings: { ...profile.bindings, [selected]: nextBinding },
      hostMappings: { ...profile.hostMappings, buttons: nextButtons },
    });
  };

  const handleKeyCapture = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (!capturingKey) return;
    e.preventDefault();
    e.stopPropagation();
    const vk = e.keyCode || e.which;
    if (!vk) return;
    const known = WINDOWS_VK_KEYS.find((k) => k.vk === vk);
    const label = known ? known.label : e.key.length === 1 ? e.key.toUpperCase() : e.key;
    updateBinding({ action: { kind: 'keyboardMouse' }, turbo: null }, { kind: 'key', vk, label });
    setCapturingKey(false);
  };

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Single-View Layered Controller Diagram */}
      <div className="os-card flex flex-1 flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
        <div className="flex w-full min-h-[42px] items-center justify-between">
          <div>
            <h2 className="text-base font-semibold text-white">Button Mapping</h2>
            <p className="text-xs text-zinc-400">Click a button on the controller diagram to configure it</p>
          </div>
          <div className="flex items-center gap-1.5">
            {(['select', 'start'] as ControllerKey[]).map((k) => {
              const active = selected === k;
              const custom = isCustom(profile.bindings[k]);
              return (
                <button
                  key={k}
                  onClick={() => {
                    setSelected(k);
                    setCapturingKey(false);
                  }}
                  className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                    active
                      ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.55)]'
                      : custom
                        ? 'border border-[#1E90FF]/50 bg-[#1E90FF]/15 text-[#7FC4FF]'
                        : 'os-btn-ghost'
                  }`}
                >
                  {KEY_LABELS[k]}
                </button>
              );
            })}
          </div>
        </div>

        <div
          className="relative flex w-full flex-1 items-center justify-center min-h-0 p-4 xl:p-7"
          style={{ containerType: 'size' }}
        >
          <div
            className="relative select-none"
            style={{
              width: 'min(94cqw, calc(94cqh * 1.6))',
              height: 'min(94cqh, calc(94cqw / 1.6))',
            }}
          >
            <img
              src={vaderFront}
              alt="Flydigi Vader 5 Pro"
              draggable={false}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain"
              style={{ transform: 'translate(1.65%, -3.36%) scale(1.018)' }}
            />
            <img
              src={vaderMapping}
              alt="Button Mapping Overlay"
              draggable={false}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain opacity-95"
            />
            {BTN_OVERLAYS.map((ov) => {
              const isSelected = selected === ov.key;
              const isHovered = hovered === ov.key;
              const custom = isCustom(profile.bindings[ov.key]);
              const summary = bindingSummary(
                ov.key,
                profile.bindings[ov.key],
                profile.hostMappings.buttons[ov.key]
              );
              const overlayOpacity = isSelected ? 1 : isHovered ? 0.65 : custom ? 0.35 : 0;
              return (
                <button
                  key={ov.key}
                  type="button"
                  title={`${KEY_LABELS[ov.key]} → ${summary}`}
                  onMouseEnter={() => setHovered(ov.key)}
                  onMouseLeave={() => setHovered((cur) => (cur === ov.key ? null : cur))}
                  onClick={() => {
                    setSelected(ov.key);
                    setCapturingKey(false);
                  }}
                  style={{
                    left: `${ov.left}%`,
                    top: `${ov.top}%`,
                    width: `${ov.width}%`,
                    height: `${ov.height}%`,
                  }}
                  className="absolute cursor-pointer border-0 bg-transparent p-0 focus:outline-none"
                >
                  <img
                    src={ov.src}
                    alt=""
                    draggable={false}
                    className="pointer-events-none h-full w-full object-fill transition-opacity duration-150"
                    style={{
                      opacity: overlayOpacity,
                      filter: isSelected
                        ? 'drop-shadow(0 0 10px rgba(30, 144, 255, 0.9))'
                        : isHovered
                          ? 'drop-shadow(0 0 6px rgba(30, 144, 255, 0.55))'
                          : 'none',
                    }}
                  />
                  {custom && (
                    <span className="pointer-events-none absolute -right-1 -top-1 h-2.5 w-2.5 rounded-full border border-[#121417] bg-[#1E90FF] shadow-[0_0_8px_rgba(30,144,255,0.9)]" />
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex h-5 w-full items-center justify-between text-[11px] text-zinc-400">
          <div className="flex items-center gap-3">
            <span className="flex items-center gap-1.5">
              <span className="h-2.5 w-2.5 rounded-sm bg-[#1E90FF]" /> Selected
            </span>
            <span className="flex items-center gap-1.5">
              <span className="h-2 w-2 rounded-full bg-[#1E90FF] shadow-[0_0_6px_rgba(30,144,255,0.8)]" /> Modified
            </span>
          </div>
          <span>
            {KEY_LABELS[selected]} →{' '}
            <strong className="text-[#69B7FF]">{bindingSummary(selected, binding, hostAction)}</strong>
          </span>
        </div>
      </div>

      {/* Right: Inspector Panel */}
      <div className="os-card flex w-[360px] shrink-0 flex-col gap-4 overflow-y-auto rounded-2xl p-4">
        <div className="flex items-center justify-between border-b border-white/8 pb-3">
          <div>
            <div className="text-[11px] uppercase tracking-wider text-zinc-400">Selected Button</div>
            <div className="text-xl font-bold text-white">{KEY_LABELS[selected]}</div>
          </div>
          <button
            onClick={() => updateBinding({ action: { kind: 'standard' }, turbo: null }, null)}
            className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs"
            title="Reset button to standard"
          >
            <RotateCcw className="h-3.5 w-3.5" /> Reset
          </button>
        </div>

        {/* Action Mode Selector */}
        <div className="flex flex-col gap-2">
          <div className="text-xs font-medium text-zinc-300">Action Type</div>
          <div className="grid grid-cols-2 gap-2">
            {(
              [
                { id: 'standard', label: 'Standard' },
                { id: 'remap', label: 'Remap' },
                { id: 'macro', label: 'Macro' },
                { id: 'keyboardMouse', label: 'PC Key / Mouse' },
              ] as const
            ).map((opt) => {
              const active = binding.action.kind === opt.id;
              return (
                <button
                  key={opt.id}
                  onClick={() => {
                    if (opt.id === 'standard') {
                      updateBinding({ action: { kind: 'standard' }, turbo: binding.turbo }, null);
                    } else if (opt.id === 'remap') {
                      updateBinding(
                        { action: { kind: 'remap', value: 'a' }, turbo: binding.turbo },
                        null
                      );
                    } else if (opt.id === 'macro') {
                      updateBinding({ action: { kind: 'macro' }, turbo: null }, null);
                    } else {
                      updateBinding(
                        { action: { kind: 'keyboardMouse' }, turbo: null },
                        hostAction ?? { kind: 'key', vk: 0x20, label: 'Space' }
                      );
                    }
                  }}
                  className={`rounded-lg px-2.5 py-2 text-xs font-medium transition ${
                    active
                      ? 'bg-[#1E90FF] text-white shadow-[0_0_12px_rgba(30,144,255,0.4)]'
                      : 'os-btn-ghost'
                  }`}
                >
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>

        {/* Remap Targets */}
        {binding.action.kind === 'remap' && (
          <div className="flex flex-col gap-2">
            <div className="text-xs font-medium text-zinc-300">Remap To</div>
            <div className="grid grid-cols-4 gap-2">
              {REMAP_TARGETS.map((target) => {
                const active = binding.action.kind === 'remap' && binding.action.value === target;
                const icon = REMAP_ICONS[target];
                return (
                  <button
                    key={target}
                    title={KEY_LABELS[target]}
                    aria-label={KEY_LABELS[target]}
                    onClick={() =>
                      updateBinding({
                        action: { kind: 'remap', value: target },
                        turbo: binding.turbo,
                      })
                    }
                    className={`flex h-11 items-center justify-center rounded-xl transition ${
                      active
                        ? 'border border-[#1E90FF] bg-[#1E90FF]/20 shadow-[0_0_14px_rgba(30,144,255,0.45)]'
                        : 'border border-white/8 bg-white/4 hover:border-[#1E90FF]/45 hover:bg-white/8'
                    }`}
                  >
                    {icon ? (
                      <img
                        src={active ? icon.active : icon.base}
                        alt={KEY_LABELS[target]}
                        draggable={false}
                        className="h-7 w-auto max-w-[44px] object-contain"
                        style={
                          active
                            ? { filter: 'drop-shadow(0 0 6px rgba(30, 144, 255, 0.75))' }
                            : undefined
                        }
                      />
                    ) : target === 'select' ? (
                      <span
                        className={`flex h-7 w-7 items-center justify-center rounded-full ${
                          active ? 'bg-[#1E90FF] text-white' : 'bg-[#2C323B] text-zinc-100'
                        }`}
                      >
                        <svg viewBox="0 0 24 24" className="h-3.5 w-3.5" fill="none" stroke="currentColor" strokeWidth="2.2">
                          <rect x="4" y="4" width="10" height="10" rx="1.5" />
                          <rect x="10" y="10" width="10" height="10" rx="1.5" fill={active ? '#1E90FF' : '#2C323B'} />
                        </svg>
                      </span>
                    ) : (
                      <span
                        className={`flex h-7 w-7 items-center justify-center rounded-full ${
                          active ? 'bg-[#1E90FF] text-white' : 'bg-[#2C323B] text-zinc-100'
                        }`}
                      >
                        <svg viewBox="0 0 24 24" className="h-3.5 w-3.5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round">
                          <line x1="5" y1="7" x2="19" y2="7" />
                          <line x1="5" y1="12" x2="19" y2="12" />
                          <line x1="5" y1="17" x2="19" y2="17" />
                        </svg>
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </div>
        )}

        {/* Macro Info */}
        {binding.action.kind === 'macro' && (
          <div
            className={`rounded-xl border p-3 flex flex-col gap-2.5 ${
              linkedMacro
                ? 'border-white/8 bg-white/4'
                : 'border-amber-400/40 bg-amber-500/10'
            }`}
          >
            <div className="flex items-center gap-2 text-sm font-medium text-white">
              <Sparkles className={`h-4 w-4 ${linkedMacro ? 'text-[#1E90FF]' : 'text-amber-400'}`} />
              {linkedMacro ? linkedMacro.name || 'Unnamed macro' : 'No macro assigned yet'}
            </div>
            <p className={`text-xs ${linkedMacro ? 'text-zinc-400' : 'text-amber-200/90'}`}>
              {linkedMacro
                ? `${linkedMacro.steps.length} steps · ${linkedMacro.playback} playback`
                : `Save will fail until a macro is created for ${KEY_LABELS[selected]} or this button is reset to Standard.`}
            </p>
            <div className="flex gap-2">
              <button
                onClick={() => onJumpToMacros(selected)}
                className="os-btn-primary flex-1 rounded-lg py-1.5 text-xs font-medium"
              >
                Open in Macros Editor
              </button>
              {!linkedMacro && (
                <button
                  onClick={() => updateBinding({ action: { kind: 'standard' }, turbo: null }, null)}
                  className="os-btn-ghost rounded-lg px-2.5 py-1.5 text-xs font-medium text-zinc-200"
                >
                  Reset to Standard
                </button>
              )}
            </div>
          </div>
        )}

        {/* PC Keyboard / Mouse (Windows SendInput) */}
        {binding.action.kind === 'keyboardMouse' && (
          <div className="flex flex-col gap-3 rounded-xl border border-[#1E90FF]/25 bg-[#1E90FF]/6 p-3">
            <div className="flex items-center gap-1.5 text-xs font-semibold text-[#7FC4FF]">
              <Keyboard className="h-3.5 w-3.5" /> Windows Host Action (SendInput)
            </div>
            <div className="grid grid-cols-3 gap-1.5">
              {(['key', 'mouseButton', 'scroll'] as const).map((kind) => {
                const active = hostAction?.kind === kind;
                return (
                  <button
                    key={kind}
                    onClick={() => {
                      if (kind === 'key') {
                        updateBinding(binding, { kind: 'key', vk: 0x20, label: 'Space' });
                      } else if (kind === 'mouseButton') {
                        updateBinding(binding, { kind: 'mouseButton', button: 'left' });
                      } else {
                        updateBinding(binding, { kind: 'scroll', direction: 'up' });
                      }
                    }}
                    className={`rounded-lg py-1.5 text-[11px] font-medium ${
                      active ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    {kind === 'key' ? 'Key' : kind === 'mouseButton' ? 'Mouse' : 'Scroll'}
                  </button>
                );
              })}
            </div>

            {hostAction?.kind === 'key' && (
              <div className="flex flex-col gap-2">
                <button
                  onClick={() => setCapturingKey(true)}
                  onKeyDown={handleKeyCapture}
                  className={`rounded-lg border px-3 py-2 text-xs font-medium transition ${
                    capturingKey
                      ? 'border-[#1E90FF] bg-[#1E90FF]/25 text-white animate-pulse'
                      : 'border-white/12 bg-black/25 text-zinc-200 hover:border-[#1E90FF]/60'
                  }`}
                >
                  {capturingKey ? 'Press any keyboard key...' : `Captured: ${hostAction.label} (click to change)`}
                </button>
                <select
                  value={hostAction.vk}
                  onChange={(e) => {
                    const vk = Number(e.target.value);
                    const found = WINDOWS_VK_KEYS.find((k) => k.vk === vk);
                    updateBinding(binding, {
                      kind: 'key',
                      vk,
                      label: found?.label ?? `VK_${vk}`,
                    });
                  }}
                  className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
                >
                  {WINDOWS_VK_KEYS.map((k) => (
                    <option key={k.vk} value={k.vk}>
                      {k.label}
                    </option>
                  ))}
                </select>
              </div>
            )}

            {hostAction?.kind === 'mouseButton' && (
              <div className="grid grid-cols-2 gap-1.5">
                {(['left', 'right', 'middle', 'back', 'forward'] as MouseBtn[]).map((btn) => (
                  <button
                    key={btn}
                    onClick={() => updateBinding(binding, { kind: 'mouseButton', button: btn })}
                    className={`flex items-center justify-center gap-1 rounded-lg py-1.5 text-xs capitalize ${
                      hostAction.button === btn ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    <Mouse className="h-3 w-3" /> {btn}
                  </button>
                ))}
              </div>
            )}

            {hostAction?.kind === 'scroll' && (
              <div className="grid grid-cols-2 gap-1.5">
                {(['up', 'down', 'left', 'right'] as ScrollDir[]).map((dir) => (
                  <button
                    key={dir}
                    onClick={() => updateBinding(binding, { kind: 'scroll', direction: dir })}
                    className={`rounded-lg py-1.5 text-xs capitalize ${
                      hostAction.direction === dir ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                    }`}
                  >
                    Scroll {dir}
                  </button>
                ))}
              </div>
            )}
            <p className="text-[11px] text-zinc-400">
              Requires OpenStation running (or minimized to tray) to inject Windows input.
            </p>
          </div>
        )}

        {/* Turbo Config (Standard or Remap) */}
        {(binding.action.kind === 'standard' || binding.action.kind === 'remap') && (
          <div className="flex flex-col gap-3 rounded-xl border border-white/8 bg-white/3 p-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-1.5 text-xs font-semibold text-zinc-200">
                <Zap className="h-3.5 w-3.5 text-amber-400" /> Turbo Fire
              </div>
              <button
                onClick={() =>
                  updateBinding({
                    ...binding,
                    turbo: binding.turbo ? null : { frequency: 12, mode: 'whileHeld' },
                  })
                }
                className={`h-5 w-10 rounded-full p-0.5 transition ${
                  binding.turbo ? 'bg-[#1E90FF]' : 'bg-white/15'
                }`}
              >
                <div
                  className={`h-4 w-4 rounded-full bg-white transition-transform ${
                    binding.turbo ? 'translate-x-5' : 'translate-x-0'
                  }`}
                />
              </button>
            </div>
            {binding.turbo && (
              <>
                <div className="flex flex-col gap-1">
                  <div className="flex justify-between text-[11px] text-zinc-400">
                    <span>Rate</span>
                    <span className="font-semibold text-white">{binding.turbo.frequency} / sec</span>
                  </div>
                  <input
                    type="range"
                    min={1}
                    max={20}
                    value={binding.turbo.frequency}
                    onChange={(e) =>
                      updateBinding({
                        ...binding,
                        turbo: { ...binding.turbo!, frequency: Number(e.target.value) },
                      })
                    }
                    className="w-full"
                  />
                </div>
                <div className="grid grid-cols-2 gap-1.5">
                  {(['whileHeld', 'toggle'] as const).map((mode) => (
                    <button
                      key={mode}
                      onClick={() =>
                        updateBinding({
                          ...binding,
                          turbo: { ...binding.turbo!, mode },
                        })
                      }
                      className={`rounded-lg py-1.5 text-[11px] font-medium ${
                        binding.turbo?.mode === mode ? 'bg-[#1E90FF] text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {mode === 'whileHeld' ? 'While held' : 'Toggle'}
                    </button>
                  ))}
                </div>
              </>
            )}
          </div>
        )}
      </div>
    </div>
  );
};
