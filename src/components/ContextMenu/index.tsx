import React, { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import './index.scss';

export interface ContextMenuItem {
  id?: string;
  label?: string;
  /** Shortcut or secondary text shown on the right. */
  hint?: string;
  disabled?: boolean;
  danger?: boolean;
  separator?: boolean;
  submenu?: ContextMenuItem[];
  action?: () => void | Promise<void>;
}

interface MenuLevelProps {
  x: number;
  y: number;
  items: ContextMenuItem[];
  onClose: () => void;
  depth: number;
}

interface OpenSubmenu {
  item: ContextMenuItem;
  x: number;
  y: number;
}

const MENU_GAP = 2;
const VIEWPORT_MARGIN = 8;
const SUBMENU_WIDTH = 230;

const MenuLevel: React.FC<MenuLevelProps> = ({ x, y, items, onClose, depth }) => {
  const menuRef = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: x, top: y });
  const [openSubmenu, setOpenSubmenu] = useState<OpenSubmenu | null>(null);

  useLayoutEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const maxLeft = window.innerWidth - rect.width - VIEWPORT_MARGIN;
    const maxTop = window.innerHeight - rect.height - VIEWPORT_MARGIN;
    setPosition({
      left: Math.max(VIEWPORT_MARGIN, Math.min(x, Math.max(VIEWPORT_MARGIN, maxLeft))),
      top: Math.max(VIEWPORT_MARGIN, Math.min(y, Math.max(VIEWPORT_MARGIN, maxTop))),
    });
  }, [x, y, items]);

  const showSubmenu = (entry: ContextMenuItem, target: HTMLElement) => {
    if (!entry.submenu?.length) return;
    const rect = target.getBoundingClientRect();
    const wouldOverflow = rect.right + MENU_GAP + SUBMENU_WIDTH > window.innerWidth - VIEWPORT_MARGIN;
    const left = wouldOverflow
      ? Math.max(VIEWPORT_MARGIN, rect.left - SUBMENU_WIDTH - MENU_GAP)
      : rect.right + MENU_GAP;
    setOpenSubmenu({ item: entry, x: left, y: Math.max(VIEWPORT_MARGIN, rect.top - 4) });
  };

  return createPortal(
    <>
      <div
        ref={menuRef}
        className="tl-context-menu"
        role="menu"
        data-depth={depth}
        style={{ left: position.left, top: position.top }}
        onMouseDown={event => event.stopPropagation()}
        onContextMenu={event => event.preventDefault()}
      >
        {items.map((entry, index) => {
          if (entry.separator) {
            return <div key={`separator-${index}`} className="tl-context-menu__separator" />;
          }
          const hasSubmenu = !!entry.submenu?.length;
          return (
            <button
              key={entry.id ?? `${entry.label}-${index}`}
              type="button"
              role="menuitem"
              disabled={entry.disabled}
              className={`tl-context-menu__item${entry.danger ? ' is-danger' : ''}`}
              onClick={event => {
                if (hasSubmenu) {
                  showSubmenu(entry, event.currentTarget);
                  return;
                }
                if (entry.disabled) return;
                onClose();
                try {
                  void Promise.resolve(entry.action?.()).catch(error => {
                    console.error('[Typeleft] context menu action failed:', error);
                  });
                } catch (error) {
                  console.error('[Typeleft] context menu action failed:', error);
                }
              }}
              onMouseEnter={event => {
                if (hasSubmenu) showSubmenu(entry, event.currentTarget);
                else if (openSubmenu) setOpenSubmenu(null);
              }}
            >
              <span className="tl-context-menu__label">{entry.label}</span>
              {entry.hint ? <span className="tl-context-menu__hint">{entry.hint}</span> : null}
              {hasSubmenu ? <span className="tl-context-menu__arrow">›</span> : null}
            </button>
          );
        })}
      </div>
      {openSubmenu ? (
        <MenuLevel
          x={openSubmenu.x}
          y={openSubmenu.y}
          items={openSubmenu.item.submenu ?? []}
          onClose={onClose}
          depth={depth + 1}
        />
      ) : null}
    </>,
    document.body,
  );
};

interface ContextMenuProps {
  x: number;
  y: number;
  items: ContextMenuItem[];
  onClose: () => void;
}

const ContextMenu: React.FC<ContextMenuProps> = ({ x, y, items, onClose }) => {
  useEffect(() => {
    const onPointerDown = (event: MouseEvent) => {
      const target = event.target as Element | null;
      if (target?.closest?.('.tl-context-menu')) return;
      onClose();
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
    };
    const onDismiss = () => onClose();
    const onScrollGesture = (event: Event) => {
      const target = event.target as Element | null;
      if (target?.closest?.('.tl-context-menu')) return;
      onClose();
    };
    document.addEventListener('mousedown', onPointerDown, true);
    document.addEventListener('keydown', onKeyDown, true);
    window.addEventListener('wheel', onScrollGesture, { passive: true });
    window.addEventListener('touchmove', onScrollGesture, { passive: true });
    window.addEventListener('blur', onDismiss);
    window.addEventListener('resize', onDismiss);
    return () => {
      document.removeEventListener('mousedown', onPointerDown, true);
      document.removeEventListener('keydown', onKeyDown, true);
      window.removeEventListener('wheel', onScrollGesture);
      window.removeEventListener('touchmove', onScrollGesture);
      window.removeEventListener('blur', onDismiss);
      window.removeEventListener('resize', onDismiss);
    };
  }, [onClose]);

  return <MenuLevel x={x} y={y} items={items} onClose={onClose} depth={0} />;
};

export default ContextMenu;
