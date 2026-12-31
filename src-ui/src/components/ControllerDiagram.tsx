import React from 'react';
import { ActivationInput } from '../types';
import vader5ProImg from '../assets/vader5pro.png';

interface ControllerDiagramProps {
  selected: ActivationInput;
  focused?: ActivationInput | null;
  showFocusRing?: boolean;
  onSelect: (input: ActivationInput) => void;
  onToggleAlways: () => void;
}

interface CalloutDef {
  id: ActivationInput;
  label: string;
  x: number;
  y: number;
  targetX: number;
  targetY: number;
  shape: 'trigger-left' | 'trigger-right' | 'bumper-left' | 'bumper-right' | 'stick' | 'paddle-left' | 'paddle-right';
}

const CALLOUTS: CalloutDef[] = [
  { id: 'lt', label: 'LT', x: 188, y: 42, targetX: 266, targetY: 104, shape: 'trigger-left' },
  { id: 'rt', label: 'RT', x: 512, y: 42, targetX: 434, targetY: 104, shape: 'trigger-right' },
  { id: 'lb', label: 'LB', x: 205, y: 98, targetX: 256, targetY: 115, shape: 'bumper-left' },
  { id: 'rb', label: 'RB', x: 495, y: 98, targetX: 444, targetY: 115, shape: 'bumper-right' },
  { id: 'l3', label: 'L3', x: 74, y: 185, targetX: 263, targetY: 170, shape: 'stick' },
  { id: 'r3', label: 'R3', x: 626, y: 185, targetX: 385, targetY: 215, shape: 'stick' },
  { id: 'm2', label: 'M2', x: 298, y: 358, targetX: 298, targetY: 274, shape: 'paddle-left' },
  { id: 'm1', label: 'M1', x: 402, y: 358, targetX: 402, targetY: 274, shape: 'paddle-right' },
];

export const ControllerDiagram: React.FC<ControllerDiagramProps> = ({
  selected,
  focused,
  showFocusRing,
  onSelect,
  onToggleAlways,
}) => {
  return (
    <div className="relative flex flex-col items-center justify-center w-full max-w-[min(860px,64vw)] mx-auto">
      <svg
        viewBox="0 0 700 390"
        className="w-full h-auto max-h-[min(540px,56vh)] overflow-visible drop-shadow-[0_20px_35px_rgba(0,0,0,0.65)]"
      >
        <defs>
          <linearGradient id="bodyGrad" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stopColor="#353942" />
            <stop offset="45%" stopColor="#262A31" />
            <stop offset="100%" stopColor="#1B1E24" />
          </linearGradient>
          <linearGradient id="gripGrad" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stopColor="#23272E" />
            <stop offset="100%" stopColor="#16181D" />
          </linearGradient>
          <filter id="blueGlow" x="-30%" y="-30%" width="160%" height="160%">
            <feGaussianBlur stdDeviation="3.5" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {/* Vader 5 Pro PNG */}
        <image
          href={vader5ProImg}
          x="190"
          y="45"
          width="320"
          height="320"
          preserveAspectRatio="xMidYMid meet"
        />

        {/* Dotted lead lines rendered in front of controller silhouette */}
        {CALLOUTS.map((c) => {
          const isActive = selected === c.id;
          return (
            <line
              key={`line-${c.id}`}
              x1={c.x}
              y1={c.y}
              x2={c.targetX}
              y2={c.targetY}
              stroke={isActive ? '#1E90FF' : '#535A65'}
              strokeWidth={isActive ? 1.6 : 1.1}
              strokeDasharray="2.5 4.5"
              opacity={isActive ? 0.95 : 0.65}
            />
          );
        })}

        {/* Interactive Radial Callout Buttons */}
        {CALLOUTS.map((c) => {
          const isActive = selected === c.id;
          const isFocused = Boolean(showFocusRing && focused === c.id);
          const stroke = isActive ? '#1E90FF' : isFocused ? '#EAECEF' : '#5E6572';
          const fill = isActive
            ? 'rgba(30, 144, 255, 0.16)'
            : isFocused
            ? 'rgba(234, 236, 239, 0.10)'
            : 'rgba(27, 30, 35, 0.72)';
          const textColor = isActive ? '#298CFF' : isFocused ? '#EAECEF' : '#9CA3AF';

          return (
            <g
              key={c.id}
              transform={`translate(${c.x}, ${c.y})`}
              onClick={() => onSelect(c.id)}
              className="cursor-pointer group"
            >
              {/* Small blue triangle indicator when active */}
              {isActive && (
                <polygon
                  points="-34,-4 -26,0 -34,4"
                  fill="#1E90FF"
                  filter="url(#blueGlow)"
                />
              )}

              {c.shape === 'stick' ? (
                <circle
                  cx="0"
                  cy="0"
                  r="19"
                  fill={fill}
                  stroke={stroke}
                  strokeWidth={isActive ? 1.8 : 1.2}
                />
              ) : c.shape === 'bumper-left' || c.shape === 'bumper-right' ? (
                <rect
                  x="-24"
                  y="-12"
                  width="48"
                  height="24"
                  rx="7"
                  fill={fill}
                  stroke={stroke}
                  strokeWidth={isActive ? 1.8 : 1.2}
                />
              ) : c.shape === 'trigger-left' || c.shape === 'trigger-right' ? (
                <path
                  d="M -18 -13 L 18 -13 L 14 13 L -14 13 Z"
                  fill={fill}
                  stroke={stroke}
                  strokeWidth={isActive ? 1.8 : 1.2}
                  strokeLinejoin="round"
                />
              ) : (
                <rect
                  x="-22"
                  y="-13"
                  width="44"
                  height="26"
                  rx="6"
                  fill={fill}
                  stroke={stroke}
                  strokeWidth={isActive ? 1.8 : 1.2}
                />
              )}

              <text
                x="0"
                y="4.5"
                textAnchor="middle"
                fill={textColor}
                fontSize="12.5"
                fontWeight={isActive ? '700' : '500'}
                className="transition-colors group-hover:fill-[#EAECEF]"
              >
                {c.label}
              </text>
            </g>
          );
        })}
      </svg>

      {/* Always Active Toggle Switch (borderless) */}
      <button
        type="button"
        role="switch"
        aria-checked={selected === 'always'}
        onClick={onToggleAlways}
        className={`mt-1 px-2.5 py-1 rounded-lg text-xs font-medium transition-colors cursor-pointer flex items-center gap-3 ${
          selected === 'always'
            ? 'text-[#EAECEF]'
            : showFocusRing && focused === 'always'
            ? 'text-[#EAECEF] ring-2 ring-[#1E90FF] bg-white/10'
            : 'text-[#7F8691] hover:text-[#EAECEF]'
        }`}
      >
        <span>Always Active (No Trigger Required)</span>
        <span
          className={`relative inline-flex h-4 w-8 shrink-0 items-center rounded-full transition-colors ${
            selected === 'always' ? 'bg-[#1E90FF]' : 'bg-[#2A2E35]'
          }`}
        >
          <span
            className={`inline-block h-3 w-3 rounded-full bg-white shadow transition-transform ${selected === 'always' ? 'translate-x-4' : 'translate-x-0.5'
              }`}
          />
        </span>
      </button>
    </div>
  );
};
