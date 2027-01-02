import React, { useEffect, useState } from 'react';
import { ArrowRight, Keyboard, Layers, Mouse, Plus, RotateCcw, Sparkles, Trash2, Zap } from 'lucide-react';
import vaderFront from '../assets/vader5pro-front.png';
import vaderMapping from '../assets/vader5pro-mapping.png';
import { BTN_OVERLAYS, REMAP_ICONS } from '../assets/btn-overlays/manifest';
import {
  ALL_REMAPPABLE,
  type ButtonBinding,
  type ControllerKey,
  type DeviceCapabilities,
  type HostAction,
  KEY_LABELS,
  type MouseBtn,
  type ProfileDto,
  REMAP_TARGETS,
  type ScrollDir,
  type ShiftMode,
  WINDOWS_VK_KEYS,
} from '../types';

interface Props {
  profile: ProfileDto;
  capabilities: DeviceCapabilities;
  onChange: (next: ProfileDto) => void;
  onJumpToMacros: (trigger: ControllerKey) => void;
}

const LAYER_ACCENTS = [
  { name: 'Base', hex: '#1E90FF', glow: 'rgba(30,144,255,0.6)', soft: 'rgba(30,144,255,0.16)', text: '#7FC4FF' },
  { name: 'Shift 1', hex: '#8B5CF6', glow: 'rgba(139,92,246,0.6)', soft: 'rgba(139,92,246,0.18)', text: '#C4B5FD' },
  { name: 'Shift 2', hex: '#F59E0B', glow: 'rgba(245,158,11,0.6)', soft: 'rgba(245,158,11,0.16)', text: '#FCD34D' },
  { name: 'Shift 3', hex: '#10B981', glow: 'rgba(16,185,129,0.6)', soft: 'rgba(16,185,129,0.16)', text: '#6EE7B7' },
];

function emptyLayerBindings(): Record<ControllerKey, ButtonBinding> {
  const out = {} as Record<ControllerKey, ButtonBinding>;
  for (const k of ALL_REMAPPABLE) {
    out[k] = { action: { kind: 'standard' }, turbo: null };
  }
  return out;
}

