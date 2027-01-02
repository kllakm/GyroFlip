import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  BookmarkPlus,
  Copy,
  Download,
  Edit2,
  Eye,
  FolderOpen,
  GripVertical,
  Layers,
  Search,
  Trash2,
  Upload,
  X,
  Zap,
} from 'lucide-react';
import { api } from '../api';
import vaderFront from '../assets/vader5pro-front.png';
import vaderMapping from '../assets/vader5pro-mapping.png';
import { BTN_OVERLAYS } from '../assets/btn-overlays/manifest';
import {
  KEY_LABELS,
  type ButtonBinding,
  type ControllerKey,
  type DeviceStateDto,
  type LibraryEntryDto,
  type ProfileDto,
} from '../types';

interface Props {
  device: DeviceStateDto;
  draft: ProfileDto;
  onClose: () => void;
  onStateUpdate: (st: DeviceStateDto) => void;
  notify: (msg: string, kind?: 'ok' | 'err') => void;
}

type DragPayload =
  | { source: 'library'; id: string }
  | { source: 'onboard'; index: number };

const LAYER_ACCENTS = [
  { name: 'Base', hex: '#1E90FF', glow: 'rgba(30,144,255,0.6)', soft: 'rgba(30,144,255,0.16)', text: '#7FC4FF', hue: '' },
  { name: 'Shift 1', hex: '#8B5CF6', glow: 'rgba(139,92,246,0.6)', soft: 'rgba(139,92,246,0.16)', text: '#C4B5FD', hue: 'hue-rotate(50deg) saturate(1.25)' },
  { name: 'Shift 2', hex: '#F59E0B', glow: 'rgba(245,158,11,0.6)', soft: 'rgba(245,158,11,0.16)', text: '#FCD34D', hue: 'hue-rotate(175deg) saturate(1.3)' },
  { name: 'Shift 3', hex: '#10B981', glow: 'rgba(16,185,129,0.6)', soft: 'rgba(16,185,129,0.16)', text: '#6EE7B7', hue: 'hue-rotate(-55deg) saturate(1.2)' },
];

const LEFT_ANCHOR_KEYS = new Set<ControllerKey>(['l3', 'up', 'left', 'right', 'down', 'r3', 'lt', 'lb', 'm2', 'm4']);
const RIGHT_ANCHOR_KEYS = new Set<ControllerKey>(['x', 'y', 'b', 'a', 'z', 'c', 'rt', 'rb', 'm1', 'm3']);

function isCustomBinding(b: ButtonBinding | undefined): boolean {
  if (!b) return false;
  return b.action.kind !== 'standard' || b.turbo !== null;
}

function shortActionLabel(b: ButtonBinding | undefined): string {
  if (!b) return '';
  if (b.action.kind === 'remap') return KEY_LABELS[b.action.value] ?? b.action.value.toUpperCase();
  if (b.action.kind === 'macro') return 'Macro';
  if (b.action.kind === 'keyboardMouse') return 'PC Key';
  if (b.action.kind === 'shiftLayer') {
    return `${b.action.value.mode === 'toggle' ? 'Tog' : 'Hold'} S${b.action.value.layer}`;
  }
  if (b.turbo) return 'Turbo';
  return '';
}

function profileSummary(p: ProfileDto): string {
  const parts: string[] = [];
  const remaps = Object.values(p.bindings).filter(isCustomBinding).length;
  if (remaps > 0) parts.push(`${remaps} custom btn${remaps === 1 ? '' : 's'}`);
  const layers = p.shiftLayers?.length ?? 0;
  if (layers > 0) parts.push(`${layers} shift${layers === 1 ? '' : 's'}`);
  if (p.gyro.target === 'rightStick') parts.push('Gyro→RS');
  else if (p.gyro.target === 'leftStick') parts.push('Gyro→LS');
  else if (p.gyro.target === 'mouse') parts.push('Gyro→Mouse');
  return parts.length > 0 ? parts.join(' · ') : 'Default layout';
}

function formatDate(unixStr: string): string {
  const sec = Number(unixStr);
  if (!Number.isFinite(sec) || sec <= 0) return '';
  const d = new Date(sec * 1000);
  return d.toLocaleDateString(undefined, { month: 'short', day: 'numeric', year: 'numeric' });
}

interface PreviewModalProps {
  name: string;
  isXmul: boolean;
  profile: ProfileDto;
  onClose: () => void;
}

