import React, { useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';

const useIsoLayoutEffect = typeof window !== 'undefined' ? useLayoutEffect : useEffect;

export interface SegmentedOption<T extends string> {
  value: T;
  label: React.ReactNode;
  icon?: React.ReactNode;
  title?: string;
}

interface SegmentedControlProps<T extends string> {
  value: T;
  options: ReadonlyArray<SegmentedOption<T>>;
  onChange: (value: T) => void;
  ariaLabel: string;
  size?: 'sm' | 'md';
  className?: string;
}

/**
 * Argus / WinUI 3 segmented control with a gliding raised selection pill
 * (`250ms cubic-bezier(0.33, 0, 0.1, 1)`). Before first measurement (and during SSR),
 * the active button paints its own raised surface via `:not([data-ready])` so there is
 * zero initial flash or double-painted border.
 */
export function SegmentedControl<T extends string>({
  value,
  options,
  onChange,
  ariaLabel,
  size = 'md',
  className = '',
}: SegmentedControlProps<T>) {
  const trackRef = useRef<HTMLDivElement>(null);
  const measuredOnceRef = useRef(false);
  const [pill, setPill] = useState<{ left: number; width: number; moving: boolean } | null>(null);

  useIsoLayoutEffect(() => {
    const track = trackRef.current;
    if (!track) return;

    const measure = (moving: boolean) => {
      const activeBtn = track.querySelector<HTMLElement>(':scope > button[aria-checked="true"]');
      if (!activeBtn || activeBtn.offsetWidth <= 0) return;
      const left = activeBtn.offsetLeft;
      const width = activeBtn.offsetWidth;
      setPill((prev) =>
        prev && prev.left === left && prev.width === width
          ? prev
          : { left, width, moving },
      );
    };

    measure(measuredOnceRef.current);
    measuredOnceRef.current = true;

    if (typeof ResizeObserver === 'undefined') return;
    const observer = new ResizeObserver(() => measure(false));
    observer.observe(track);
    return () => observer.disconnect();
  }, [value, options.length, size]);

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>, idx: number) => {
    const step = event.key === 'ArrowRight' ? 1 : event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = options[(idx + step + options.length) % options.length];
    onChange(next.value);
    requestAnimationFrame(() => {
      trackRef.current?.querySelector<HTMLElement>(':scope > button[aria-checked="true"]')?.focus();
    });
  };

  const buttonPadding = size === 'sm' ? 'px-2.5 py-1 text-[12px]' : 'px-3.5 py-1.5 text-[12px]';

  return (
    <div
      ref={trackRef}
      role="radiogroup"
      aria-label={ariaLabel}
      data-ready={pill ? 'true' : undefined}
      className={`win-segmented inline-flex ${className}`}
    >
      {pill && (
        <span
          aria-hidden="true"
          className={`win-segmented-pill ${pill.moving ? 'is-moving' : ''}`}
          style={{
            width: pill.width,
            transform: `translateX(${pill.left}px)`,
          }}
        />
      )}
      {options.map((opt, idx) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={active}
            tabIndex={active ? 0 : -1}
            title={opt.title}
            onClick={() => onChange(opt.value)}
            onKeyDown={(e) => handleKeyDown(e, idx)}
            className={`win-segmented-option relative z-[1] inline-flex items-center justify-center gap-1.5 rounded-[4px] font-medium ${buttonPadding} ${
              active
                ? 'is-active text-[var(--win-ink)]'
                : 'text-[var(--win-ink-2)] hover:text-[var(--win-ink)]'
            }`}
          >
            {opt.icon}
            <span>{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}
