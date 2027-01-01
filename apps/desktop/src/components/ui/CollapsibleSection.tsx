import type React from 'react';
import { useEffect, useState } from 'react';

interface CollapsibleSectionProps {
  open: boolean;
  children: React.ReactNode;
  className?: string;
}

/**
 * Smooth Argus-style expand/collapse container for dependent settings.
 * Stays completely unmounted (`null`) when initially closed so SSR and closed-state DOM
 * stay clean, while smoothly gliding open and shut via CSS grid-template-rows in the browser.
 */
export function CollapsibleSection({ open, children, className = '' }: CollapsibleSectionProps) {
  const [mounted, setMounted] = useState(open);
  const [expanded, setExpanded] = useState(open);

  useEffect(() => {
    if (open) {
      setMounted(true);
      let raf2 = 0;
      const raf1 = requestAnimationFrame(() => {
        raf2 = requestAnimationFrame(() => setExpanded(true));
      });
      return () => {
        cancelAnimationFrame(raf1);
        cancelAnimationFrame(raf2);
      };
    }

    setExpanded(false);
    const reduced =
      typeof document !== 'undefined' &&
      document.documentElement.getAttribute('data-motion') === 'reduced';
    if (reduced) {
      setMounted(false);
      return;
    }
    const timer = window.setTimeout(() => setMounted(false), 240);
    return () => window.clearTimeout(timer);
  }, [open]);

  if (!mounted) return null;

  return (
    <div
      data-collapse-state={expanded ? 'open' : 'closed'}
      className={`win-collapse ${expanded ? 'is-open' : ''} ${className}`}
    >
      <div className="win-collapse-inner">{children}</div>
    </div>
  );
}