const ProfilePreviewModal: React.FC<PreviewModalProps> = ({
  name,
  isXmul,
  profile,
  onClose,
}) => {
  const [layerIdx, setLayerIdx] = useState(0);
  const shiftLayers = profile.shiftLayers ?? [];
  const accent = LAYER_ACCENTS[layerIdx] ?? LAYER_ACCENTS[0];
  const bindings: Partial<Record<ControllerKey, ButtonBinding>> =
    layerIdx === 0 ? profile.bindings : (shiftLayers[layerIdx - 1] ?? {});

  const customList = useMemo(() => {
    const rows: { key: ControllerKey; label: string; turbo: boolean }[] = [];
    for (const [k, b] of Object.entries(bindings) as [ControllerKey, ButtonBinding][]) {
      if (!isCustomBinding(b)) continue;
      rows.push({
        key: k,
        label: shortActionLabel(b),
        turbo: b.turbo !== null,
      });
    }
    return rows;
  }, [bindings]);

  const gyroLabel =
    profile.gyro.target === 'rightStick'
      ? 'Right Stick'
      : profile.gyro.target === 'leftStick'
        ? 'Left Stick'
        : profile.gyro.target === 'mouse'
          ? 'Mouse'
          : 'Off';

  return (
    <div
      className="fixed inset-0 z-[60] flex items-center justify-center bg-black/75 backdrop-blur-sm p-4"
      onClick={(e) => {
        e.stopPropagation();
        onClose();
      }}
    >
      <div
        className="os-card flex h-[610px] max-h-[88vh] w-[860px] max-w-[94vw] flex-col overflow-hidden rounded-2xl border border-white/15 bg-[#15181D]/98 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex shrink-0 items-center justify-between gap-3 border-b border-white/8 px-5 py-3">
          <div className="flex min-w-0 items-center gap-2.5">
            <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[#1E90FF]/18 text-[#7FC4FF]">
              <Eye className="h-4 w-4" />
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <h3 className="truncate text-sm font-semibold text-white">{name}</h3>
                <span
                  className={`rounded px-1.5 py-0.5 text-[9px] font-semibold ${
                    isXmul ? 'bg-[#1E90FF]/20 text-[#7FC4FF]' : 'bg-white/10 text-zinc-300'
                  }`}
                >
                  {isXmul ? '7.2.x XMUL' : '7.1.x Legacy'}
                </span>
              </div>
              <p className="text-[11px] text-zinc-400">
                Read-only mapping preview — {customList.length} custom assignment
                {customList.length === 1 ? '' : 's'} on {accent.name}
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2 shrink-0">
            {shiftLayers.length > 0 && (
              <div className="flex items-center gap-1 rounded-lg border border-white/10 bg-[#101216] p-1">
                <Layers className="mx-1 h-3.5 w-3.5 text-zinc-500" />
                {[0, ...shiftLayers.map((_, i) => i + 1)].map((lIdx) => {
                  const lAcc = LAYER_ACCENTS[lIdx] ?? LAYER_ACCENTS[0];
                  const active = layerIdx === lIdx;
                  return (
                    <button
                      key={lIdx}
                      onClick={() => setLayerIdx(lIdx)}
                      style={
                        active
                          ? { backgroundColor: lAcc.hex, boxShadow: `0 0 10px ${lAcc.glow}` }
                          : undefined
                      }
                      className={`rounded px-2 py-0.5 text-[10px] font-medium transition ${
                        active ? 'text-white' : 'text-zinc-400 hover:text-zinc-200'
                      }`}
                    >
                      {lAcc.name}
                    </button>
                  );
                })}
              </div>
            )}
            <button
              onClick={onClose}
              className="flex h-8 w-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-white/8 hover:text-white"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Controller Mapping Preview Stage */}
        <div
          className="relative flex w-full flex-1 items-center justify-center min-h-0 px-8 py-4"
          style={{ containerType: 'size' }}
        >
          {/* View / Menu indicator chips in top-right if customized */}
          {(['select', 'start'] as ControllerKey[]).some((k) => isCustomBinding(bindings[k])) && (
            <div className="absolute right-5 top-3 flex items-center gap-1.5">
              {(['select', 'start'] as ControllerKey[]).map((k) => {
                const b = bindings[k];
                if (!isCustomBinding(b)) return null;
                return (
                  <span
                    key={k}
                    style={{
                      borderColor: `${accent.hex}80`,
                      backgroundColor: accent.soft,
                      color: accent.text,
                    }}
                    className="flex items-center gap-1 rounded-md border px-2 py-0.5 text-[10px] font-semibold"
                  >
                    {KEY_LABELS[k]} → {shortActionLabel(b)}
                    {b?.turbo && <Zap className="h-2.5 w-2.5" />}
                  </span>
                );
              })}
            </div>
          )}

          <div
            className="relative select-none"
            style={{
              width: 'min(92cqw, calc(96cqh * 1.6), 720px)',
              height: 'min(96cqh, calc(92cqw / 1.6), 450px)',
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
              className="pointer-events-none absolute inset-0 h-full w-full object-contain opacity-85"
            />

            {BTN_OVERLAYS.map((ov) => {
              const b = bindings[ov.key];
              if (!isCustomBinding(b)) return null;
              const targetText = shortActionLabel(b);
              const isLeftAnchor = LEFT_ANCHOR_KEYS.has(ov.key);
              const isRightAnchor = RIGHT_ANCHOR_KEYS.has(ov.key);

              const badgePosStyle: React.CSSProperties = isLeftAnchor
                ? { right: 'calc(100% + 6px)', top: '50%', transform: 'translateY(-50%)' }
                : isRightAnchor
                  ? { left: 'calc(100% + 6px)', top: '50%', transform: 'translateY(-50%)' }
                  : { left: '50%', bottom: 'calc(100% + 4px)', transform: 'translateX(-50%)' };

              return (
                <div
                  key={ov.key}
                  style={{
                    left: `${ov.left}%`,
                    top: `${ov.top}%`,
                    width: `${ov.width}%`,
                    height: `${ov.height}%`,
                  }}
                  className="pointer-events-none absolute"
                >
                  <img
                    src={ov.src}
                    alt=""
                    draggable={false}
                    className="h-full w-full object-fill"
                    style={{
                      filter: `${accent.hue} drop-shadow(0 0 8px ${accent.glow})`.trim(),
                    }}
                  />
                  <span
                    style={{
                      ...badgePosStyle,
                      backgroundColor: 'rgba(16, 20, 26, 0.94)',
                      borderColor: `${accent.hex}B0`,
                      color: '#FFFFFF',
                      boxShadow: `0 0 10px ${accent.glow}`,
                    }}
                    className="absolute z-10 flex items-center gap-0.5 whitespace-nowrap rounded-md border px-1.5 py-0.5 text-[10px] font-bold leading-none"
                  >
                    {targetText}
                    {b?.turbo && <Zap className="h-2.5 w-2.5 text-amber-300" />}
                  </span>
                </div>
              );
            })}
          </div>
        </div>

        {/* Bottom Summary & Stats */}
        <div className="flex shrink-0 items-center justify-between gap-4 border-t border-white/8 bg-black/20 px-5 py-3">
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            {customList.length === 0 ? (
              <span className="text-[11px] text-zinc-500">
                All buttons use standard defaults on {accent.name}.
              </span>
            ) : (
              customList.map((row) => (
                <span
                  key={row.key}
                  style={{
                    borderColor: `${accent.hex}55`,
                    backgroundColor: accent.soft,
                    color: accent.text,
                  }}
                  className="flex items-center gap-1 rounded-md border px-2 py-0.5 text-[10px] font-semibold"
                >
                  <span className="text-zinc-300">{KEY_LABELS[row.key]}</span>
                  <span className="text-zinc-500">→</span>
                  <span className="text-white">{row.label}</span>
                  {row.turbo && <Zap className="h-2.5 w-2.5 text-amber-300" />}
                </span>
              ))
            )}
          </div>

          <div className="flex shrink-0 items-center gap-2 text-[10px] text-zinc-400">
            <span className="rounded bg-white/6 px-2 py-1">
              LS DZ <strong className="text-zinc-200">{profile.leftStick.dead_zone}%</strong>
            </span>
            <span className="rounded bg-white/6 px-2 py-1">
              RS DZ <strong className="text-zinc-200">{profile.rightStick.dead_zone}%</strong>
            </span>
            <span className="rounded bg-white/6 px-2 py-1">
              Gyro <strong className="text-zinc-200">{gyroLabel}</strong>
            </span>
            <span className="rounded bg-white/6 px-2 py-1">
              LED <strong className="capitalize text-zinc-200">{profile.lighting.effect}</strong>
            </span>
          </div>
        </div>
      </div>
    </div>
  );
};

export const ProfileManagerModal: React.FC<Props> = ({
  device,
  draft,
  onClose,
  onStateUpdate,
  notify,
}) => {
  const [library, setLibrary] = useState<LibraryEntryDto[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [query, setQuery] = useState('');
  const [drag, setDrag] = useState<DragPayload | null>(null);
  const dragRef = useRef<DragPayload | null>(null);
  const [hoverSlot, setHoverSlot] = useState<number | null>(null);
  const [hoverLib, setHoverLib] = useState(false);
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameText, setRenameText] = useState('');
  const [previewTarget, setPreviewTarget] = useState<{
    name: string;
    isXmul: boolean;
    profile: ProfileDto;
  } | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const isGpa6 = device.capabilities.dialect === 'gpa6';

  const loadLibrary = async () => {
    try {
      const items = await api.listLibrary();
      setLibrary(items);
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    loadLibrary();
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      if (previewTarget) {
        setPreviewTarget(null);
      } else if (!renamingId) {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [onClose, renamingId, previewTarget]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return library;
    return library.filter((item) => item.name.toLowerCase().includes(q));
  }, [library, query]);

  const beginDrag = (e: React.DragEvent, payload: DragPayload) => {
    e.dataTransfer.effectAllowed = 'move';
    try {
      e.dataTransfer.setData('text/plain', JSON.stringify(payload));
    } catch {
      // ignore if restricted
    }
    dragRef.current = payload;
    setDrag(payload);
  };

  const endDrag = () => {
    dragRef.current = null;
    setDrag(null);
    setHoverSlot(null);
    setHoverLib(false);
  };

  const resolveDrag = (e: React.DragEvent): DragPayload | null => {
    if (dragRef.current) return dragRef.current;
    try {
      const raw = e.dataTransfer.getData('text/plain');
      if (raw) {
        const parsed = JSON.parse(raw) as DragPayload;
        if (parsed && (parsed.source === 'library' || parsed.source === 'onboard')) {
          return parsed;
        }
      }
    } catch {
      // ignore malformed payload
    }
    return drag;
  };

  const handleSwapIntoSlot = async (libraryId: string, slotIdx: number) => {
    if (busy) return;
    setBusy(true);
    try {
      const res = await api.swapLibraryIntoSlot(libraryId, slotIdx, true);
      onStateUpdate(res.device);
      setLibrary(res.library);
      const msg = res.archivedDisplaced
        ? `Loaded into Slot ${slotIdx + 1} · auto-saved "${res.archivedDisplaced}" to Local`
        : `Loaded into Slot ${slotIdx + 1}`;
      notify(msg, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setBusy(false);
    }
  };

  const handleSwapOnboard = async (fromIdx: number, toIdx: number) => {
    if (busy || fromIdx === toIdx) return;
    setBusy(true);
    try {
      const next = await api.swapOnboardSlots(fromIdx, toIdx);
      onStateUpdate(next);
      notify(`Swapped Slot ${fromIdx + 1} ↔ Slot ${toIdx + 1}`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setBusy(false);
    }
  };

  const handleSaveSlotToLocal = async (slotIdx: number) => {
    if (busy) return;
    setBusy(true);
    try {
      const name = device.profiles.find((p) => p.index === slotIdx)?.name;
      const entry = await api.saveToLibrary(slotIdx, name);
      await loadLibrary();
      notify(`Saved "${entry.name}" to Local Library`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setBusy(false);
    }
  };

  const handleSaveDraftToLocal = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const entry = await api.saveDraftToLibrary(draft, draft.name);
      await loadLibrary();
      notify(`Saved draft "${entry.name}" to Local Library`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    } finally {
      setBusy(false);
    }
  };

  const handlePreview = async (item: LibraryEntryDto) => {
    try {
      const profile = await api.previewLibraryEntry(item.id);
      setPreviewTarget({ name: item.name, isXmul: item.isXmul, profile });
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const handleRenameSubmit = async (id: string) => {
    const trimmed = renameText.trim();
    setRenamingId(null);
    if (!trimmed) return;
    try {
      const updated = await api.renameLibraryEntry(id, trimmed);
      setLibrary((prev) => prev.map((e) => (e.id === id ? updated : e)));
      notify(`Renamed to "${updated.name}"`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const handleExportAll = async () => {
    try {
      const savedPath = await api.exportLibraryBundle();
      if (savedPath) notify(`Exported library to ${savedPath}`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const handleExportOne = async (id: string) => {
    try {
      const savedPath = await api.exportLibraryBundle(id);
      if (savedPath) notify(`Exported profile to ${savedPath}`, 'ok');
    } catch (e) {
      notify(String(e), 'err');
    }
  };

  const handleImportFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const text = await file.text();
      const res = await api.importLibraryJson(text);
      setLibrary(res.library);
      notify(
        `Imported ${res.imported} profile${res.imported === 1 ? '' : 's'}${
          res.skipped > 0 ? `, skipped ${res.skipped} duplicate${res.skipped === 1 ? '' : 's'}` : ''
        }`,
        'ok'
      );
    } catch (err) {
      notify(String(err), 'err');
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4"
      onClick={onClose}
    >
      <div
        className="os-card flex h-[640px] max-h-[88vh] w-[920px] max-w-[94vw] flex-col overflow-hidden rounded-2xl border border-white/12 bg-[#181B20]/98 shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex shrink-0 items-center justify-between border-b border-white/8 px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-[#1E90FF]/18 text-[#7FC4FF]">
              <FolderOpen className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-semibold text-white">Profile Library &amp; Slot Manager</h2>
              <p className="text-[11px] text-zinc-400">
                Drag local profiles into onboard slots 1–4 — displaced slots are auto-archived if not yet saved
              </p>
            </div>
          </div>

          <div className="flex items-center gap-2">
            <input
              ref={fileInputRef}
              type="file"
              accept=".json,.ovprofile"
              onChange={handleImportFile}
              className="hidden"
            />
            <button
              onClick={() => fileInputRef.current?.click()}
              className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
            >
              <Upload className="h-3.5 w-3.5" /> Import
            </button>
            <button
              disabled={library.length === 0}
              onClick={handleExportAll}
              className="os-btn-ghost flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium"
              title="Export all local profiles into a single bundle file for another PC"
            >
              <Download className="h-3.5 w-3.5" /> Export All
            </button>
            <button
              onClick={onClose}
              className="ml-1 flex h-8 w-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-white/8 hover:text-white"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Two-Column Drag & Drop Workspace */}
        <div className="grid flex-1 grid-cols-[1fr_1.15fr] gap-4 overflow-hidden p-5 min-h-0">
          {/* Left: Onboard Slots 1-4 */}
          <div className="flex flex-col gap-2.5 overflow-y-auto pr-1 min-h-0">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                Onboard Slots (Controller)
              </span>
              <span className="rounded bg-white/6 px-1.5 py-0.5 text-[10px] font-medium text-zinc-300">
                {isGpa6 ? '7.2.x XMUL' : '7.1.x Legacy'}
              </span>
            </div>

            {device.profiles.map((p) => {
              const isActive = p.index === device.activeProfile;
              const isDropTarget = hoverSlot === p.index && (dragRef.current ?? drag) !== null;
              return (
                <div
                  key={p.index}
                  draggable
                  onDragStart={(e) => beginDrag(e, { source: 'onboard', index: p.index })}
                  onDragEnd={endDrag}
                  onDragOver={(e) => {
                    const active = dragRef.current ?? drag;
                    if (!active) return;
                    e.preventDefault();
                    e.dataTransfer.dropEffect = 'move';
                    setHoverSlot(p.index);
                  }}
                  onDragLeave={() => setHoverSlot((cur) => (cur === p.index ? null : cur))}
                  onDrop={(e) => {
                    e.preventDefault();
                    const payload = resolveDrag(e);
                    endDrag();
                    if (!payload) return;
                    if (payload.source === 'library') {
                      handleSwapIntoSlot(payload.id, p.index);
                    } else if (payload.source === 'onboard' && payload.index !== p.index) {
                      handleSwapOnboard(payload.index, p.index);
                    }
                  }}
                  className={`group flex cursor-grab items-center justify-between gap-3 rounded-xl border p-3.5 transition active:cursor-grabbing ${
                    isDropTarget
                      ? 'border-[#1E90FF] bg-[#1E90FF]/20 shadow-[0_0_20px_rgba(30,144,255,0.4)]'
                      : isActive
                        ? 'border-[#1E90FF]/45 bg-[#1E90FF]/10'
                        : 'border-white/8 bg-white/[0.03] hover:border-white/20'
                  }`}
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    <GripVertical className="h-4 w-4 shrink-0 text-zinc-600 group-hover:text-zinc-400" />
                    <div
                      className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-xs font-bold ${
                        isActive ? 'bg-[#1E90FF] text-white' : 'bg-white/8 text-zinc-300'
                      }`}
                    >
                      {p.index + 1}
                    </div>
                    <div className="min-w-0">
                      <div className="flex items-center gap-2">
                        <span className="truncate text-sm font-semibold text-white">
                          {p.name || `Profile ${p.index + 1}`}
                        </span>
                        {isActive && (
                          <span className="rounded bg-[#1E90FF]/25 px-1.5 py-0.5 text-[9px] font-semibold uppercase text-[#7FC4FF]">
                            Active
                          </span>
                        )}
                      </div>
                      <div className="truncate text-[11px] text-zinc-400">
                        {profileSummary(p)}
                      </div>
                    </div>
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      handleSaveSlotToLocal(p.index);
                    }}
                    disabled={busy}
                    className="os-btn-ghost shrink-0 rounded-lg px-2.5 py-1.5 text-[11px] font-medium"
                    title="Copy this onboard slot to Local Library"
                  >
                    Save Local
                  </button>
                </div>
              );
            })}

            <div className="mt-auto rounded-xl border border-white/6 bg-black/20 p-3 text-[11px] leading-relaxed text-zinc-400">
              <strong className="text-zinc-200">Tip:</strong> Drag between Slots 1–4 to reorder them,
              drag an onboard slot into the right panel to archive it, or drop a local profile onto any
              slot to swap it in.
            </div>
          </div>

          {/* Right: Local Profile Library */}
          <div
            onDragOver={(e) => {
              const active = dragRef.current ?? drag;
              if (active?.source === 'onboard') {
                e.preventDefault();
                e.dataTransfer.dropEffect = 'move';
                setHoverLib(true);
              }
            }}
            onDragLeave={() => setHoverLib(false)}
            onDrop={(e) => {
              e.preventDefault();
              const payload = resolveDrag(e);
              endDrag();
              if (payload?.source === 'onboard') {
                handleSaveSlotToLocal(payload.index);
              }
            }}
            className={`flex flex-col gap-2.5 rounded-xl border p-3.5 transition overflow-hidden min-h-0 ${
              hoverLib
                ? 'border-[#1E90FF] bg-[#1E90FF]/12 shadow-[0_0_20px_rgba(30,144,255,0.28)]'
                : 'border-white/8 bg-black/15'
            }`}
          >
            <div className="flex items-center justify-between gap-2 shrink-0">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                Local Library ({library.length})
              </span>
              <button
                onClick={handleSaveDraftToLocal}
                disabled={busy}
                className="os-btn-primary flex items-center gap-1.5 rounded-lg px-2.5 py-1 text-[11px] font-semibold"
              >
                <BookmarkPlus className="h-3.5 w-3.5" /> Save Current Draft
              </button>
            </div>

            <div className="relative shrink-0">
              <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-zinc-500" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search local profiles..."
                className="w-full rounded-lg border border-white/10 bg-[#14171C] py-1.5 pl-8 pr-3 text-xs text-white outline-none focus:border-[#1E90FF]"
              />
            </div>

            <div className="flex flex-1 flex-col gap-2 overflow-y-auto pr-1 min-h-0">
              {loading ? (
                <div className="py-10 text-center text-xs text-zinc-500">Loading library...</div>
              ) : filtered.length === 0 ? (
                <div className="flex flex-1 flex-col items-center justify-center gap-2 rounded-xl border border-dashed border-white/10 p-6 text-center text-xs text-zinc-500">
                  <FolderOpen className="h-7 w-7 opacity-40" />
                  <span>
                    {query
                      ? 'No local profiles match your search.'
                      : 'No local profiles saved yet. Save a draft or drag an onboard slot here.'}
                  </span>
                </div>
              ) : (
                filtered.map((item) => {
                  const compatible = item.isXmul === isGpa6;
                  const isRenaming = renamingId === item.id;
                  return (
                    <div
                      key={item.id}
                      draggable={!isRenaming && compatible}
                      onDragStart={(e) => beginDrag(e, { source: 'library', id: item.id })}
                      onDragEnd={endDrag}
                      className={`group flex items-center justify-between gap-2 rounded-xl border p-2.5 transition ${
                        compatible
                          ? 'cursor-grab border-white/8 bg-white/[0.03] hover:border-[#1E90FF]/45 active:cursor-grabbing'
                          : 'border-amber-500/20 bg-amber-500/5 opacity-75'
                      }`}
                    >
                      <div className="flex min-w-0 flex-1 items-center gap-2">
                        <GripVertical className="h-4 w-4 shrink-0 text-zinc-600 group-hover:text-zinc-400" />
                        <div className="min-w-0 flex-1">
                          {isRenaming ? (
                            <input
                              autoFocus
                              value={renameText}
                              onChange={(e) => setRenameText(e.target.value)}
                              onBlur={() => handleRenameSubmit(item.id)}
                              onKeyDown={(e) => {
                                if (e.key === 'Enter') handleRenameSubmit(item.id);
                                if (e.key === 'Escape') setRenamingId(null);
                              }}
                              className="w-full rounded border border-[#1E90FF] bg-[#14171C] px-1.5 py-0.5 text-xs text-white outline-none"
                            />
                          ) : (
                            <div className="truncate text-xs font-semibold text-white">
                              {item.name}
                            </div>
                          )}
                          <div className="flex items-center gap-1.5 text-[10px] text-zinc-400">
                            <span
                              className={`rounded px-1 py-0.2 ${
                                item.isXmul
                                  ? 'bg-[#1E90FF]/15 text-[#7FC4FF]'
                                  : 'bg-white/8 text-zinc-300'
                              }`}
                            >
                              {item.isXmul ? '7.2.x' : '7.1.x'}
                            </span>
                            {!compatible && <span className="text-amber-300">FW mismatch</span>}
                            <span>{formatDate(item.saved)}</span>
                          </div>
                        </div>
                      </div>

                      <div className="flex shrink-0 items-center gap-1">
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            handlePreview(item);
                          }}
                          title="Preview button mappings"
                          className="rounded-md p-1.5 text-zinc-300 hover:bg-[#1E90FF]/20 hover:text-[#7FC4FF]"
                        >
                          <Eye className="h-3.5 w-3.5" />
                        </button>
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            setRenamingId(item.id);
                            setRenameText(item.name);
                          }}
                          title="Rename"
                          className="rounded-md p-1.5 text-zinc-400 hover:bg-white/8 hover:text-white"
                        >
                          <Edit2 className="h-3 w-3" />
                        </button>
                        <button
                          onClick={async (e) => {
                            e.stopPropagation();
                            try {
                              await api.duplicateLibraryEntry(item.id);
                              await loadLibrary();
                            } catch (err) {
                              notify(String(err), 'err');
                            }
                          }}
                          title="Duplicate"
                          className="rounded-md p-1.5 text-zinc-400 hover:bg-white/8 hover:text-white"
                        >
                          <Copy className="h-3 w-3" />
                        </button>
                        <button
                          onClick={(e) => {
                            e.stopPropagation();
                            handleExportOne(item.id);
                          }}
                          title="Export single profile"
                          className="rounded-md p-1.5 text-zinc-400 hover:bg-white/8 hover:text-white"
                        >
                          <Download className="h-3 w-3" />
                        </button>
                        <button
                          onClick={async (e) => {
                            e.stopPropagation();
                            try {
                              await api.deleteFromLibrary(item.id);
                              setLibrary((prev) => prev.filter((en) => en.id !== item.id));
                              notify(`Deleted "${item.name}"`, 'ok');
                            } catch (err) {
                              notify(String(err), 'err');
                            }
                          }}
                          title="Delete"
                          className="rounded-md p-1.5 text-zinc-400 hover:bg-rose-500/15 hover:text-rose-300"
                        >
                          <Trash2 className="h-3 w-3" />
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </div>
      </div>

      {/* Nested Controller Mapping Preview Modal */}
      {previewTarget && (
        <ProfilePreviewModal
          name={previewTarget.name}
          isXmul={previewTarget.isXmul}
          profile={previewTarget.profile}
          onClose={() => setPreviewTarget(null)}
        />
      )}
    </div>
  );
};