function bindingSummary(
  key: ControllerKey,
  b: ButtonBinding | undefined,
  host?: HostAction,
  isShiftLayer = false
): string {
  if (!b || (b.action.kind === 'standard' && b.turbo === null)) {
    return isShiftLayer ? 'Inherit (Base)' : KEY_LABELS[key];
  }
  let base = KEY_LABELS[key];
  if (b.action.kind === 'remap') base = KEY_LABELS[b.action.value];
  else if (b.action.kind === 'macro') base = 'Macro';
  else if (b.action.kind === 'shiftLayer') {
    base = `${b.action.value.mode === 'toggle' ? 'Toggle' : 'Hold'} S${b.action.value.layer}`;
  } else if (b.action.kind === 'keyboardMouse') {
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

export const ButtonsView: React.FC<Props> = ({
  profile,
  capabilities,
  onChange,
  onJumpToMacros,
}) => {
  const [selected, setSelected] = useState<ControllerKey>('m1');
  const [hovered, setHovered] = useState<ControllerKey | null>(null);
  const [capturingKey, setCapturingKey] = useState(false);
  const [activeLayer, setActiveLayer] = useState<number>(0);

  const shiftLayers = profile.shiftLayers ?? [];
  const supportsLayers = capabilities.supportsLayers;
  const isShift = activeLayer > 0;
  const accent = LAYER_ACCENTS[activeLayer] ?? LAYER_ACCENTS[0];

  useEffect(() => {
    if (!supportsLayers || activeLayer > shiftLayers.length) {
      setActiveLayer(0);
    }
  }, [profile.index, supportsLayers, activeLayer, shiftLayers.length]);

  const currentBindings: Record<ControllerKey, ButtonBinding> =
    activeLayer === 0
      ? profile.bindings
      : shiftLayers[activeLayer - 1] ?? emptyLayerBindings();

  const binding: ButtonBinding = currentBindings[selected] ?? {
    action: { kind: 'standard' },
    turbo: null,
  };
  const hostAction = activeLayer === 0 ? profile.hostMappings.buttons[selected] : undefined;
  const linkedMacro = activeLayer === 0 ? profile.macros.find((m) => m.trigger === selected) : undefined;

  // Find Base button(s) triggering the currently viewed Shift Layer
  const layerTriggers = isShift
    ? (Object.entries(profile.bindings) as [ControllerKey, ButtonBinding][]).filter(
        ([, b]) => b?.action.kind === 'shiftLayer' && b.action.value.layer === activeLayer
      )
    : [];

  const ensureLayerCount = (minShiftCount: number): Record<ControllerKey, ButtonBinding>[] => {
    const next = [...shiftLayers];
    while (next.length < Math.min(3, minShiftCount)) {
      next.push(emptyLayerBindings());
    }
    return next;
  };

  const updateBinding = (nextBinding: ButtonBinding, nextHost?: HostAction | null) => {
    if (activeLayer === 0) {
      const nextButtons = { ...profile.hostMappings.buttons };
      if (nextHost === null) {
        delete nextButtons[selected];
      } else if (nextHost !== undefined) {
        nextButtons[selected] = nextHost;
      } else if (nextBinding.action.kind !== 'keyboardMouse') {
        delete nextButtons[selected];
      }
      const nextShiftLayers =
        nextBinding.action.kind === 'shiftLayer'
          ? ensureLayerCount(nextBinding.action.value.layer)
          : profile.shiftLayers;
      onChange({
        ...profile,
        bindings: { ...profile.bindings, [selected]: nextBinding },
        shiftLayers: nextShiftLayers,
        hostMappings: { ...profile.hostMappings, buttons: nextButtons },
      });
    } else {
      const nextLayers = ensureLayerCount(activeLayer);
      nextLayers[activeLayer - 1] = {
        ...nextLayers[activeLayer - 1],
        [selected]: nextBinding,
      };
      onChange({ ...profile, shiftLayers: nextLayers });
    }
  };

  const addShiftLayer = () => {
    if (shiftLayers.length >= 3) return;
    const nextLayers = ensureLayerCount(shiftLayers.length + 1);
    onChange({ ...profile, shiftLayers: nextLayers });
    setActiveLayer(nextLayers.length);
  };

  const removeShiftLayer = (layerIdx: number) => {
    // Remove layer entry & shift any higher layer references down by 1
    const nextLayers = shiftLayers.filter((_, i) => i !== layerIdx - 1);
    const nextBase: Record<ControllerKey, ButtonBinding> = { ...profile.bindings };
    for (const [k, b] of Object.entries(nextBase) as [ControllerKey, ButtonBinding][]) {
      if (b?.action.kind === 'shiftLayer') {
        if (b.action.value.layer === layerIdx) {
          nextBase[k] = { action: { kind: 'standard' }, turbo: null };
        } else if (b.action.value.layer > layerIdx) {
          nextBase[k] = {
            action: {
              kind: 'shiftLayer',
              value: { layer: b.action.value.layer - 1, mode: b.action.value.mode },
            },
            turbo: null,
          };
        }
      }
    }
    onChange({ ...profile, bindings: nextBase, shiftLayers: nextLayers });
    setActiveLayer(0);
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
      <div className="os-card relative flex flex-1 flex-col items-center justify-between rounded-2xl p-4 overflow-hidden">
        <div className="flex w-full min-h-[42px] items-center justify-between gap-2">
          <div className="flex items-center gap-3 min-w-0">
            <div>
              <h2 className="text-base font-semibold text-white">Button Mapping</h2>
              <p className="text-xs text-zinc-400">
                {isShift
                  ? `Editing ${accent.name} — unmodified buttons inherit Base`
                  : 'Click a button on the controller diagram to configure it'}
              </p>
            </div>
          </div>
          <div className="flex items-center gap-1.5 shrink-0">
            {(['select', 'start'] as ControllerKey[]).map((k) => {
              const active = selected === k;
              const custom = isCustom(currentBindings[k]);
              return (
                <button
                  key={k}
                  onClick={() => {
                    setSelected(k);
                    setCapturingKey(false);
                  }}
                  style={
                    active
                      ? { backgroundColor: accent.hex, boxShadow: `0 0 12px ${accent.glow}` }
                      : custom
                        ? {
                            borderColor: `${accent.hex}80`,
                            backgroundColor: accent.soft,
                            color: accent.text,
                          }
                        : undefined
                  }
                  className={`rounded-lg px-2.5 py-1 text-xs font-medium transition ${
                    active ? 'text-white' : custom ? 'border' : 'os-btn-ghost'
                  }`}
                >
                  {KEY_LABELS[k]}
                </button>
              );
            })}
          </div>
        </div>

        {/* 7.2.x Onboard Shift Layer Pill Bar (floating overlay so controller stays locked with other tabs) */}
        {supportsLayers && (
          <div className="absolute inset-x-4 top-[62px] z-20 flex items-center justify-between gap-2 rounded-xl border border-white/10 bg-[#14171C]/90 px-2.5 py-1.5 backdrop-blur-md shadow-[0_6px_18px_rgba(0,0,0,0.35)]">
            <div className="flex items-center gap-1.5">
              <Layers className="mr-1 h-3.5 w-3.5 text-zinc-400" />
              {[0, ...shiftLayers.map((_, i) => i + 1)].map((lIdx) => {
                const lAcc = LAYER_ACCENTS[lIdx] ?? LAYER_ACCENTS[0];
                const isAct = activeLayer === lIdx;
                return (
                  <button
                    key={lIdx}
                    onClick={() => {
                      setActiveLayer(lIdx);
                      setCapturingKey(false);
                    }}
                    style={
                      isAct
                        ? {
                            backgroundColor: lAcc.hex,
                            boxShadow: `0 0 10px ${lAcc.glow}`,
                          }
                        : undefined
                    }
                    className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition ${
                      isAct ? 'text-white' : 'text-zinc-400 hover:bg-white/8 hover:text-zinc-200'
                    }`}
                  >
                    {lAcc.name}
                  </button>
                );
              })}
              {shiftLayers.length < 3 && (
                <button
                  onClick={addShiftLayer}
                  title="Add onboard shift layer (up to 3)"
                  className="flex h-6 w-6 items-center justify-center rounded-md border border-dashed border-white/20 text-zinc-400 transition hover:border-white/40 hover:text-white"
                >
                  <Plus className="h-3.5 w-3.5" />
                </button>
              )}
            </div>

            {isShift ? (
              <div className="flex items-center gap-2">
                {layerTriggers.length > 0 ? (
                  <span
                    className="rounded-md px-2 py-0.5 text-[10px] font-medium"
                    style={{ backgroundColor: accent.soft, color: accent.text }}
                  >
                    {layerTriggers
                      .map(
                        ([k, b]) =>
                          `${
                            b.action.kind === 'shiftLayer' && b.action.value.mode === 'toggle'
                              ? 'Toggle'
                              : 'Hold'
                          } ${KEY_LABELS[k]} → ${accent.name}`
                      )
                      .join(', ')}
                  </span>
                ) : (
                  <button
                    onClick={() => setActiveLayer(0)}
                    className="rounded-md bg-amber-500/15 px-2 py-0.5 text-[10px] font-medium text-amber-300 hover:bg-amber-500/25"
                  >
                    No Base trigger — assign on Base
                  </button>
                )}
                <button
                  onClick={() => removeShiftLayer(activeLayer)}
                  title={`Remove ${accent.name}`}
                  className="flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] text-zinc-400 hover:bg-rose-500/15 hover:text-rose-300"
                >
                  <Trash2 className="h-3 w-3" /> Remove
                </button>
              </div>
            ) : (
              <span className="text-[10px] text-zinc-500">
                Up to 3 onboard shift layers (7.2.x)
              </span>
            )}
          </div>
        )}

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
            <img
              src={vaderMapping}
              alt="Button Mapping Overlay"
              draggable={false}
              className="pointer-events-none absolute inset-0 h-full w-full object-contain opacity-95"
            />
            {BTN_OVERLAYS.map((ov) => {
              const isSelected = selected === ov.key;
              const isHovered = hovered === ov.key;
              const custom = isCustom(currentBindings[ov.key]);
              const summary = bindingSummary(
                ov.key,
                currentBindings[ov.key],
                activeLayer === 0 ? profile.hostMappings.buttons[ov.key] : undefined,
                isShift
              );
              const overlayOpacity = isSelected ? 1 : isHovered ? 0.65 : custom ? 0.35 : 0;
              const hueShift =
                activeLayer === 1
                  ? 'hue-rotate(50deg) saturate(1.25)'
                  : activeLayer === 2
                    ? 'hue-rotate(175deg) saturate(1.3)'
                    : activeLayer === 3
                      ? 'hue-rotate(-55deg) saturate(1.2)'
                      : '';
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
                        ? `${hueShift} drop-shadow(0 0 10px ${accent.glow})`.trim()
                        : isHovered
                          ? `${hueShift} drop-shadow(0 0 6px ${accent.glow})`.trim()
                          : hueShift || 'none',
                    }}
                  />
                  {custom && (
                    <span
                      className="pointer-events-none absolute -right-1 -top-1 h-2.5 w-2.5 rounded-full border border-[#121417]"
                      style={{
                        backgroundColor: accent.hex,
                        boxShadow: `0 0 8px ${accent.glow}`,
                      }}
                    />
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex h-5 w-full items-center justify-between text-[11px] text-zinc-400">
          <div className="flex items-center gap-3">
            <span className="flex items-center gap-1.5">
              <span className="h-2.5 w-2.5 rounded-sm" style={{ backgroundColor: accent.hex }} />{' '}
              Selected ({accent.name})
            </span>
            <span className="flex items-center gap-1.5">
              <span
                className="h-2 w-2 rounded-full"
                style={{ backgroundColor: accent.hex, boxShadow: `0 0 6px ${accent.glow}` }}
              />{' '}
              {isShift ? 'Overridden' : 'Modified'}
            </span>
          </div>
          <span>
            {KEY_LABELS[selected]} →{' '}
            <strong style={{ color: accent.text }}>
              {bindingSummary(selected, binding, hostAction, isShift)}
            </strong>
          </span>
        </div>
      </div>

      {/* Right: Inspector Panel */}
      <div className="os-card flex w-[360px] shrink-0 flex-col gap-4 overflow-y-auto rounded-2xl p-4">
        <div className="flex items-center justify-between border-b border-white/8 pb-3">
          <div>
            <div className="flex items-center gap-2 text-[11px] uppercase tracking-wider text-zinc-400">
              <span>Selected Button</span>
              {supportsLayers && (
                <span
                  className="rounded px-1.5 py-0.5 text-[9px] font-semibold"
                  style={{ backgroundColor: accent.soft, color: accent.text }}
                >
                  {accent.name}
                </span>
              )}
            </div>
            <div className="text-xl font-bold text-white">{KEY_LABELS[selected]}</div>
          </div>
          <button
            onClick={() => updateBinding({ action: { kind: 'standard' }, turbo: null }, null)}
            className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs"
            title={isShift ? 'Reset to inherit Base layer' : 'Reset button to standard'}
          >
            <RotateCcw className="h-3.5 w-3.5" /> {isShift ? 'Inherit' : 'Reset'}
          </button>
        </div>

        {/* Action Mode Selector */}
        <div className="flex flex-col gap-2">
          <div className="text-xs font-medium text-zinc-300">Action Type</div>
          <div className="grid grid-cols-2 gap-2">
            {(isShift
              ? ([
                  { id: 'standard', label: 'Inherit (Base)' },
                  { id: 'remap', label: 'Remap' },
                ] as const)
              : ([
                  { id: 'standard', label: 'Standard' },
                  { id: 'remap', label: 'Remap' },
                  { id: 'macro', label: 'Macro' },
                  { id: 'keyboardMouse', label: 'PC Key / Mouse' },
                  ...(supportsLayers
                    ? ([{ id: 'shiftLayer', label: 'Shift Layer' }] as const)
                    : []),
                ] as const)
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
                    } else if (opt.id === 'shiftLayer') {
                      const target = Math.max(1, Math.min(3, shiftLayers.length || 1));
                      updateBinding(
                        { action: { kind: 'shiftLayer', value: { layer: target, mode: 'hold' } }, turbo: null },
                        null
                      );
                    } else {
                      updateBinding(
                        { action: { kind: 'keyboardMouse' }, turbo: null },
                        hostAction ?? { kind: 'key', vk: 0x20, label: 'Space' }
                      );
                    }
                  }}
                  style={
                    active
                      ? { backgroundColor: accent.hex, boxShadow: `0 0 12px ${accent.glow}` }
                      : undefined
                  }
                  className={`rounded-lg px-2.5 py-2 text-xs font-medium transition ${
                    active ? 'text-white' : 'os-btn-ghost'
                  } ${opt.id === 'shiftLayer' ? 'col-span-2 flex items-center justify-center gap-1.5' : ''}`}
                >
                  {opt.id === 'shiftLayer' && <Layers className="h-3.5 w-3.5" />}
                  {opt.label}
                </button>
              );
            })}
          </div>
        </div>

        {/* Shift Layer Config (Base layer only) */}
        {!isShift && binding.action.kind === 'shiftLayer' && (() => {
          const shiftCfg = binding.action.value;
          const targetAcc = LAYER_ACCENTS[shiftCfg.layer] ?? LAYER_ACCENTS[1];
          return (
            <div
              className="flex flex-col gap-3 rounded-xl border p-3"
              style={{ borderColor: `${targetAcc.hex}45`, backgroundColor: targetAcc.soft }}
            >
              <div className="flex flex-col gap-1.5">
                <div className="text-[11px] font-medium text-zinc-300">Target Layer</div>
                <div className="grid grid-cols-3 gap-1.5">
                  {[1, 2, 3].map((lNum) => {
                    const active = shiftCfg.layer === lNum;
                    const lAcc = LAYER_ACCENTS[lNum];
                    return (
                      <button
                        key={lNum}
                        onClick={() =>
                          updateBinding(
                            {
                              action: {
                                kind: 'shiftLayer',
                                value: { layer: lNum, mode: shiftCfg.mode },
                              },
                              turbo: null,
                            },
                            null
                          )
                        }
                        style={
                          active
                            ? { backgroundColor: lAcc.hex, boxShadow: `0 0 10px ${lAcc.glow}` }
                            : undefined
                        }
                        className={`rounded-lg py-1.5 text-xs font-medium transition ${
                          active ? 'text-white' : 'os-btn-ghost'
                        }`}
                      >
                        Shift {lNum}
                      </button>
                    );
                  })}
                </div>
              </div>

              <div className="flex flex-col gap-1.5">
                <div className="text-[11px] font-medium text-zinc-300">Activation Mode</div>
                <div className="grid grid-cols-2 gap-1.5">
                  {(
                    [
                      ['hold', 'Hold to Shift'],
                      ['toggle', 'Toggle Layer'],
                    ] as [ShiftMode, string][]
                  ).map(([m, label]) => (
                    <button
                      key={m}
                      onClick={() =>
                        updateBinding(
                          {
                            action: {
                              kind: 'shiftLayer',
                              value: { layer: shiftCfg.layer, mode: m },
                            },
                            turbo: null,
                          },
                          null
                        )
                      }
                      style={
                        shiftCfg.mode === m ? { backgroundColor: targetAcc.hex } : undefined
                      }
                      className={`rounded-lg py-1.5 text-[11px] font-medium transition ${
                        shiftCfg.mode === m ? 'text-white' : 'os-btn-ghost'
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <button
                onClick={() => setActiveLayer(shiftCfg.layer)}
                className="flex items-center justify-center gap-1.5 rounded-lg border border-white/15 bg-black/25 py-2 text-xs font-semibold text-white transition hover:bg-black/40"
              >
                Edit Shift {shiftCfg.layer} <ArrowRight className="h-3.5 w-3.5" />
              </button>
            </div>
          );
        })()}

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
                    style={
                      active
                        ? {
                            borderColor: accent.hex,
                            backgroundColor: accent.soft,
                            boxShadow: `0 0 14px ${accent.glow}`,
                          }
                        : undefined
                    }
                    className={`flex h-11 items-center justify-center rounded-xl transition ${
                      active
                        ? 'border'
                        : 'border border-white/8 bg-white/4 hover:border-white/25 hover:bg-white/8'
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
                            ? { filter: `drop-shadow(0 0 6px ${accent.glow})` }
                            : undefined
                        }
                      />
                    ) : target === 'select' ? (
                      <span
                        className="flex h-7 w-7 items-center justify-center rounded-full"
                        style={{
                          backgroundColor: active ? accent.hex : '#2C323B',
                          color: active ? '#fff' : '#f4f4f5',
                        }}
                      >
                        <svg viewBox="0 0 24 24" className="h-3.5 w-3.5" fill="none" stroke="currentColor" strokeWidth="2.2">
                          <rect x="4" y="4" width="10" height="10" rx="1.5" />
                          <rect x="10" y="10" width="10" height="10" rx="1.5" fill={active ? accent.hex : '#2C323B'} />
                        </svg>
                      </span>
                    ) : (
                      <span
                        className="flex h-7 w-7 items-center justify-center rounded-full"
                        style={{
                          backgroundColor: active ? accent.hex : '#2C323B',
                          color: active ? '#fff' : '#f4f4f5',
                        }}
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
        {!isShift && binding.action.kind === 'macro' && (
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
        {!isShift && binding.action.kind === 'keyboardMouse' && (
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
                style={binding.turbo ? { backgroundColor: accent.hex } : undefined}
                className={`h-5 w-10 rounded-full p-0.5 transition ${
                  binding.turbo ? '' : 'bg-white/15'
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
                      style={binding.turbo?.mode === mode ? { backgroundColor: accent.hex } : undefined}
                      className={`rounded-lg py-1.5 text-[11px] font-medium ${
                        binding.turbo?.mode === mode ? 'text-white' : 'os-btn-ghost'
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
