import React from 'react';
import { ActivationInput } from '../types';

interface ControllerDiagramProps {
  selected: ActivationInput;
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
  { id: 'lt', label: 'LT', x: 188, y: 42, targetX: 256, targetY: 112, shape: 'trigger-left' },
  { id: 'rt', label: 'RT', x: 512, y: 42, targetX: 444, targetY: 112, shape: 'trigger-right' },
  { id: 'lb', label: 'LB', x: 205, y: 98, targetX: 252, targetY: 128, shape: 'bumper-left' },
  { id: 'rb', label: 'RB', x: 495, y: 98, targetX: 448, targetY: 128, shape: 'bumper-right' },
  { id: 'l3', label: 'L3', x: 74, y: 185, targetX: 256, targetY: 185, shape: 'stick' },
  { id: 'r3', label: 'R3', x: 626, y: 185, targetX: 386, targetY: 232, shape: 'stick' },
  { id: 'm2', label: 'M2', x: 298, y: 358, targetX: 298, targetY: 274, shape: 'paddle-left' },
  { id: 'm1', label: 'M1', x: 402, y: 358, targetX: 402, targetY: 274, shape: 'paddle-right' },
];

export const ControllerDiagram: React.FC<ControllerDiagramProps> = ({
  selected,
  onSelect,
  onToggleAlways,
}) => {
  return (
    <div className="relative flex flex-col items-center justify-center w-full max-w-[700px] mx-auto">
      <svg
        viewBox="0 0 700 390"
        className="w-full h-auto max-h-[370px] overflow-visible drop-shadow-[0_20px_35px_rgba(0,0,0,0.65)]"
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

        {/* Dotted lead lines from callouts to controller */}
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
              opacity={isActive ? 0.95 : 0.6}
            />
          );
        })}

        {/* Vader 5 Pro Silhouette */}
        <g transform="translate(175, 92)">
          {/* Left & Right Bumpers */}
          <path
            d="M 55 24 Q 90 10 125 18 L 122 28 L 52 34 Z"
            fill="#1D2026"
            stroke="#3C424D"
            strokeWidth="1"
          />
          <path
            d="M 295 24 Q 260 10 225 18 L 228 28 L 298 34 Z"
            fill="#1D2026"
            stroke="#3C424D"
            strokeWidth="1"
          />

          {/* Main Controller Shell */}
          <path
            d="M 66 26
               C 110 14, 240 14, 284 26
               C 312 34, 330 68, 342 135
               C 351 182, 344 222, 320 228
               C 298 234, 276 208, 256 176
               C 242 158, 224 156, 175 156
               C 126 156, 108 158, 94 176
               C 74 208, 52 234, 30 228
               C 6 222, -1 182, 8 135
               C 20 68, 38 34, 66 26 Z"
            fill="url(#bodyGrad)"
            stroke="#434955"
            strokeWidth="1.2"
          />

          {/* Left & Right Textured Grips */}
          <path
            d="M 26 112 C 12 154, 12 204, 34 222 C 52 224, 68 202, 84 174 C 68 154, 52 128, 26 112 Z"
            fill="url(#gripGrad)"
            opacity="0.85"
          />
          <path
            d="M 324 112 C 338 154, 338 204, 316 222 C 298 224, 282 202, 266 174 C 282 154, 298 128, 324 112 Z"
            fill="url(#gripGrad)"
            opacity="0.85"
          />

          {/* Electric Blue Accent RGB Light Strip along bottom & grips */}
          <path
            d="M 32 214 Q 60 198 88 154 L 262 154 Q 290 198 318 214"
            fill="none"
            stroke="#1E90FF"
            strokeWidth="2.4"
            strokeLinecap="round"
            filter="url(#blueGlow)"
            opacity="0.92"
          />

          {/* Center Xbox / Home Button & Flydigi Wordmark */}
          <circle cx="175" cy="52" r="11" fill="#1C1F25" stroke="#4D5461" strokeWidth="1.2" />
          <path
            d="M 170 48 L 180 56 M 180 48 L 170 56"
            stroke="#EAECEF"
            strokeWidth="1.6"
            strokeLinecap="round"
            opacity="0.85"
          />
          <circle cx="152" cy="70" r="4.5" fill="#1A1D23" stroke="#3F4550" strokeWidth="1" />
          <circle cx="198" cy="70" r="4.5" fill="#1A1D23" stroke="#3F4550" strokeWidth="1" />
          <polygon points="175,66 170,74 180,74" fill="#1A1D23" stroke="#3F4550" strokeWidth="1" />
          <text
            x="175"
            y="144"
            textAnchor="middle"
            fill="#8E96A3"
            fontSize="8.5"
            letterSpacing="3.5"
            fontWeight="600"
          >
            FLYDIGI
          </text>

          {/* Left Thumbstick (with knurled silver ring) */}
          <circle cx="82" cy="86" r="22" fill="#1A1D22" stroke="#7A828F" strokeWidth="2.4" strokeDasharray="3 1.5" />
          <circle cx="82" cy="86" r="15" fill="#2A2F38" stroke="#4A515E" strokeWidth="1.2" />
          <circle cx="82" cy="86" r="10" fill="#1E2229" />

          {/* Octagonal D-Pad */}
          <g transform="translate(125, 126)">
            <circle cx="0" cy="0" r="20" fill="#181B20" stroke="#383E48" strokeWidth="1" />
            <path
              d="M -6 -16 L 6 -16 L 6 -6 L 16 -6 L 16 6 L 6 6 L 6 16 L -6 16 L -6 6 L -16 6 L -16 -6 L -6 -6 Z"
              fill="#2B303A"
              stroke="#464D59"
              strokeWidth="1"
            />
          </g>

          {/* Right Thumbstick (with knurled silver ring) */}
          <circle cx="212" cy="126" r="22" fill="#1A1D22" stroke="#7A828F" strokeWidth="2.4" strokeDasharray="3 1.5" />
          <circle cx="212" cy="126" r="15" fill="#2A2F38" stroke="#4A515E" strokeWidth="1.2" />
          <circle cx="212" cy="126" r="10" fill="#1E2229" />

          {/* ABXY Face Buttons + C & Z Extra Buttons */}
          <g fill="#262A33" stroke="#505866" strokeWidth="1.1" fontSize="8" fontWeight="600" textAnchor="middle">
            <circle cx="268" cy="64" r="9" />
            <text x="268" y="67" fill="#C8CDD6" stroke="none">Y</text>
            <circle cx="288" cy="83" r="9" />
            <text x="288" y="86" fill="#C8CDD6" stroke="none">B</text>
            <circle cx="248" cy="83" r="9" />
            <text x="248" y="86" fill="#C8CDD6" stroke="none">X</text>
            <circle cx="268" cy="102" r="9" />
            <text x="268" y="105" fill="#C8CDD6" stroke="none">A</text>

            {/* C and Z buttons */}
            <circle cx="250" cy="126" r="7.5" />
            <text x="250" y="129" fill="#9AA2AF" stroke="none" fontSize="7">C</text>
            <circle cx="272" cy="126" r="7.5" />
            <text x="272" y="129" fill="#9AA2AF" stroke="none" fontSize="7">Z</text>
          </g>
        </g>

        {/* Interactive Radial Callout Buttons */}
        {CALLOUTS.map((c) => {
          const isActive = selected === c.id;
          const stroke = isActive ? '#1E90FF' : '#5E6572';
          const fill = isActive ? 'rgba(30, 144, 255, 0.16)' : 'rgba(27, 30, 35, 0.72)';
          const textColor = isActive ? '#298CFF' : '#9CA3AF';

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

      {/* Always Active Toggle Switch */}
      <button
        type="button"
        role="switch"
        aria-checked={selected === 'always'}
        onClick={onToggleAlways}
        className={`mt-1 px-4 py-1.5 rounded-full text-xs font-medium transition-all cursor-pointer border flex items-center gap-3 ${
          selected === 'always'
            ? 'bg-[#1E90FF]/15 border-[#1E90FF]/80 text-[#EAECEF] shadow-[0_0_16px_rgba(30,144,255,0.22)]'
            : 'bg-[#2A2E35]/75 border-white/10 text-[#7F8691] hover:text-[#EAECEF] hover:border-white/20'
        }`}
      >
        <span>Always Active (No Trigger Required)</span>
        <span
          className={`relative inline-flex h-4 w-8 shrink-0 items-center rounded-full transition-colors ${
            selected === 'always' ? 'bg-[#1E90FF]' : 'bg-[#16181D] border border-white/15'
          }`}
        >
          <span
            className={`inline-block h-3 w-3 rounded-full bg-white shadow transition-transform ${
              selected === 'always' ? 'translate-x-4' : 'translate-x-0.5'
            }`}
          />
        </span>
      </button>
    </div>
  );
};
