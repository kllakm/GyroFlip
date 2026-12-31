import React, { useState } from 'react';
import { ArrowRight, CheckCircle2, Crosshair, Info, Sliders, Sparkles } from 'lucide-react';

interface OnboardingModalProps {
  calibrated: boolean;
  onComplete: (openCalibration: boolean) => void;
}

export const OnboardingModal: React.FC<OnboardingModalProps> = ({ calibrated, onComplete }) => {
  const [step, setStep] = useState(0);

  return (
    <div className="absolute inset-0 z-50 bg-[#0D0F12]/85 backdrop-blur-md flex items-center justify-center p-6">
      <div className="w-full max-w-xl pill-surface rounded-2xl p-6 flex flex-col gap-5 shadow-2xl border border-white/10">
        {/* Header & Step Dots */}
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <svg viewBox="-26 -20 52 44" className="w-5 h-5">
              <path d="M -22 -16 L -4 -6 L -6 18 L -11 10 L -10 -2 L -19 -8 Z" fill="#298CFF" />
              <path d="M 22 -16 L 4 -6 L 6 18 L 11 10 L 10 -2 L 19 -8 Z" fill="#1E90FF" />
            </svg>
            <span className="text-xs font-semibold tracking-wider uppercase text-[#EAECEF]">
              Welcome to GyroFlip
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            {[0, 1, 2].map((i) => (
              <button
                key={i}
                onClick={() => setStep(i)}
                className={`h-1.5 rounded-full transition-all cursor-pointer ${
                  step === i ? 'w-6 bg-[#1E90FF]' : 'w-2 bg-white/15 hover:bg-white/30'
                }`}
              />
            ))}
          </div>
        </div>

        {/* Slide 1: What GyroFlip Does & Space Station Requirement */}
        {step === 0 && (
          <div className="flex flex-col gap-4">
            <div>
              <h2 className="text-base font-semibold text-[#EAECEF]">
                Invert Only Your Gyro Y-Axis, Never Your Thumbstick
              </h2>
              <p className="text-xs text-[#7F8691] mt-1 leading-relaxed">
                GyroFlip is built for Flydigi Vader 5 Pro players who map{' '}
                <span className="text-[#EAECEF] font-medium">Gyro → Right Joystick</span> in Flydigi Space Station
                and want inverted gyro aiming without inverting the physical right stick.
              </p>
            </div>

            {/* Visual Pipeline Diagram */}
            <div className="bg-[#121417]/90 rounded-xl p-4 border border-white/5 flex items-center justify-between gap-2 text-center">
              <div className="flex-1 px-2 py-2.5 rounded-lg bg-[#1B1E23] border border-white/5">
                <div className="text-[10px] uppercase tracking-wider text-[#7F8691]">Space Station</div>
                <div className="text-xs font-semibold text-[#EAECEF] mt-0.5">Gyro → Right Stick</div>
              </div>
              <ArrowRight className="w-4 h-4 text-[#1E90FF] shrink-0" />
              <div className="flex-1 px-2 py-2.5 rounded-lg bg-[#1E90FF]/10 border border-[#1E90FF]/40">
                <div className="text-[10px] uppercase tracking-wider text-[#298CFF]">GyroFlip</div>
                <div className="text-xs font-semibold text-[#EAECEF] mt-0.5">Flips Gyro Y Only</div>
              </div>
              <ArrowRight className="w-4 h-4 text-[#1E90FF] shrink-0" />
              <div className="flex-1 px-2 py-2.5 rounded-lg bg-[#1B1E23] border border-white/5">
                <div className="text-[10px] uppercase tracking-wider text-[#7F8691]">Games / Steam</div>
                <div className="text-xs font-semibold text-[#EAECEF] mt-0.5">Virtual Xbox 360</div>
              </div>
            </div>

            <div className="rounded-xl bg-amber-500/10 border border-amber-400/25 px-3.5 py-2.5 flex items-start gap-2.5 text-[11px] text-amber-200/90 leading-relaxed">
              <Info className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
              <span>
                <strong className="text-amber-300">Important:</strong> Your Space Station profile must have Gyro mapped to{' '}
                <strong>Right Stick</strong>. GyroFlip does not apply if gyro is mapped to Mouse or Left Stick.
              </span>
            </div>
          </div>
        )}

        {/* Slide 2: Activation Controls Preview */}
        {step === 1 && (
          <div className="flex flex-col gap-4">
            <div>
              <h2 className="text-base font-semibold text-[#EAECEF]">
                Choose How Gyro Inversion Activates
              </h2>
              <p className="text-xs text-[#7F8691] mt-1 leading-relaxed">
                Use <span className="text-[#EAECEF] font-medium">Always Active</span> to automatically follow all your Space Station profiles, or pick a specific Hold / Toggle button on the diagram.
              </p>
            </div>

            <div className="grid grid-cols-2 gap-3">
              {/* Mockup Card: Always Active */}
              <div className="bg-[#121417]/90 rounded-xl p-3.5 border border-white/5 flex flex-col justify-between gap-3">
                <div className="flex items-center gap-2 text-xs font-semibold text-[#298CFF]">
                  <CheckCircle2 className="w-4 h-4" />
                  <span>Multi-Profile (Recommended)</span>
                </div>
                <div className="rounded-lg bg-[#1B1E23] px-3 py-2 flex items-center justify-between border border-white/5">
                  <span className="text-[11px] text-[#EAECEF]">Always Active</span>
                  <span className="inline-flex h-4 w-7 items-center rounded-full bg-[#1E90FF] px-0.5 justify-end">
                    <span className="h-3 w-3 rounded-full bg-white" />
                  </span>
                </div>
                <p className="text-[11px] text-[#7F8691] leading-relaxed">
                  Leave this ON if you switch Space Station profiles. GyroFlip stays neutral when gyro is off and flips it whenever Space Station activates gyro.
                </p>
              </div>

              {/* Mockup Card: Trigger + Hold/Toggle */}
              <div className="bg-[#121417]/90 rounded-xl p-3.5 border border-white/5 flex flex-col justify-between gap-3">
                <div className="flex items-center gap-2 text-xs font-semibold text-[#EAECEF]">
                  <Crosshair className="w-4 h-4 text-[#7F8691]" />
                  <span>Per-Button Gate</span>
                </div>
                <div className="flex items-center gap-2">
                  <div className="rounded-lg bg-[#1B1E23] px-2.5 py-1.5 text-[11px] text-[#298CFF] border border-[#1E90FF]/40 font-medium">
                    Hold Mode
                  </div>
                  <div className="rounded-lg bg-[#1B1E23] px-2.5 py-1.5 text-[11px] text-[#298CFF] border border-[#1E90FF]/40 font-semibold">
                    LT
                  </div>
                </div>
                <p className="text-[11px] text-[#7F8691] leading-relaxed">
                  Switch <strong className="text-[#EAECEF]">Always Active</strong> OFF to click any button on the controller diagram and choose <strong className="text-[#EAECEF]">Hold</strong> or <strong className="text-[#EAECEF]">Toggle</strong> mode.
                </p>
              </div>
            </div>
          </div>
        )}

        {/* Slide 3: Calibration & Mouse-Like Gyro Response */}
        {step === 2 && (
          <div className="flex flex-col gap-4">
            <div>
              <h2 className="text-base font-semibold text-[#EAECEF]">
                One-Time Calibration &amp; Mouse-Like Gyro
              </h2>
              <p className="text-xs text-[#7F8691] mt-1 leading-relaxed">
                Two quick settings make your Vader 5 Pro gyro feel crisp and accurate in every game:
              </p>
            </div>

            <div className="flex flex-col gap-3">
              {/* Mockup Card: Calibration */}
              <div className="bg-[#121417]/90 rounded-xl p-3.5 border border-white/5 flex items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                  <div className="p-2 rounded-lg bg-[#1E90FF]/15 text-[#298CFF] shrink-0">
                    <Sliders className="w-4 h-4" />
                  </div>
                  <div>
                    <div className="text-xs font-semibold text-[#EAECEF]">
                      1. Calibration Tab → Start Guided Calibration
                    </div>
                    <p className="text-[11px] text-[#7F8691] mt-0.5">
                      Center the right stick, then hold it straight up and press <strong>A</strong> so GyroFlip can isolate your physical stick from gyro.
                    </p>
                  </div>
                </div>
              </div>

              {/* Mockup Card: Mouse-Like Gyro Response */}
              <div className="bg-[#121417]/90 rounded-xl p-3.5 border border-white/5 flex items-center justify-between gap-4">
                <div className="flex items-start gap-3">
                  <div className="p-2 rounded-lg bg-[#1E90FF]/15 text-[#298CFF] shrink-0">
                    <Sparkles className="w-4 h-4" />
                  </div>
                  <div>
                    <div className="text-xs font-semibold text-[#EAECEF]">
                      2. System Tab → Mouse-Like Gyro Response
                    </div>
                    <p className="text-[11px] text-[#7F8691] mt-0.5">
                      Lifts fine micro-movements past game stick deadzones and accelerates quick flicks for snappy mouse-like 180° turns.
                    </p>
                  </div>
                </div>
                <div className="px-2.5 py-1 rounded-md bg-[#1B1E23] border border-white/10 text-[10px] text-[#298CFF] font-medium shrink-0">
                  System
                </div>
              </div>
            </div>
          </div>
        )}

        {/* Footer Controls */}
        <div className="flex items-center justify-between pt-1">
          <button
            onClick={() => onComplete(false)}
            className="text-xs text-[#7F8691] hover:text-[#EAECEF] transition-colors cursor-pointer"
          >
            Skip
          </button>

          <div className="flex items-center gap-2.5">
            {step > 0 && (
              <button
                onClick={() => setStep((s) => s - 1)}
                className="px-4 py-2 rounded-xl bg-[#2A2E35] hover:bg-[#343942] text-xs font-medium text-[#EAECEF] transition-colors cursor-pointer"
              >
                Back
              </button>
            )}
            {step < 2 ? (
              <button
                onClick={() => setStep((s) => s + 1)}
                className="px-5 py-2 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white transition-colors cursor-pointer"
              >
                Next
              </button>
            ) : (
              <button
                onClick={() => onComplete(!calibrated)}
                className="px-5 py-2 rounded-xl bg-[#1E90FF] hover:bg-[#298CFF] text-xs font-semibold text-white shadow-[0_0_18px_rgba(30,144,255,0.35)] transition-all cursor-pointer"
              >
                {calibrated ? 'Get Started' : 'Get Started & Calibrate'}
              </button>
            )}
          </div>
        </div>
      </div>
    </div>
  );
};
