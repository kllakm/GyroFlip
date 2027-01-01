import React, { useEffect, useRef } from 'react';
import { Vibrate } from 'lucide-react';
import { api } from '../api';
import type {
  DeviceCapabilities,
  GripMotor,
  ProfileDto,
  TriggerGear,
  TriggerHapticModes,
} from '../types';

interface Props {
  profile: ProfileDto;
  capabilities: DeviceCapabilities;
  triggerHaptics: TriggerHapticModes | null;
  onToggleTriggerHaptic: (side: 'left' | 'right', enabled: boolean) => void | Promise<void>;
  onChange: (next: ProfileDto) => void;
}

export const VibrationView: React.FC<Props> = ({
  profile,
  capabilities,
  triggerHaptics,
  onToggleTriggerHaptic,
  onChange,
}) => {
  const gv = profile.gripVibration;
  const tv = profile.triggerVibration;
  const isGpa6 = capabilities.dialect === 'gpa6';
  const pulseTimersRef = useRef<number[]>([]);

  const clearPulseTimers = () => {
    for (const id of pulseTimersRef.current) {
      window.clearTimeout(id);
    }
    pulseTimersRef.current = [];
  };

  useEffect(() => {
    return () => {
      clearPulseTimers();
    };
  }, []);

  const pulse = (gl: number, gr: number, tl: number, tr: number) => {
    clearPulseTimers();
    if (isGpa6) {
      // Refresh every 80 ms to beat stock 7.2.x HOLD_TICKS (~100 ms) timeout.
      for (const delay of [0, 80, 160, 240]) {
        const id = window.setTimeout(() => {
          api.rumbleTest(gl, gr, tl, tr).catch(() => {});
        }, delay);
        pulseTimersRef.current.push(id);
      }
      const stopId = window.setTimeout(() => {
        api.rumbleTest(0, 0, 0, 0).catch(() => {});
      }, 340);
      pulseTimersRef.current.push(stopId);
    } else {
      api.rumbleTest(gl, gr, tl, tr).catch(() => {});
      const stopId = window.setTimeout(() => {
        api.rumbleTest(0, 0, 0, 0).catch(() => {});
      }, 350);
      pulseTimersRef.current.push(stopId);
    }
  };

  const ltWaveOn = (triggerHaptics?.leftMode ?? 0) === 2;
  const rtWaveOn = (triggerHaptics?.rightMode ?? 0) === 2;

  const renderMotorCard = (
    title: string,
    motor: GripMotor,
    onUpdate: (m: GripMotor) => void
  ) => (
    <div className="os-card flex flex-1 flex-col gap-3 rounded-2xl p-4">
      <div className="flex items-center justify-between">
        <h3 className="text-base font-semibold text-white">{title}</h3>
        <button
          onClick={() => onUpdate({ ...motor, enabled: !motor.enabled })}
          className={`h-5 w-10 rounded-full p-0.5 transition ${
            motor.enabled ? 'bg-[#1E90FF]' : 'bg-white/15'
          }`}
        >
          <div
            className={`h-4 w-4 rounded-full bg-white transition-transform ${
              motor.enabled ? 'translate-x-5' : 'translate-x-0'
            }`}
          />
        </button>
      </div>
      <div className={`flex flex-col gap-3 ${motor.enabled ? '' : 'opacity-45 pointer-events-none'}`}>
        {(
          [
            ['Minimum Strength', 'minimum', 255],
            ['Maximum Strength', 'maximum', 255],
            ['Gain / Scale', 'scale', 255],
          ] as const
        ).map(([label, field, max]) => (
          <div key={field} className="flex flex-col gap-1">
            <div className="flex justify-between text-xs text-zinc-400">
              <span>{label}</span>
              <span className="font-semibold text-white">{motor[field]}</span>
            </div>
            <input
              type="range"
              min={0}
              max={max}
              value={motor[field]}
              onChange={(e) => onUpdate({ ...motor, [field]: Number(e.target.value) })}
            />
          </div>
        ))}
      </div>
    </div>
  );

  const renderTriggerCard = (
    title: string,
    side: 'left' | 'right',
    gear: TriggerGear,
    waveEnabled: boolean,
    onUpdate: (g: TriggerGear) => void
  ) => {
    const fields: readonly (readonly [string, keyof TriggerGear, number])[] = isGpa6
      ? [
          ['Minimum Strength', 'minimum', 255],
          ['Maximum Strength', 'maximum', 255],
        ]
      : [
          ['Minimum Strength', 'minimum', 255],
          ['Maximum Strength', 'maximum', 255],
          ['Gain / Scale', 'scale', 255],
        ];

    return (
      <div className="os-card flex flex-1 flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center justify-between">
          <div>
            <h3 className="text-base font-semibold text-white">{title}</h3>
            {isGpa6 && (
              <p className="text-[11px] text-zinc-400">
                Follow Rumble (Wave) · {waveEnabled ? 'Active' : 'Off'}
              </p>
            )}
          </div>
          {isGpa6 && (
            <button
              onClick={() => onToggleTriggerHaptic(side, !waveEnabled)}
              className={`h-5 w-10 rounded-full p-0.5 transition ${
                waveEnabled ? 'bg-[#1E90FF]' : 'bg-white/15'
              }`}
              title={`Toggle ${title} Follow Rumble (applies immediately)`}
            >
              <div
                className={`h-4 w-4 rounded-full bg-white transition-transform ${
                  waveEnabled ? 'translate-x-5' : 'translate-x-0'
                }`}
              />
            </button>
          )}
        </div>
        <div className="flex flex-col gap-3">
          {fields.map(([label, field, max]) => (
            <div key={field} className="flex flex-col gap-1">
              <div className="flex justify-between text-xs text-zinc-400">
                <span>{label}</span>
                <span className="font-semibold text-white">{gear[field]}</span>
              </div>
              <input
                type="range"
                min={0}
                max={max}
                value={gear[field]}
                onChange={(e) => onUpdate({ ...gear, [field]: Number(e.target.value) })}
              />
            </div>
          ))}
        </div>
      </div>
    );
  };

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto pr-1">
      <div className="os-card flex items-center justify-between rounded-2xl p-4">
        <div>
          <h2 className="text-base font-semibold text-white">Grip Vibration</h2>
          <p className="text-xs text-zinc-400">Master toggle and intensity tuning for the left and right grip motors</p>
        </div>
        <button
          onClick={() => onChange({ ...profile, gripVibration: { ...gv, enabled: !gv.enabled } })}
          className={`h-6 w-12 rounded-full p-0.5 transition ${
            gv.enabled ? 'bg-[#1E90FF]' : 'bg-white/15'
          }`}
        >
          <div
            className={`h-5 w-5 rounded-full bg-white transition-transform ${
              gv.enabled ? 'translate-x-6' : 'translate-x-0'
            }`}
          />
        </button>
      </div>

      <div className={`flex gap-4 ${gv.enabled ? '' : 'opacity-45 pointer-events-none'}`}>
        {renderMotorCard('Left Grip Motor', gv.left, (m) =>
          onChange({ ...profile, gripVibration: { ...gv, left: m } })
        )}
        {renderMotorCard('Right Grip Motor', gv.right, (m) =>
          onChange({ ...profile, gripVibration: { ...gv, right: m } })
        )}
      </div>

      <div className="os-card flex items-center justify-between rounded-2xl p-4">
        <div>
          <h2 className="text-base font-semibold text-white">Trigger Vibration</h2>
          <p className="text-xs text-zinc-400">
            {isGpa6
              ? 'Follow Rumble (Wave) mode toggles apply immediately via controller firmware (0x53)'
              : 'Master toggle and intensity tuning for the left and right impulse triggers'}
          </p>
        </div>
        {!isGpa6 && (
          <button
            onClick={() => onChange({ ...profile, triggerVibration: { ...tv, enabled: !tv.enabled } })}
            className={`h-6 w-12 rounded-full p-0.5 transition ${
              tv.enabled ? 'bg-[#1E90FF]' : 'bg-white/15'
            }`}
          >
            <div
              className={`h-5 w-5 rounded-full bg-white transition-transform ${
                tv.enabled ? 'translate-x-6' : 'translate-x-0'
              }`}
            />
          </button>
        )}
      </div>

      <div className={`flex gap-4 ${!isGpa6 && !tv.enabled ? 'opacity-45 pointer-events-none' : ''}`}>
        {renderTriggerCard('Left Trigger (LT)', 'left', tv.left, ltWaveOn, (g) =>
          onChange({ ...profile, triggerVibration: { ...tv, left: g } })
        )}
        {renderTriggerCard('Right Trigger (RT)', 'right', tv.right, rtWaveOn, (g) =>
          onChange({ ...profile, triggerVibration: { ...tv, right: g } })
        )}
      </div>

      <div className="os-card flex flex-col gap-3 rounded-2xl p-4">
        <div className="flex items-center gap-2 text-sm font-semibold text-white">
          <Vibrate className="h-4 w-4 text-[#1E90FF]" /> Live Rumble Test (350 ms pulse)
        </div>
        {isGpa6 && (
          <p className="text-xs text-zinc-400">
            On official 7.2.x firmware, triggers follow grip rumble when set to <strong className="text-zinc-200">Follow Rumble (Wave)</strong> and lightly pulled.
          </p>
        )}
        <div className="grid grid-cols-5 gap-2">
          <button onClick={() => pulse(200, 0, 0, 0)} className="os-btn-ghost rounded-xl py-2.5 text-xs font-medium">
            Left Grip
          </button>
          <button onClick={() => pulse(0, 200, 0, 0)} className="os-btn-ghost rounded-xl py-2.5 text-xs font-medium">
            Right Grip
          </button>
          <button
            onClick={() => (isGpa6 ? pulse(200, 0, 200, 0) : pulse(0, 0, 200, 0))}
            className="os-btn-ghost rounded-xl py-2.5 text-xs font-medium"
          >
            Left Trigger
          </button>
          <button
            onClick={() => (isGpa6 ? pulse(0, 200, 0, 200) : pulse(0, 0, 0, 200))}
            className="os-btn-ghost rounded-xl py-2.5 text-xs font-medium"
          >
            Right Trigger
          </button>
          <button
            onClick={() => pulse(180, 180, 180, 180)}
            className="os-btn-primary rounded-xl py-2.5 text-xs font-semibold"
          >
            All Motors
          </button>
        </div>
      </div>
    </div>
  );
};
