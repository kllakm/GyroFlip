import React, { useEffect, useRef, useState } from 'react';
import { Circle, Plus, Square, Trash2 } from 'lucide-react';
import {
  ALL_REMAPPABLE,
  type ControllerKey,
  type InputState,
  KEY_LABELS,
  type Macro,
  type MacroEvent,
  type MacroPlayback,
  type MacroStep,
  type ProfileDto,
  REMAP_TARGETS,
} from '../types';

interface Props {
  profile: ProfileDto;
  liveInput: InputState | null;
  preferredTrigger?: ControllerKey | null;
  onChange: (next: ProfileDto) => void;
}

export const MacrosView: React.FC<Props> = ({
  profile,
  liveInput,
  preferredTrigger,
  onChange,
}) => {
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [recording, setRecording] = useState(false);
  const prevButtonsRef = useRef<Set<ControllerKey>>(new Set());
  const lastEventRef = useRef<number>(Date.now());

  useEffect(() => {
    if (!preferredTrigger) return;
    const idx = profile.macros.findIndex((m) => m.trigger === preferredTrigger);
    if (idx >= 0) {
      setSelectedIdx(idx);
    }
  }, [preferredTrigger, profile.macros]);

  // Live controller macro recorder
  useEffect(() => {
    if (!recording || !liveInput) return;
    const now = Date.now();
    const cur = new Set<ControllerKey>(liveInput.buttons);
    const prev = prevButtonsRef.current;
    const added: MacroStep[] = [];
    const delay = Math.min(5000, Math.max(10, now - lastEventRef.current));

    for (const k of cur) {
      if (!prev.has(k)) {
        added.push({ key: k, event: 'press', delay: 40 });
        lastEventRef.current = now;
      }
    }
    for (const k of prev) {
      if (!cur.has(k)) {
        added.push({ key: k, event: 'release', delay: 40 });
        lastEventRef.current = now;
      }
    }
    prevButtonsRef.current = cur;

    if (added.length > 0 && profile.macros[selectedIdx]) {
      const nextMacros = [...profile.macros];
      const target = { ...nextMacros[selectedIdx], steps: [...nextMacros[selectedIdx].steps] };
      if (target.steps.length > 0) {
        target.steps[target.steps.length - 1] = {
          ...target.steps[target.steps.length - 1],
          delay,
        };
      }
      target.steps.push(...added);
      target.steps = target.steps.slice(0, 256);
      nextMacros[selectedIdx] = target;
      onChange({ ...profile, macros: nextMacros });
    }
  }, [liveInput, recording, selectedIdx]);

  const currentMacro = profile.macros[selectedIdx];

  const updateMacro = (patch: Partial<Macro>) => {
    if (!currentMacro) return;
    const nextMacros = [...profile.macros];
    nextMacros[selectedIdx] = { ...currentMacro, ...patch };
    onChange({ ...profile, macros: nextMacros });
  };

  const addMacro = () => {
    if (profile.macros.length >= 10) return;
    const used = new Set(profile.macros.map((m) => m.trigger));
    const trigger =
      (preferredTrigger && !used.has(preferredTrigger) ? preferredTrigger : undefined) ??
      ALL_REMAPPABLE.find((k) => {
        if (used.has(k)) return false;
        const b = profile.bindings[k];
        return !b || (b.action.kind === 'standard' && b.turbo === null);
      }) ??
      ALL_REMAPPABLE.find((k) => !used.has(k)) ??
      'm1';
    const next: Macro = {
      trigger,
      playback: 'once',
      repeat_interval: 0,
      name: `Macro ${profile.macros.length + 1}`,
      steps: [
        { key: 'a', event: 'press', delay: 40 },
        { key: 'a', event: 'release', delay: 40 },
      ],
    };
    const nextMacros = [...profile.macros, next];
    onChange({
      ...profile,
      macros: nextMacros,
      bindings: {
        ...profile.bindings,
        [trigger]: { action: { kind: 'macro' }, turbo: null },
      },
    });
    setSelectedIdx(nextMacros.length - 1);
  };

  const deleteMacro = (idx: number) => {
    const removed = profile.macros[idx];
    const nextMacros = profile.macros.filter((_, i) => i !== idx);
    const nextBindings = { ...profile.bindings };
    if (
      removed &&
      !nextMacros.some((m) => m.trigger === removed.trigger) &&
      nextBindings[removed.trigger]?.action.kind === 'macro'
    ) {
      nextBindings[removed.trigger] = { action: { kind: 'standard' }, turbo: null };
    }
    onChange({ ...profile, macros: nextMacros, bindings: nextBindings });
    setSelectedIdx(Math.max(0, Math.min(idx, nextMacros.length - 1)));
  };

  const toggleRecording = () => {
    if (!recording) {
      prevButtonsRef.current = new Set(liveInput?.buttons ?? []);
      lastEventRef.current = Date.now();
    }
    setRecording(!recording);
  };

  return (
    <div className="flex h-full gap-4 overflow-hidden">
      {/* Left: Macro List */}
      <div className="os-card flex w-[250px] shrink-0 flex-col gap-3 rounded-2xl p-4 overflow-hidden">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold text-white">Macros</h2>
            <p className="text-[11px] text-zinc-400">{profile.macros.length} / 10 slots used</p>
          </div>
          <button
            onClick={addMacro}
            disabled={profile.macros.length >= 10}
            className="os-btn-primary flex items-center gap-1 rounded-lg px-2.5 py-1.5 text-xs font-medium"
          >
            <Plus className="h-3.5 w-3.5" /> Add
          </button>
        </div>

        <div className="flex flex-1 flex-col gap-1.5 overflow-y-auto">
          {profile.macros.length === 0 ? (
            <div className="rounded-xl border border-dashed border-white/12 p-4 text-center text-xs text-zinc-400">
              No macros in this profile yet.
            </div>
          ) : (
            profile.macros.map((m, idx) => {
              const duration = m.steps.reduce((acc, s) => acc + s.delay, 0);
              return (
                <button
                  key={idx}
                  onClick={() => {
                    setSelectedIdx(idx);
                    setRecording(false);
                  }}
                  className={`flex items-center justify-between rounded-xl px-3 py-2.5 text-left transition ${
                    idx === selectedIdx
                      ? 'bg-[#1E90FF]/20 border border-[#1E90FF]/60 text-white'
                      : 'border border-white/6 bg-white/3 text-zinc-300 hover:bg-white/6'
                  }`}
                >
                  <div className="min-w-0">
                    <div className="truncate text-xs font-semibold">{m.name || `Macro ${idx + 1}`}</div>
                    <div className="text-[10px] text-zinc-400">
                      {KEY_LABELS[m.trigger]} · {m.steps.length} steps · {duration} ms
                    </div>
                  </div>
                  <Trash2
                    onClick={(e) => {
                      e.stopPropagation();
                      deleteMacro(idx);
                    }}
                    className="h-3.5 w-3.5 shrink-0 text-zinc-500 hover:text-rose-400"
                  />
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* Right: Editor */}
      <div className="os-card flex flex-1 flex-col gap-4 overflow-hidden rounded-2xl p-4">
        {!currentMacro ? (
          <div className="flex flex-1 items-center justify-center text-sm text-zinc-400">
            Select or create a macro to edit its steps.
          </div>
        ) : (
          <>
            <div className="grid grid-cols-4 gap-3">
              <div className="col-span-1 flex flex-col gap-1">
                <label className="text-[11px] text-zinc-400">Name</label>
                <input
                  value={currentMacro.name}
                  maxLength={20}
                  onChange={(e) => updateMacro({ name: e.target.value })}
                  className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
                />
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-[11px] text-zinc-400">Trigger Button</label>
                <select
                  value={currentMacro.trigger}
                  onChange={(e) => {
                    const trigger = e.target.value as ControllerKey;
                    const oldTrigger = currentMacro.trigger;
                    const nextMacros = [...profile.macros];
                    nextMacros[selectedIdx] = { ...currentMacro, trigger };
                    const nextBindings = { ...profile.bindings };
                    if (
                      oldTrigger !== trigger &&
                      !nextMacros.some((m) => m.trigger === oldTrigger) &&
                      nextBindings[oldTrigger]?.action.kind === 'macro'
                    ) {
                      nextBindings[oldTrigger] = { action: { kind: 'standard' }, turbo: null };
                    }
                    nextBindings[trigger] = { action: { kind: 'macro' }, turbo: null };
                    onChange({
                      ...profile,
                      macros: nextMacros,
                      bindings: nextBindings,
                    });
                  }}
                  className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
                >
                  {ALL_REMAPPABLE.map((k) => (
                    <option key={k} value={k}>
                      {KEY_LABELS[k]}
                    </option>
                  ))}
                </select>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-[11px] text-zinc-400">Playback</label>
                <select
                  value={currentMacro.playback}
                  onChange={(e) => updateMacro({ playback: e.target.value as MacroPlayback })}
                  className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
                >
                  <option value="once">Play once</option>
                  <option value="whileHeld">Loop while held</option>
                  <option value="toggle">Toggle loop</option>
                </select>
              </div>
              <div className="flex flex-col gap-1">
                <label className="text-[11px] text-zinc-400">Repeat Interval (ms)</label>
                <input
                  type="number"
                  min={0}
                  max={60000}
                  value={currentMacro.repeat_interval}
                  onChange={(e) => updateMacro({ repeat_interval: Math.max(0, Number(e.target.value)) })}
                  className="rounded-lg border border-white/12 bg-[#16191D] px-2.5 py-2 text-xs text-white outline-none focus:border-[#1E90FF]"
                />
              </div>
            </div>

            <div className="flex items-center justify-between border-y border-white/8 py-2.5">
              <div className="flex items-center gap-2">
                <button
                  onClick={toggleRecording}
                  className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium ${
                    recording
                      ? 'bg-rose-500 text-white animate-pulse'
                      : 'os-btn-ghost text-rose-300 border-rose-500/30'
                  }`}
                >
                  {recording ? <Square className="h-3.5 w-3.5" /> : <Circle className="h-3.5 w-3.5 fill-current" />}
                  {recording ? 'Stop Recording' : 'Record from Controller'}
                </button>
                <button
                  onClick={() =>
                    updateMacro({
                      steps: [
                        ...currentMacro.steps,
                        { key: 'a', event: 'press', delay: 40 },
                        { key: 'a', event: 'release', delay: 40 },
                      ],
                    })
                  }
                  className="os-btn-ghost rounded-lg px-2.5 py-1.5 text-xs"
                >
                  + Add Tap
                </button>
              </div>
              <span className="text-[11px] text-zinc-400">{currentMacro.steps.length} / 256 steps</span>
            </div>

            <div className="flex flex-1 flex-col gap-1.5 overflow-y-auto pr-1">
              {currentMacro.steps.map((step, sIdx) => (
                <div
                  key={sIdx}
                  className="flex items-center gap-2 rounded-lg border border-white/6 bg-white/3 px-3 py-1.5"
                >
                  <span className="w-6 text-[11px] text-zinc-500">#{sIdx + 1}</span>
                  <select
                    value={step.key}
                    onChange={(e) => {
                      const steps = [...currentMacro.steps];
                      steps[sIdx] = { ...step, key: e.target.value as ControllerKey };
                      updateMacro({ steps });
                    }}
                    className="rounded border border-white/10 bg-[#16191D] px-2 py-1 text-xs text-white"
                  >
                    {REMAP_TARGETS.map((k) => (
                      <option key={k} value={k}>
                        {KEY_LABELS[k]}
                      </option>
                    ))}
                  </select>
                  <select
                    value={step.event}
                    onChange={(e) => {
                      const steps = [...currentMacro.steps];
                      steps[sIdx] = { ...step, event: e.target.value as MacroEvent };
                      updateMacro({ steps });
                    }}
                    className={`rounded border border-white/10 bg-[#16191D] px-2 py-1 text-xs font-medium ${
                      step.event === 'press' ? 'text-emerald-400' : 'text-amber-300'
                    }`}
                  >
                    <option value="press">Press</option>
                    <option value="release">Release</option>
                  </select>
                  <div className="ml-auto flex items-center gap-1.5 text-xs text-zinc-400">
                    <span>Delay</span>
                    <input
                      type="number"
                      min={0}
                      max={65535}
                      value={step.delay}
                      onChange={(e) => {
                        const steps = [...currentMacro.steps];
                        steps[sIdx] = { ...step, delay: Math.max(0, Number(e.target.value)) };
                        updateMacro({ steps });
                      }}
                      className="w-16 rounded border border-white/10 bg-[#16191D] px-2 py-1 text-right text-xs text-white"
                    />
                    <span>ms</span>
                  </div>
                  <button
                    onClick={() =>
                      updateMacro({ steps: currentMacro.steps.filter((_, i) => i !== sIdx) })
                    }
                    className="text-zinc-500 hover:text-rose-400"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </>
        )}
      </div>
    </div>
  );
};
