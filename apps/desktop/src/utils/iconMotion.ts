/**
 * Argus-inspired Fluent icon micro-motions:
 * - A control's icon plays one short, non-repeating Web Animation when the pointer enters
 *   the control, and always returns to rest (`transform: none`) on crisp pixels.
 * - Automatically disabled under reduced motion (`data-motion="reduced"` or OS preference)
 *   and skips icons that are already spinning (`.animate-spin`).
 */

export type IconMotionKind =
  | 'settings'
  | 'refresh'
  | 'sparkle'
  | 'bell'
  | 'shield-off'
  | 'download'
  | 'upload'
  | 'external'
  | 'arrow-right'
  | 'pop'
  | 'none';

export type IconMotionSpec =
  | { kind: 'spin'; degrees: number }
  | { kind: 'swing'; degrees: number }
  | { kind: 'nudge'; x: number; y: number }
  | { kind: 'pop' }
  | { kind: 'enter' };

function bezier(x1: number, y1: number, x2: number, y2: number, t: number): number {
  const sample = (a: number, b: number, s: number) =>
    3 * (1 - s) * (1 - s) * s * a + 3 * (1 - s) * s * s * b + s * s * s;
  let lo = 0;
  let hi = 1;
  let s = t;
  for (let i = 0; i < 20; i++) {
    s = (lo + hi) / 2;
    if (sample(x1, x2, s) < t) lo = s;
    else hi = s;
  }
  return sample(y1, y2, s);
}

const easeMove = (t: number) => bezier(0.33, 0, 0.1, 1, t);
const easeOut = (t: number) => bezier(0.1, 0.9, 0.2, 1, t);
const thereAndBack = (t: number) => Math.sin(Math.PI * bezier(0.33, 1, 0.68, 1, t));

export function resolveIconMotion(
  name: string | null | undefined,
  rtl = false,
): IconMotionSpec | null {
  switch (name) {
    case 'none':
      return null;
    case 'settings':
      return { kind: 'spin', degrees: -60 };
    case 'refresh':
      return { kind: 'spin', degrees: -360 };
    case 'sparkle':
    case 'bell':
      return { kind: 'swing', degrees: 16 };
    case 'shield-off':
      return { kind: 'swing', degrees: 12 };
    case 'download':
      return { kind: 'nudge', x: 0, y: 2 };
    case 'upload':
      return { kind: 'nudge', x: 0, y: -2 };
    case 'external':
      return { kind: 'nudge', x: rtl ? -1.5 : 1.5, y: -1.5 };
    case 'arrow-right':
      return { kind: 'nudge', x: rtl ? -2 : 2, y: 0 };
    default:
      return { kind: 'pop' };
  }
}

export function motionDurationMs(spec: IconMotionSpec): number {
  switch (spec.kind) {
    case 'spin':
      return Math.abs(spec.degrees) >= 180 ? 580 : 400;
    case 'swing':
      return 440;
    case 'nudge':
      return 380;
    case 'pop':
      return 300;
    case 'enter':
      return 240;
  }
}

export function computeIconKeyframes(spec: IconMotionSpec): Keyframe[] {
  const ms = motionDurationMs(spec);
  const steps = Math.max(8, Math.ceil(ms / 16));
  const frames: Keyframe[] = [];
  for (let i = 0; i < steps; i++) {
    const t = i / steps;
    let x = 0;
    let y = 0;
    let turn = 0;
    let sx = 1;
    let sy = 1;
    let opacity: number | undefined;

    if (spec.kind === 'spin') {
      turn = spec.degrees * (1 - easeMove(t));
    } else if (spec.kind === 'swing') {
      turn = spec.degrees * thereAndBack(t);
    } else if (spec.kind === 'nudge') {
      const far = thereAndBack(t);
      x = spec.x * far;
      y = spec.y * far;
    } else if (spec.kind === 'pop') {
      sx = sy = 1 + 0.12 * thereAndBack(t);
    } else {
      sx = sy = 0.65 + 0.35 * bezier(0.34, 1.56, 0.64, 1, t);
      opacity = easeOut(Math.min(1, t / 0.5));
    }

    const frame: Keyframe = {
      offset: t,
      transform: `translate(${x.toFixed(3)}px, ${y.toFixed(3)}px) rotate(${turn.toFixed(2)}deg) scale(${sx.toFixed(4)}, ${sy.toFixed(4)})`,
    };
    if (opacity !== undefined) {
      frame.opacity = opacity;
    }
    frames.push(frame);
  }
  frames.push({
    offset: 1,
    transform: 'none',
    ...(spec.kind === 'enter' ? { opacity: 1 } : {}),
  });
  return frames;
}

let iconMotionEnabled = true;
const activeAnimations = new WeakMap<Element, Animation>();

export function setIconMotionEnabled(enabled: boolean): void {
  iconMotionEnabled = enabled;
}

export function isIconMotionEnabled(): boolean {
  return iconMotionEnabled;
}

function isMotionSuppressed(): boolean {
  if (!iconMotionEnabled) return true;
  if (
    typeof document !== 'undefined' &&
    document.documentElement.getAttribute('data-motion') === 'reduced'
  ) {
    return true;
  }
  return false;
}

export function playIconMotion(svg: Element | null | undefined, entering = false): void {
  if (!svg || isMotionSuppressed() || typeof svg.animate !== 'function') return;
  if (svg.classList.contains('animate-spin')) return;

  const rtl =
    typeof document !== 'undefined' &&
    document.documentElement.getAttribute('dir')?.toLowerCase() === 'rtl';
  const spec = entering
    ? ({ kind: 'enter' } as const)
    : resolveIconMotion(svg.getAttribute('data-icon-motion'), rtl);
  if (!spec) return;

  const ms = motionDurationMs(spec);
  const frames = computeIconKeyframes(spec);
  activeAnimations.get(svg)?.cancel();
  activeAnimations.set(svg, svg.animate(frames, { duration: ms, easing: 'linear' }));
}

const INTERACTIVE_ICON_HOSTS =
  '.win-nav-item:not(:disabled), .win-control:not(:disabled), .win-btn-accent:not(:disabled), [data-icon-host]:not(:disabled)';

export function handleIconPointerOver(event: {
  target: EventTarget | null;
  relatedTarget: EventTarget | null;
}): void {
  if (isMotionSuppressed()) return;
  const host =
    event.target instanceof Element ? event.target.closest(INTERACTIVE_ICON_HOSTS) : null;
  if (!host) return;
  if (event.relatedTarget instanceof Node && host.contains(event.relatedTarget)) {
    return;
  }
  const svg =
    host.querySelector('svg[data-icon-motion]') ?? host.querySelector('svg');
  if (svg) {
    playIconMotion(svg, false);
  }
}
