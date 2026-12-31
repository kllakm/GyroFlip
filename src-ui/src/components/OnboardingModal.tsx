import React from 'react';
import { ArrowRight, CheckCircle2, Crosshair, Info, Sliders, Sparkles } from 'lucide-react';

interface OnboardingModalProps {
  step: number;
  setStep: (step: number) => void;
  calibrated: boolean;
  controllerConnected: boolean;
  onComplete: (openCalibration: boolean) => void;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({
  step,
  setStep,
  calibrated,
  controllerConnected,
  onComplete,
}) => {
  return (
    <div className="absolute inset-0 z-50 gyroflip-bg rounded-xl flex flex-col justify-between px-12 py-10">
      {/* Top Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <svg viewBox="-26 -20 52 44" className="w-6 h-6">
            <path d="M -22 -16 L -4 -6 L -6 18 L -11 10 L -10 -2 L -19 -8 Z" fill="#298CFF" />
            <path d="M 22 -16 L 4 -6 L 6 18 L 11 10 L 10 -2 L 19 -8 Z" fill="#1E90FF" />
          </svg>
          <div>
            <div className="text-xs font-semibold tracking-widest uppercase text-[#EAECEF]">
              GyroFlip
            </div>
            <div className="text-[11px] text-[#7F8691]">Quick Setup Guide</div>
          </div>
        </div>

        {/* Step Pills */}
        <div className="flex items-center gap-2">
          {[0, 1, 2].map((i) => (
            <button
              key={i}
              onClick={() => setStep(i)}
              className={`h-1.5 rounded-full transition-all cursor-pointer ${
                step === i ? 'w-8 bg-[#1E90FF] shadow-[0_0_10px_#1E90FF]' : 'w-2.5 bg-white/15 hover:bg-white/30'
              }`}
            />
          ))}
        </div>
      </div>

      {/* Main Spacious Content */}
      <div className="max-w-2xl mx-auto w-full flex flex-col gap-7">
        {step === 0 && (
          <>
            <div className="text-center space-y-2">
              <h1 className="text-2xl font-semibold tracking-tight text-[#EAECEF]">
                Invert Only Gyro Y-Axis, Never Your Thumbstick
              </h1>
              <p className="text-sm text-[#7F8691] max-w-xl mx-auto leading-relaxed">
                Built for Flydigi Vader 5 Pro players who map{' '}
                <span className="text-[#EAECEF] font-medium">Gyro → Right Joystick</span> in Space Station
                and want inverted gyro aiming while keeping physical thumbstick controls normal.
              </p>
            </div>

            <div className="flex items-center justify-center gap-4 py-2">
              <div className="flex-1 pill-surface rounded-2xl px-5 py-4 text-center">
                <div className="text-[10px] uppercase tracking-widest text-[#7F8691]">Space Station</div>
                <div className="text-sm font-semibold text-[#EAECEF] mt-1">Gyro → Right Stick</div>
              </div>
              <ArrowRight className="w-5 h-5 text-[#1E90FF] shrink-0" />
              <div className="flex-1 rounded-2xl px-5 py-4 text-center bg-[#1E90FF]/12 border border-[#1E90FF]/40 shadow-[0_0_24px_rgba(30,144,255,0.18)]">
                <div className="text-[10px] uppercase tracking-widest text-[#298CFF]">GyroFlip</div>
                <div className="text-sm font-semibold text-[#EAECEF] mt-1">Inverts Gyro Y Only</div>
              </div>
              <ArrowRight className="w-5 h-5 text-[#1E90FF] shrink-0" />
              <div className="flex-1 pill-surface rounded-2xl px-5 py-4 text-center">
                <div className="text-[10px] uppercase tracking-widest text-[#7F8691]">Games / Steam</div>
                <div className="text-sm font-semibold text-[#EAECEF] mt-1">Virtual Xbox 360</div>
              </div>
            </div>

            <div className="max-w-xl mx-auto rounded-xl bg-amber-500/10 border border-amber-400/25 px-4 py-3 flex items-center gap-3 text-xs text-amber-200/90">
              <Info className="w-4 h-4 text-amber-400 shrink-0" />
              <span>
                Gyro must be mapped to <strong className="text-amber-300">Right Stick</strong> in Space Station. GyroFlip does not apply when gyro is mapped to Mouse or Left Stick.
              </span>
            </div>
          </>
        )}

        {step === 1 && (
          <>
            <div className="text-center space-y-2">
              <h1 className="text-2xl font-semibold tracking-tight text-[#EAECEF]">
                Flexible Activation Across Profiles
              </h1>
              <p className="text-sm text-[#7F8691] max-w-xl mx-auto leading-relaxed">
                Keep <span className="text-[#EAECEF] font-medium">Always Active</span> on to follow every Space Station profile automatically, or gate inversion to a specific button.
              </p>
            </div>

            <div className="grid grid-cols-2 gap-5">
              <div className="pill-surface rounded-2xl p-5 flex flex-col gap-3.5">
                <div className="flex items-center gap-2 text-xs font-semibold text-[#298CFF]">
                  <CheckCircle2 className="w-4 h-4" />
                  <span>Always Active (Recommended)</span>
                </div>
                <div className="rounded-xl bg-[#121417]/80 px-4 py-3 flex items-center justify-between border border-white/5">
                  <span className="text-xs text-[#EAECEF]">Always Active</span>
                  <span className="inline-flex h-4 w-8 items-center rounded-full bg-[#1E90FF] px-0.5 justify-end">
                    <span className="h-3 w-3 rounded-full bg-white" />
                  </span>
                </div>
                <p className="text-xs text-[#7F8691] leading-relaxed">
                  Automatically stays neutral when Space Station&apos;s gyro is off and flips it whenever your profile turns gyro on.
                </p>
              </div>

              <div className="pill-surface rounded-2xl p-5 flex flex-col gap-3.5">
                <div className="flex items-center gap-2 text-xs font-semibold text-[#EAECEF]">
                  <Crosshair className="w-4 h-4 text-[#7F8691]" />
                  <span>In-App Hold / Toggle Button</span>
                </div>
                <div className="flex items-center gap-2.5">
                  <div className="rounded-xl bg-[#121417]/80 px-3.5 py-2 text-xs text-[#298CFF] border border-[#1E90FF]/40 font-medium">
                    Hold Mode
                  </div>
                  <div className="rounded-xl bg-[#121417]/80 px-3.5 py-2 text-xs text-[#298CFF] border border-[#1E90FF]/40 font-semibold">
                    LT
                  </div>
                </div>
                <p className="text-xs text-[#7F8691] leading-relaxed">
                  Turn <strong className="text-[#EAECEF]">Always Active</strong> off to pick any trigger or button on the diagram with Hold or Toggle mode.
                </p>
              </div>
            </div>
          </>
        )}

        {step === 2 && (
          <>
            <div className="text-center space-y-2">
              <h1 className="text-2xl font-semibold tracking-tight text-[#EAECEF]">
                One-Time Calibration &amp; Mouse-Like Feel
              </h1>
              <p className="text-sm text-[#7F8691] max-w-xl mx-auto leading-relaxed">
                Complete a 10-second calibration so GyroFlip can separate your physical stick from gyro, and optionally enable mouse-like response.
              </p>
            </div>

            <div className="grid grid-cols-2 gap-5">
              <div className="pill-surface rounded-2xl p-5 flex flex-col gap-3">
                <div className="flex items-center gap-2.5 text-xs font-semibold text-[#EAECEF]">
                  <div className="p-1.5 rounded-lg bg-[#1E90FF]/15 text-[#298CFF]">
                    <Sliders className="w-4 h-4" />
                  </div>
                  <span>Calibration Tab</span>
                </div>
                <p className="text-xs text-[#7F8691] leading-relaxed">
                  Click <strong className="text-[#EAECEF]">Start Guided Calibration</strong>, leave the right stick centered, then hold it straight up and press <strong className="text-[#EAECEF]">A</strong>.
                </p>
              </div>

              <div className="pill-surface rounded-2xl p-5 flex flex-col gap-3">
                <div className="flex items-center gap-2.5 text-xs font-semibold text-[#EAECEF]">
                  <div className="p-1.5 rounded-lg bg-[#1E90FF]/15 text-[#298CFF]">
                    <Sparkles className="w-4 h-4" />
                  </div>
                  <span>System → Mouse-Like Gyro</span>
                </div>
                <p className="text-xs text-[#7F8691] leading-relaxed">
                  Enable <strong className="text-[#EAECEF]">Mouse-Like Gyro Response</strong> to lift fine micro-movements past game deadzones and speed up quick 180° turns.
                </p>
              </div>
            </div>

            <div className="rounded-xl bg-[#1E90FF]/10 border border-[#1E90FF]/25 px-4 py-3 flex items-center gap-3 text-xs text-[#EAECEF]/90">
              <Info className="w-4 h-4 text-[#298CFF] shrink-0" />
              <span>
                <strong className="text-[#EAECEF]">Game not detecting your controller?</strong> Some games only read Player 1. Make sure your controller is turned off when Windows boots, let GyroFlip start first, and then turn your controller on so the virtual Xbox 360 controller claims Player 1.
              </span>
            </div>
          </>
        )}
      </div>

      {/* Bottom Controls & Controller Hints */}
      <div className="flex items-center justify-between">
        <button
          onClick={() => onComplete(false)}
          className="text-xs text-[#7F8691] hover:text-[#EAECEF] transition-colors cursor-pointer w-44 text-left flex items-center gap-2"
        >
          {controllerConnected && (
            <kbd className="px-1.5 py-0.5 rounded-full border border-white/20 text-[10px] text-[#EAECEF]">
              B
            </kbd>
          )}
          <span>Skip Guide</span>
        </button>

        <div className="flex items-center gap-3">
          {step > 0 && (
            <button
              onClick={() => setStep(step - 1)}
              className="px-5 py-2.5 rounded-xl bg-[#2A2E35] hover:bg-[#343942] text-xs font-medium text-[#EAECEF] transition-colors cursor-pointer"
            >
              Back
            </button>
          )}
          {step < 2 ? (
            <button
              onClick={() => setStep(step + 1)}
              className="px-7 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.3)] transition-all cursor-pointer flex items-center gap-2"
            >
              {controllerConnected && (
                <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">
                  A
                </kbd>
              )}
              <span>Next</span>
            </button>
          ) : (
            <button
              onClick={() => onComplete(!calibrated)}
              className="px-7 py-2.5 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_20px_rgba(30,144,255,0.35)] transition-all cursor-pointer flex items-center gap-2"
            >
              {controllerConnected && (
                <kbd className="px-1.5 py-0.5 rounded-full bg-white/20 text-[10px] text-white">
                  A
                </kbd>
              )}
              <span>{calibrated ? 'Get Started' : 'Get Started & Calibrate'}</span>
            </button>
          )}
        </div>

        <div className="w-44 flex items-center justify-end gap-3 text-[11px] text-[#7F8691]">
          <span className="flex items-center gap-1.5">
            <kbd className="px-1.5 py-0.5 rounded-full border border-white/15 text-[10px]">D-Pad</kbd> Navigate
          </span>
        </div>
      </div>
    </div>
  );
};
