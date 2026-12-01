import React, { useCallback, useEffect, useState } from 'react';
import ContextMenu, { type ContextMenuItem } from 'components/ContextMenu';
import transport from 'services/transport';
import remote from 'services/remote/common';
import { useI18n } from 'services/i18n';
import { buildSearchUrl } from 'services/searchWeb';
import { localImagePath } from 'services/imageManager';

interface MenuState {
  x: number;
  y: number;
  items: ContextMenuItem[];
}

const isMac = typeof navigator !== 'undefined' && /mac|iphone|ipad/i.test(navigator.platform);
const mod = (key: string) => (isMac ? `⌘${key}` : `Ctrl+${key}`);
const shiftMod = (key: string) => (isMac ? `⇧⌘${key}` : `Ctrl+Shift+${key}`);

/**
 * Right-click menu for the editor.
 *
 * The app disables the webview's native menu outside form fields; this
 * restores the basic clipboard/formatting commands and adds context-aware
 * entries for images, links, tables and code blocks. It works in both rich
 * text (.ProseMirror) and source mode (.cm-editor) by reusing the existing
 * transport commands.
 */
const EditorContextMenu: React.FC = () => {
  const { t } = useI18n();
  const [menu, setMenu] = useState<MenuState | null>(null);

  const openSearch = useCallback((text: string) => {
    const value = text.trim();
    if (!value) return;
    const url = buildSearchUrl(value, (window as any).typeleftEditorOptions?.searchServiceUrl);
    remote.openUrl({ url }).catch(() => window.open(url, '_blank'));
  }, []);

  useEffect(() => transport.addListener('SearchSelection', () => {
    openSearch(window.getSelection()?.toString() ?? '');
  }), [openSearch]);

  const resolveLocalLink = (href: string): string | null => {
    if (/^file:\/\//i.test(href)) return decodeURI(href.replace(/^file:\/\//i, ''));
    if (href.startsWith('/') || /^[a-zA-Z]:[\\/]/.test(href)) return href;
    const base = String((window as any).basePath || '').replace(/\\/g, '/').replace(/\/+$/, '');
    if (!base) return null;
    return `${base}/${decodeURI(href).replace(/^\.\//, '')}`;
  };

  const openLink = (href: string) => {
    if (href.startsWith('#')) {
      const id = decodeURIComponent(href.slice(1));
      const target = document.getElementById(id)
        || document.querySelector(`[id="${CSS.escape(id)}"]`);
      target?.scrollIntoView({ behavior: 'smooth', block: 'center' });
      return;
    }
    if (/^(https?:|mailto:)/i.test(href)) {
      remote.openUrl({ url: href }).catch(() => window.open(href, '_blank'));
      return;
    }
    if (/^[a-z][a-z0-9+.-]*:/i.test(href) && !/^file:/i.test(href)) return;
    const path = resolveLocalLink(href);
    if (!path) return;
    remote.checkFileExists({ path })
      .then(exists => exists
        ? remote.openPath({ path })
        : window.alert(`${t('File not found')}: ${path}`))
      .catch(() => window.alert(`${t('File not found')}: ${path}`));
  };

  const buildItems = useCallback((target: HTMLElement, sourceMode: boolean): ContextMenuItem[] => {
    const selection = (window.getSelection()?.toString() ?? '').trim();
    const hasSelection = selection.length > 0;
    const options = (window as any).typeleftEditorOptions ?? {};
    const strict = !!options.strictMode;
    const imageNode = target.closest('.md-image') as HTMLElement | null;
    const img = target.closest('img') as HTMLImageElement | null;
    const imageSrc = imageNode?.getAttribute('data-src') || img?.getAttribute('src') || '';
    const link = target.closest('a[href]') as HTMLAnchorElement | null;
    const href = link?.getAttribute('href') || '';
    const inTable = !!target.closest('table');
    const inCode = !!target.closest('pre');
    const items: ContextMenuItem[] = [];

    items.push(
      { id: 'undo', label: t('Undo'), hint: mod('Z'), action: () => transport.postMessage('Undo', {}) },
      { id: 'redo', label: t('Redo'), hint: shiftMod('Z'), action: () => transport.postMessage('Redo', {}) },
      { separator: true },
      {
        id: 'cut',
        label: t('Cut'),
        hint: mod('X'),
        disabled: !sourceMode && !hasSelection,
        action: () => transport.postMessage('Cut', {}),
      },
      {
        id: 'copy',
        label: t('Copy'),
        hint: mod('C'),
        disabled: !sourceMode && !hasSelection,
        action: () => transport.postMessage('Copy', {}),
      },
      { id: 'paste', label: t('Paste'), hint: mod('V'), action: () => transport.postMessage('Paste', {}) },
      {
        id: 'paste-plain',
        label: t('Paste as Plain Text'),
        hint: isMac ? '⇧⌥⌘V' : 'Ctrl+Shift+V',
        action: () => transport.postMessage('PastePlain', {}),
      },
    );
    if (!sourceMode) {
      items.push({
        id: 'copy-as-markdown',
        label: t('Copy as Markdown'),
        disabled: !hasSelection,
        action: () => transport.postMessage('CopyAs', 'markdown'),
      });
    }
    items.push({
      id: 'select-all',
      label: t('Select All'),
      hint: mod('A'),
      action: () => transport.postMessage('SelectAll', {}),
    });
    if (hasSelection) {
      const preview = selection.length > 24 ? `${selection.slice(0, 24)}…` : selection;
      items.push({
        id: 'search-selection',
        label: `${t('Search the Web for')} “${preview}”`,
        action: () => openSearch(selection),
      });
    }

    if (sourceMode) {
      items.push(
        { separator: true },
        { id: 'find', label: t('Find...'), hint: mod('F'), action: () => transport.postMessage('SearchOpenChange', { open: 1 }) },
        { id: 'replace', label: t('Replace...'), hint: mod('H'), action: () => transport.postMessage('SearchOpenChange', { open: 2 }) },
      );
      return items;
    }

    items.push(
      { separator: true },
      {
        id: 'format',
        label: t('Format'),
        submenu: [
          { id: 'bold', label: t('Bold'), hint: mod('B'), action: () => transport.postMessage('Format', 'bold') },
          { id: 'italic', label: t('Italic'), hint: mod('I'), action: () => transport.postMessage('Format', 'italic') },
          { id: 'strike', label: t('Strikethrough'), action: () => transport.postMessage('Format', 'strike') },
          { id: 'inline-code', label: t('Inline Code'), action: () => transport.postMessage('Format', 'inline_code') },
          { separator: true },
          { id: 'link', label: t('Link'), hint: mod('K'), action: () => transport.postMessage('Format', 'link') },
          { id: 'unlink', label: t('Remove link'), action: () => transport.postMessage('Format', 'unlink') },
          { id: 'clear', label: t('Clear Format'), action: () => transport.postMessage('Format', 'clear') },
        ],
      },
      {
        id: 'paragraph',
        label: t('Paragraph'),
        submenu: [
          { id: 'paragraph-text', label: t('Paragraph'), action: () => transport.postMessage('UpdateParagraph', 'paragraph') },
          { separator: true },
          { id: 'h1', label: t('Heading 1'), hint: mod('1'), action: () => transport.postMessage('UpdateParagraph', 'heading 1') },
          { id: 'h2', label: t('Heading 2'), hint: mod('2'), action: () => transport.postMessage('UpdateParagraph', 'heading 2') },
          { id: 'h3', label: t('Heading 3'), action: () => transport.postMessage('UpdateParagraph', 'heading 3') },
          { id: 'h4', label: t('Heading 4'), action: () => transport.postMessage('UpdateParagraph', 'heading 4') },
          { id: 'h5', label: t('Heading 5'), action: () => transport.postMessage('UpdateParagraph', 'heading 5') },
          { id: 'h6', label: t('Heading 6'), action: () => transport.postMessage('UpdateParagraph', 'heading 6') },
          { separator: true },
          { id: 'quote', label: t('Quote Block'), action: () => transport.postMessage('UpdateParagraph', 'blockquote') },
          { id: 'ul', label: t('Bullet List'), action: () => transport.postMessage('UpdateParagraph', 'ul-bullet') },
          { id: 'ol', label: t('Ordered List'), action: () => transport.postMessage('UpdateParagraph', 'ol-order') },
          { id: 'task', label: t('Task List'), action: () => transport.postMessage('UpdateParagraph', 'ul-task') },
          { id: 'pre', label: t('Code Block'), action: () => transport.postMessage('UpdateParagraph', 'pre') },
        ],
      },
      {
        id: 'insert',
        label: t('Insert'),
        submenu: [
          { id: 'insert-image', label: t('Insert Image'), action: () => transport.postMessage('InsertImage', '') },
          { id: 'insert-table', label: t('Insert Table'), action: () => transport.postMessage('UpdateParagraph', 'table') },
          !strict && { id: 'insert-math', label: t('Math Block'), action: () => transport.postMessage('UpdateParagraph', 'mathblock') },
          !strict && { id: 'insert-emoji', label: t('Emoji'), action: () => transport.postMessage('InsertParagraph', 'emoji') },
          !strict && { id: 'insert-footnote', label: t('Footnote'), action: () => transport.postMessage('InsertParagraph', 'footnote') },
          { separator: true },
          { id: 'insert-hr', label: t('Horizontal Rule'), action: () => transport.postMessage('InsertParagraph', 'hr') },
          { id: 'insert-pagebreak', label: t('Page Break'), action: () => transport.postMessage('InsertParagraph', 'pagebreak') },
          !strict && { id: 'insert-toc', label: t('Table of Contents'), action: () => transport.postMessage('InsertParagraph', 'toc') },
        ].filter(Boolean) as ContextMenuItem[],
      },
    );

    if (imageSrc) {
      const basePath = String((window as any).basePath || '');
      const rootUrl = String((window as any).typoraRootUrl || '');
      const imagePath = localImagePath(imageSrc, basePath, rootUrl);
      items.push({
        id: 'image',
        label: t('Image'),
        submenu: [
          {
            id: 'image-open',
            label: t('Open Image'),
            disabled: !imagePath,
            action: () => { if (imagePath) void remote.openPath({ path: imagePath }).catch(() => {}); },
          },
          {
            id: 'image-copy-path',
            label: t('Copy Image Path'),
            disabled: !imagePath,
            action: () => { if (imagePath) void remote.setClipboard({ type: 'text', data: imagePath }).catch(() => {}); },
          },
          { separator: true },
          { id: 'image-manager', label: t('Image Manager...'), action: () => transport.postMessage('OpenImageManager', {}) },
        ],
      });
    }

    if (href) {
      items.push({
        id: 'link-actions',
        label: t('Link'),
        submenu: [
          { id: 'link-open', label: t('Open Link'), action: () => openLink(href) },
          {
            id: 'link-copy',
            label: t('Copy Link'),
            action: () => { void remote.setClipboard({ type: 'text', data: href }).catch(() => {}); },
          },
          { separator: true },
          { id: 'link-edit', label: t('Edit Link'), action: () => transport.postMessage('Format', 'link') },
          { id: 'link-remove', label: t('Remove Link'), action: () => transport.postMessage('Format', 'unlink') },
        ],
      });
    }

    if (inTable) {
      items.push({
        id: 'table-actions',
        label: t('Table'),
        submenu: [
          { id: 'row-above', label: t('Add Row Above'), action: () => transport.postMessage('TableCommand', 'row-before') },
          { id: 'row-below', label: t('Add Row Below'), action: () => transport.postMessage('TableCommand', 'row-after') },
          { id: 'col-left', label: t('Add Column Left'), action: () => transport.postMessage('TableCommand', 'col-before') },
          { id: 'col-right', label: t('Add Column Right'), action: () => transport.postMessage('TableCommand', 'col-after') },
          { separator: true },
          { id: 'delete-row', label: t('Delete row'), action: () => transport.postMessage('TableCommand', 'delete-row') },
          { id: 'delete-col', label: t('Delete column'), action: () => transport.postMessage('TableCommand', 'delete-col') },
          { id: 'delete-table', label: t('Delete table'), danger: true, action: () => transport.postMessage('TableCommand', 'delete-table') },
          { separator: true },
          { id: 'align-left', label: t('Align left'), action: () => transport.postMessage('TableCommand', 'align-left') },
          { id: 'align-center', label: t('Align center'), action: () => transport.postMessage('TableCommand', 'align-center') },
          { id: 'align-right', label: t('Align right'), action: () => transport.postMessage('TableCommand', 'align-right') },
        ],
      });
    }

    if (inCode) {
      items.push({
        id: 'copy-code',
        label: t('Copy Code Block'),
        action: () => transport.postMessage('CopyCodeBlock', {}),
      });
    }

    items.push(
      { separator: true },
      { id: 'find', label: t('Find...'), hint: mod('F'), action: () => transport.postMessage('SearchOpenChange', { open: 1 }) },
      { id: 'replace', label: t('Replace...'), hint: mod('H'), action: () => transport.postMessage('SearchOpenChange', { open: 2 }) },
    );
    return items;
  }, [openSearch, t]);

  useEffect(() => {
    const onContextMenu = (event: MouseEvent) => {
      const target = event.target as HTMLElement | null;
      if (!target) return;
      const insideEditor = target.closest('.ProseMirror, .cm-editor');
      if (!insideEditor) return;
      // Let form fields inside panels keep the webview's native menu.
      if (target.closest('input, textarea, select')) return;
      event.preventDefault();
      event.stopPropagation();
      setMenu({
        x: event.clientX,
        y: event.clientY,
        items: buildItems(target, !!target.closest('.cm-editor')),
      });
    };
    document.addEventListener('contextmenu', onContextMenu);
    return () => document.removeEventListener('contextmenu', onContextMenu);
  }, [buildItems]);

  if (!menu) return null;

  return (
    <ContextMenu
      x={menu.x}
      y={menu.y}
      items={menu.items}
      onClose={() => setMenu(null)}
    />
  );
};

export default EditorContextMenu;
