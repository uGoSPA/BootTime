import type React from 'react';
import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';

export interface DialogSurfaceProps {
  open: boolean;
  onClose: () => void;
  dismissible?: boolean;
  labelledBy?: string;
  maxWidthClassName?: string;
  children: React.ReactNode;
}

/**
 * Shared Fluent modal surface primitive encapsulating Escape dismissal, backdrop click,
 * document scroll lock, wheel/touch bleed prevention, portal rendering, and entrance motion.
 */
export function DialogSurface({
  open,
  onClose,
  dismissible = true,
  labelledBy,
  maxWidthClassName = 'max-w-[640px]',
  children,
}: DialogSurfaceProps) {
  const backdropRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && dismissible) {
        onClose();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [open, dismissible, onClose]);

  useEffect(() => {
    if (!open || typeof document === 'undefined' || typeof window === 'undefined') return;
    const docEl = document.documentElement;
    const body = document.body;
    const prevDocOverflow = docEl.style.overflow;
    const prevBodyOverflow = body.style.overflow;
    const prevBodyPaddingRight = body.style.paddingRight;

    const scrollbarWidth = window.innerWidth - docEl.clientWidth;
    docEl.style.overflow = 'hidden';
    body.style.overflow = 'hidden';
    if (scrollbarWidth > 0) {
      body.style.paddingRight = `${scrollbarWidth}px`;
    }

    const backdrop = backdropRef.current;
    const onWheel = (event: WheelEvent) => {
      if (!backdrop) return;
      let node = event.target instanceof HTMLElement ? event.target : null;
      while (node && node !== backdrop) {
        const style = window.getComputedStyle(node);
        const canScrollY =
          (style.overflowY === 'auto' || style.overflowY === 'scroll') &&
          node.scrollHeight > node.clientHeight + 1;
        if (canScrollY) {
          const atTop = node.scrollTop <= 0;
          const atBottom = node.scrollTop + node.clientHeight >= node.scrollHeight - 1;
          if ((event.deltaY < 0 && atTop) || (event.deltaY > 0 && atBottom)) {
            event.preventDefault();
          }
          return;
        }
        node = node.parentElement;
      }
      event.preventDefault();
    };

    const onTouchMove = (event: TouchEvent) => {
      if (!backdrop) return;
      let node = event.target instanceof HTMLElement ? event.target : null;
      while (node && node !== backdrop) {
        const style = window.getComputedStyle(node);
        const canScrollY =
          (style.overflowY === 'auto' || style.overflowY === 'scroll') &&
          node.scrollHeight > node.clientHeight + 1;
        if (canScrollY) return;
        node = node.parentElement;
      }
      event.preventDefault();
    };

    if (backdrop) {
      backdrop.addEventListener('wheel', onWheel, { passive: false });
      backdrop.addEventListener('touchmove', onTouchMove, { passive: false });
    }

    return () => {
      if (backdrop) {
        backdrop.removeEventListener('wheel', onWheel);
        backdrop.removeEventListener('touchmove', onTouchMove);
      }
      docEl.style.overflow = prevDocOverflow;
      body.style.overflow = prevBodyOverflow;
      body.style.paddingRight = prevBodyPaddingRight;
    };
  }, [open]);

  if (!open) return null;

  const modalNode = (
    <div
      ref={backdropRef}
      className="win-motion-backdrop fixed inset-0 z-50 flex items-center justify-center overscroll-contain bg-black/40 p-4 backdrop-blur-[2px]"
      onClick={() => {
        if (dismissible) onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        className={`win-motion-dialog flex max-h-[85vh] w-full ${maxWidthClassName} flex-col overflow-hidden rounded-xl border border-[var(--win-stroke-strong)] bg-[var(--win-card)] shadow-2xl`}
        onClick={(e) => e.stopPropagation()}
      >
        {children}
      </div>
    </div>
  );

  if (typeof document !== 'undefined' && document.body) {
    return createPortal(modalNode, document.body);
  }
  return modalNode;
}
