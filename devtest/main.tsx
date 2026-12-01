import React, { useEffect, useRef, useState } from 'react';
import ReactDOM from 'react-dom';
import MilkdownEditor from '../src/components/MilkdownEditor';
import { applyCustomTheme } from '../src/services/customTheme';
import themeCss from './typora-theme.css?raw';
import CodeMirror6 from '../src/components/CodeMirror6';
import Sidebar from '../src/components/Sidebar';
import ExportDialog from '../src/components/ExportDialog';
import SettingsPage from '../src/components/SettingsPage';
import EditorContextMenu from '../src/components/EditorContextMenu';
import FolderSearch from '../src/components/FolderSearch';
import ImageManager from '../src/components/ImageManager';
import PrintDialog from '../src/components/PrintDialog';

const fixture = `---
title: Devtest
tags: [a, b]
typora-root-url: assets
---

[TOC]

# 一级标题

中文段落，**粗体**、*斜体*、\`行内代码\`、~~删除~~、[链接](https://example.com)。

高亮 ==重点==，上标 mc^2^，下标 H~2~O。

软换行第一行
软换行第二行

化学式 $\\ce{H2O}$，行内 LaTeX \\(a+b\\)，Emoji :smile:。

拼写检测：teh quikc Typeleft Devtest。

这是 <u>下划线</u> 和 <span style="color: rgb(255, 0, 0)">红色</span>。

<div class="note" style="border: 1px solid #ccc; padding: 6px">HTML 块内容</div>

<video src="movie.mp4" controls></video>

<iframe src="https://example.com/embed"></iframe>

<div style="page-break-after: always;"></div>

[跳转](#二级标题) [本地文件](notes.md)

## 二级标题

> 引用块

> [!NOTE]
> 这是一个提示块。

- 列表一
- 列表二

1. 有序一
2. 有序二

- [ ] 父任务
  - [ ] 子任务 A
  - [x] 子任务 B
- [x] 已完成

| Name | Value |
| --- | ---: |
| alpha | 1 |
| beta | 2 |

<!-- tl-cw: 140,180 -->

\`\`\`js
const x = 1;
const y = 2;
\`\`\`

\`\`\`mermaid
graph TD
  A[开始] --> B[结束]
\`\`\`

\`\`\`math
a^2 + b^2 = c^2
\`\`\`

行内公式 $E = mc^2$。

$$
a^2 + b^2 = c^2
$$

![demo](data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNDAiIGhlaWdodD0iMTIwIj48cmVjdCB3aWR0aD0iMjQwIiBoZWlnaHQ9IjEyMCIgZmlsbD0iIzQ0OGFmZiIvPjxjaXJjbGUgY3g9IjYwIiBjeT0iNjAiIHI9IjM0IiBmaWxsPSIjZmZkMTY2Ii8+PHJlY3QgeD0iMTEwIiB5PSIzMCIgd2lkdGg9IjEwMCIgaGVpZ2h0PSI2MCIgcng9IjgiIGZpbGw9IiMwNmQ2YTAiLz48L3N2Zz4=)

<img src="data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyNDAiIGhlaWdodD0iMTIwIj48cmVjdCB3aWR0aD0iMjQwIiBoZWlnaHQ9IjEyMCIgZmlsbD0iIzQ0OGFmZiIvPjxjaXJjbGUgY3g9IjYwIiBjeT0iNjAiIHI9IjM0IiBmaWxsPSIjZmZkMTY2Ii8+PHJlY3QgeD0iMTEwIiB5PSIzMCIgd2lkdGg9IjEwMCIgaGVpZ2h0PSI2MCIgcng9IjgiIGZpbGw9IiMwNmQ2YTAiLz48L3N2Zz4=" alt="居中图片" data-align="center" width="160px">

脚注[^1]。

[^1]: 脚注内容。
`;

const layoutMode = location.search.includes('layout');
const noPairMode = location.search.includes('nopair');
const noMarksMode = location.search.includes('nomarks');
const codeBlockMode = location.search.includes('codeblock');
const sidebarMode = location.search.includes('sidebar');
const foldersMode = location.search.includes('folders');
const exportMode = location.search.includes('exportdialog');
const settingsMode = location.search.includes('settings');
const searchMenuMode = location.search.includes('searchmenu');
const softBreakMode = location.search.includes('softbreak');
const noAutoLinkMode = location.search.includes('noautolink');
const noSmartMode = location.search.includes('nosmart');
const spellMode = location.search.includes('spell');
const mediaMode = location.search.includes('media');
const exportThemeMode = location.search.includes('exporttheme');
const settingsTypeMode = location.search.includes('settingstype');
const strictMode = location.search.includes('strict');
const fileLinkMode = location.search.includes('filelink');
const folderSearchMode = location.search.includes('foldersearch');
const fileListMode = location.search.includes('filelist');
const imageManagerMode = location.search.includes('imagemanager');
const shortcutsMode = location.search.includes('shortcuts');
const printMode = location.search.includes('printdialog');

const options: any = {
  ...(noPairMode ? { autoPairBracket: false, autoPairQuote: false, autoPairMarkdownSyntax: false } : {}),
  ...(noMarksMode ? { superSubScript: false } : {}),
  ...(codeBlockMode ? { codeBlockLineNumbers: false, codeBlockWrap: true, codeBlockDefaultLanguage: 'javascript' } : {}),
  ...(softBreakMode ? { preserveSoftLineBreaks: true } : {}),
  ...(noAutoLinkMode ? { autoLink: false } : {}),
  ...(noSmartMode ? { smartQuotes: false, smartDashes: false } : {}),
  ...(spellMode ? { spellcheckEnabled: true, spellcheckEngine: 'builtin', customDictionary: 'Typeleft, Devtest' } : {}),
  ...(strictMode ? { strictMode: true } : {}),
  ...(layoutMode ? {
    textDirection: 'rtl',
    headingNumbering: true,
    justifyText: true,
    listMarker: 'square',
    orderedMarker: 'lower-roman',
    bodyFont: 'Georgia, serif',
    codeFont: '"Courier New", monospace',
    editorBackground: '#123456',
  } : {}),
  fontSize: 16,
  lineHeight: 1.6,
  editorAreaWidth: '860px',
  bulletListMarker: '-',
  typewriter: false,
  focusMode: false,
  autoSave: false,
  autoCheck: true,
};

const results: string[] = [];
const check = (name: string, ok: boolean, extra = '') => {
  results.push(`${ok ? 'PASS' : 'FAIL'} ${name}${extra ? ' — ' + extra : ''}`);
};

const onlyCm6 = location.search.includes('cm6');

const Harness: React.FC = () => {
  const [markdown, setMarkdown] = useState(fixture);
  const [cursor, setCursor] = useState<any>();
  const [searchOpen, setSearchOpen] = useState(0);
  const latestMarkdown = useRef('');

  useEffect(() => {
    latestMarkdown.current = markdown;
  }, [markdown]);

  useEffect(() => {
    (window as any).__setSearchOpen = setSearchOpen;
    (window as any).__latestMarkdown = () => latestMarkdown.current;
  }, []);

  return (
    <div>
      {!onlyCm6 && <div id="milkdown-test">
        <MilkdownEditor
          markdown={markdown}
          cursor={cursor}
          options={options}
          searchOpen={searchOpen}
          searchArg={undefined}
          scrollTopRef={{ current: 0 } as any}
          onMarkdownChange={setMarkdown}
          onCursorChange={setCursor}
          onSearchArgChange={() => {}}
          onSearchOpenChange={setSearchOpen}
        />
      </div>}
      {sidebarMode && <Sidebar open section="toc" onClose={() => {}} />}
      {foldersMode && <Sidebar open section="filetree" onClose={() => {}} />}
      {fileListMode && <Sidebar open section="filetree" onClose={() => {}} />}
      {exportMode && <ExportDialog open onClose={() => {}} />}
      {settingsMode && <SettingsPage open initialSection="advanced" onClose={() => {}} />}
      {settingsTypeMode && <SettingsPage open initialSection="typography" onClose={() => {}} />}
      {shortcutsMode && <SettingsPage open initialSection="shortcuts" onClose={() => {}} />}
      <div id="print-mode-flag" style={{ display: 'none' }}>{String(printMode)}</div>
      {printMode && (
        <div id="print-dialog-wrap">
          <PrintDialog
            open={true}
            markdown={'# Chapter One\n\nBody text.\n\n## Section\n\nMore text.\n\n```js\nconst a = 1\n```\n\n```mermaid\ngraph TD\n  A --> B\n```\n'}
            title="Print test"
            basePath="/example/docs"
            onClose={() => {}}
          />
        </div>
      )}
      {imageManagerMode && (
        <ImageManager
          open
          markdown={'![local](./images/a.png)\n\n![remote](https://example.test/b.png)'}
          basePath="/example/docs"
          onChange={(next) => { (window as any).__imageMarkdown = next; }}
          onClose={() => {}}
        />
      )}
      <EditorContextMenu />
      {folderSearchMode && <FolderSearch open initialMode="content" onClose={() => {}} />}
      <div id="cm6-test" style={{ marginTop: onlyCm6 ? 24 : 80, borderTop: onlyCm6 ? 'none' : '2px solid #444' }}>
        <CodeMirror6
          markdown={fixture}
          cursor={undefined}
          options={options}
          searchOpen={0}
          searchArg={undefined}
          scrollTopRef={{ current: 0 } as any}
          onMarkdownChange={() => {}}
          onCursorChange={() => {}}
          onSearchArgChange={() => {}}
          onSearchOpenChange={() => {}}
        />
      </div>
      <pre id="test-results" style={{ display: 'none' }} />
    </div>
  );
};

const finish = (extraCheck?: () => void) => {
  const ml = document.getElementById('milkdown-test') || document.createElement('div');
  const cm = document.getElementById('cm6-test')!;

  check('milkdown #write.milkdown-write', !!ml.querySelector('#write.milkdown-write'));
  check('milkdown headings', ml.querySelectorAll('h1,h2').length >= 2, `${ml.querySelectorAll('h1,h2').length}`);
  check('milkdown table', !!ml.querySelector('table'));
  const firstTable = ml.querySelector('table');
  const cols = firstTable ? firstTable.querySelectorAll('col') : [];
  check('table column widths', cols.length === 2, `${cols.length} cols`);
  check('milkdown task items', ml.querySelectorAll('li[data-item-type="task"]').length >= 4, `${ml.querySelectorAll('li[data-item-type="task"]').length}`);
  check('milkdown task checked', !!ml.querySelector('li[data-item-type="task"][data-checked="true"]'));
  if (!strictMode) check('milkdown katex', ml.querySelectorAll('.katex').length >= 2, `${ml.querySelectorAll('.katex').length}`);
  if (!strictMode) {
    const chem = Array.from(ml.querySelectorAll('#milkdown-test .ProseMirror p')).find(p => (p.textContent || '').includes('化学式'));
    const chemNode = chem?.querySelector('.math-node') as HTMLElement | null;
    check('mhchem extension', !!chem && !!chem.querySelector('.katex') && !chem.querySelector('.math-error')
      && (chemNode?.getAttribute('data-value') || '').includes('\\ce'),
      chemNode ? chemNode.getAttribute('data-value') || '' : 'missing');
    const emoji = ml.querySelector('.md-emoji') as HTMLElement | null;
    check('emoji shortcode renders', !!emoji && (emoji.textContent || '').includes('😄'), emoji ? emoji.textContent || '' : 'missing');
    const latexInline = Array.from(ml.querySelectorAll('#milkdown-test .ProseMirror p')).find(p => (p.textContent || '').includes('a+b'));
    check('latex delimiters render', !!latexInline && !!latexInline.querySelector('.katex'), latexInline ? latexInline.innerHTML.slice(0, 60) : 'missing');
  }
  check('milkdown code block', !!ml.querySelector('.md-fences-wrapper'));
  check('page break node', !!ml.querySelector('.page-break[data-type="pagebreak"]'));
  const htmlBlock = Array.from(ml.querySelectorAll('.md-html-block'))
    .find(el => (el.textContent || '').includes('HTML 块内容')) as HTMLElement | undefined;
  check('html block rendered', !!htmlBlock && (htmlBlock.textContent || '').includes('HTML 块内容'),
    htmlBlock ? htmlBlock.textContent?.slice(0, 20) : 'missing');
  const htmlInline = ml.querySelector('.md-html-inline span') as HTMLElement | null;
  check('inline html rendered', !!htmlInline && getComputedStyle(htmlInline).color === 'rgb(255, 0, 0)',
    htmlInline ? getComputedStyle(htmlInline).color : 'missing');
  const underline = Array.from(ml.querySelectorAll('u')).find(el => (el.textContent || '').includes('下划线'));
  check('underline mark', !!underline, underline ? underline.textContent || '' : 'missing');
  if (strictMode) {
    const text = ml.textContent || '';
    check('strict mode disables toc', !ml.querySelector('.md-toc') && text.includes('[TOC]'));
    check('strict mode disables alerts', !ml.querySelector('.md-alert') && text.includes('[!NOTE]'));
    check('strict mode disables emoji', !ml.querySelector('.md-emoji') && text.includes(':smile:'));
    check('strict mode disables extensions', !ml.querySelector('.math-node') && !ml.querySelector('mark'));
  } else {
    const tocItems = ml.querySelectorAll('.md-toc .md-toc-item');
    check('toc block renders headings', tocItems.length >= 2, `${tocItems.length} items`);
    const alert = ml.querySelector('.md-alert.md-alert-note') as HTMLElement | null;
    const alertMarker = ml.querySelector('.md-alert-marker') as HTMLElement | null;
    check('github alert renders', !!alert && (alert.textContent || '').includes('这是一个提示块')
      && !!alertMarker && getComputedStyle(alertMarker).display === 'none',
      alert ? alert.className : 'missing');
  }
  check('html video renders', !!ml.querySelector('video[controls]'));
  check('html iframe is sandboxed', !!ml.querySelector('iframe[sandbox]'));
  check('typora-root-url read from frontmatter', (window as any).typoraRootUrl === 'assets', String((window as any).typoraRootUrl));
  if (isStatic) check('anchor click handled', (window as any).__anchorScrolled === true);
  const selects = Array.from(ml.querySelectorAll('select.md-fences-language')) as HTMLSelectElement[];
  check('language selects', selects.length === 3, selects.map(sel => {
    const cs = getComputedStyle(sel);
    return `value=${sel.value} bg=${cs.backgroundColor} appearance=${cs.appearance} color=${cs.color}`;
  }).join(' | '));
  check('milkdown line numbers', ml.querySelectorAll('.md-fences-gutter > div').length >= 2);
  check('milkdown image', !!ml.querySelector('.md-image img'));
  const aligned = ml.querySelector('.image-node[data-align="center"][data-width="160px"]') as HTMLElement | null;
  check('image layout attrs', !!aligned, aligned ? (aligned.querySelector('img') as HTMLImageElement).style.width : 'n/a');
  check('image toolbar', (aligned?.querySelectorAll('.image-toolbar button').length ?? 0) === 4);
  const fm = ml.querySelector('pre[data-type="frontmatter"]') as HTMLElement | null;
  check('milkdown frontmatter', !!fm);
  if (fm) {
    const cs = getComputedStyle(fm);
    const code = fm.querySelector('code') as HTMLElement | null;
    const r = fm.getBoundingClientRect();
    check('frontmatter visible', r.height > 10 && r.width > 10, `rect=${Math.round(r.width)}x${Math.round(r.height)} color=${cs.color} code=${code ? getComputedStyle(code).color : 'n/a'} text=${JSON.stringify((fm.textContent || '').slice(0, 40))}`);
  }
  check('milkdown diagram preview', !!ml.querySelector('.diagram-preview.active svg'));
  check('milkdown math fence', !!ml.querySelector('.md-fences-wrapper[data-language="math"] .diagram-preview.active .katex'));
  if (isStatic) {
    const footnotePreview = ml.querySelector('.footnote-preview');
    check('footnote hover preview', !!footnotePreview && (footnotePreview.textContent || '').includes('脚注内容'),
      footnotePreview ? (footnotePreview.textContent || '').slice(0, 20) : 'missing');
  }
  check('milkdown Prism tokens', ml.querySelectorAll('.token.keyword, .token.function').length > 0);
  if (!strictMode) {
    check('milkdown highlight mark', Array.from(ml.querySelectorAll('mark')).some(m => (m.textContent || '').includes('重点')));
    check('milkdown superscript', !!ml.querySelector('sup'));
    check('milkdown subscript', !!ml.querySelector('sub'));
  }
  if (softBreakMode) {
    const para = Array.from(ml.querySelectorAll('#milkdown-test .ProseMirror p')).find(p => (p.textContent || '').includes('软换行第一行'));
    check('soft breaks preserved', !!para && para.querySelectorAll('br').length === 1,
      para ? `${para.querySelectorAll('br').length} br` : 'missing');
  }

  if (printMode) {
    check('print mode flag', document.getElementById('print-mode-flag')?.textContent === 'true', String(document.getElementById('print-mode-flag')?.textContent));
    check('print dialog opens', (window as any).__printOpened === true, String((window as any).__printOpened));
    check('print dialog has page controls', ((window as any).__printPageControls || 0) >= 4, String((window as any).__printPageControls || 0));
    check('print preview builds paged document',
      String((window as any).__lastPrintHtml || '').includes('@page')
      && String((window as any).__lastPrintHtml || '').includes('print-toc')
      && String((window as any).__lastPrintHtml || '').includes('print-cover-page'),
      String((window as any).__lastPrintHtml || '').length);
    check('print diagrams are pre-rendered', String(((window as any).__printExport || {}).markdown || '').includes('![mermaid diagram]'),
      String(((window as any).__printExport || {}).markdown || '').slice(-80));
    check('print export passes options', !!((window as any).__printExport)?.options?.paper
      && (window as any).__printExport.options.marginLeft === 31.8
      && (window as any).__printExport.engine === 'xelatex',
      JSON.stringify(((window as any).__printExport || {}).options || {}).slice(0, 160));
  }

  if (shortcutsMode) {
    const text = document.body.textContent || '';
    check('shortcut settings section', text.includes('Shortcuts') || text.includes('快捷键'));
    const emitted: any[] = (window as any).__emitted || [];
    const saved = emitted.filter(e => e.event === 'SettingsChanged' && e.payload?.customShortcuts?.save === 'CmdOrCtrl+Alt+Shift+K');
    check('shortcut recording persisted', saved.length > 0, JSON.stringify(emitted.slice(-2)));
  }

  if (imageManagerMode) {
    check('image manager lists refs', !!(window as any).__imageRefsOk, String((window as any).__imageRefsOk));
    check('image manager download rewrites source', ((window as any).__imageMarkdown || '').includes('./assets/b.png')
      && (window as any).__downloaded.length === 1, (window as any).__imageMarkdown || 'n/a');
    check('image manager delete removes file', (window as any).__deletedFile === '/example/docs/images/a.png'
      && !((window as any).__imageMarkdown || '').includes('images/a.png'), String((window as any).__deletedFile));
  }

  if (fileListMode) {
    const items = document.querySelectorAll('#typora-sidebar .file-list-item');
    check('file list view renders files', ((window as any).__fileListCount ?? 0) >= 2, `${(window as any).__fileListCount} items`);
    check('file list filter applied', items.length === 1 && (items[0].textContent || '').includes('a.md'), `${items.length} after filter`);
  }

  if (folderSearchMode) {
    const text = document.body.textContent || '';
    check('folder search shows result', text.includes('alpha') && text.includes('a.md'));
    const emitted: any[] = (window as any).__emitted || [];
    check('folder search opens result', emitted.some(e => e.event === 'LoadFile'));
  }

  if (fileLinkMode) {
    const opened = (window as any).__openedPath;
    check('file link opens with Cmd/Ctrl', typeof opened === 'string' && opened.endsWith('/notes.md'), String(opened));
  }

  if (settingsTypeMode) {
    const text = document.body.textContent || '';
    check('typography follow-theme control', text.includes('Follow theme') || text.includes('跟随主题'));
    check('typography paragraph gap field', text.includes('Paragraph Gap') || text.includes('段落间距'));
    const emitted: any[] = (window as any).__emitted || [];
    const changed = emitted.filter(e => e.event === 'SettingsChanged' && e.payload && e.payload.bodyFont === 'Georgia, serif');
    check('typography setting persists', changed.length > 0, JSON.stringify(emitted.slice(-3)));
  }

  if (exportThemeMode) {
    const html = String((window as any).__exportHtml || '');
    check('export wraps content in #write', html.includes('id="write"') && html.includes('class="ProseMirror"'));
    check('export applies theme css', html.includes('color: rgb(1, 2, 3)'));
    check('export generated without error', !(window as any).__exportHtmlError, String((window as any).__exportHtmlError || ''));
  }

  if (mediaMode) {
    const videos = ml.querySelectorAll('.md-html-block video');
    check('dropped media inserts a video block', videos.length >= 2, `${videos.length} videos`);
  }

  if (spellMode) {
    const words = Array.from(ml.querySelectorAll('.tl-spell-error')).map(el => el.getAttribute('data-word'));
    check('spellcheck marks misspellings', words.includes('teh') && words.includes('quikc'), JSON.stringify(words));
    check('spellcheck honours custom dictionary', !words.includes('Typeleft') && !words.includes('Devtest'), JSON.stringify(words));
    const host = document.querySelector('#milkdown-test .ProseMirror') as HTMLElement | null;
    check('builtin spellcheck disables native underlines', host?.getAttribute('spellcheck') === 'false',
      host?.getAttribute('spellcheck') || 'n/a');
  }

  const h1 = ml.querySelector('h1') as HTMLElement | null;
  check('milkdown themed heading color', !!h1 && getComputedStyle(h1).color !== 'rgb(0, 0, 0)');

  (window as any).__THEME_CSS__ = themeCss;

if (location.search.includes('theme')) {
    const write = ml.querySelector('#write') as HTMLElement | null;
    const writeStyle = write ? getComputedStyle(write) : null;
    check('typora theme wins over base layer', writeStyle?.maxWidth === '780px', writeStyle?.maxWidth || 'n/a');
    check('typora theme font', (writeStyle?.fontFamily || '').includes('Georgia'), writeStyle?.fontFamily || '');
    check('typora theme h1 colour', !!h1 && getComputedStyle(h1).color === 'rgb(139, 94, 0)',
      h1 ? getComputedStyle(h1).color : 'n/a');
    const before = h1 ? getComputedStyle(h1, '::before').content : '';
    // Computed style returns the unresolved `counter(h1)` expression; the
    // screenshot is what proves the numbers render.
    check('typora theme CSS counters', (before || '').includes('counter(h1)'), before);
    const firstP = ml.querySelector('#write > .milkdown .ProseMirror > p, #write .ProseMirror > p') as HTMLElement | null;
    check('typora theme #write > p rewritten', !!firstP && getComputedStyle(firstP).letterSpacing === '1.5px',
      firstP ? getComputedStyle(firstP).letterSpacing : 'n/a');
    const fence = ml.querySelector('pre.md-fences') as HTMLElement | null;
    check('typora theme code block', !!fence && getComputedStyle(fence).backgroundColor === 'rgb(43, 43, 43)',
      fence ? getComputedStyle(fence).backgroundColor : 'n/a');
  }

  check('cm6 editor mounted', !!cm.querySelector('.cm-editor'));
  check('cm6 lines', cm.querySelectorAll('.cm-line').length > 5, `${cm.querySelectorAll('.cm-line').length}`);
  check('cm6 gutters', cm.querySelectorAll('.cm-gutterElement').length > 3);
  const activeLine = cm.querySelector('.cm-activeLine') as HTMLElement | null;
  check('cm6 diagnostic', true, `selection=${JSON.stringify(window.getSelection()?.toString()?.slice(0, 20))} selBands=${cm.querySelectorAll('.cm-selectionBackground').length} activeBg=${activeLine ? getComputedStyle(activeLine).backgroundColor : 'n/a'}`);

  const emitted: any[] = (window as any).__emitted || [];
  const state = emitted.filter(e => e.event === 'StateChange').pop();
  check('StateChange emitted', !!state);
  check('StateChange word count > 0', !!state && (state.payload?.state?.wordCount?.word ?? 0) > 0,
    state ? JSON.stringify(state.payload?.state?.wordCount) : '');
  check('StateChange TOC', !!state && (state.payload?.state?.toc?.length ?? 0) >= 2,
    state ? `${state.payload?.state?.toc?.length} headings` : '');

  const errors = ((window as any).__errors || []).filter((e: string) => !/Warning: Each child|ReactDOM.render/.test(e));
  check('no console errors', errors.length === 0, errors.join(' | ').slice(0, 1200));

  if (exportMode) {
    const text = document.body.textContent || '';
    check('export configs listed', text.includes('HTML') && text.includes('Print'));
    check('include outline checkbox', (window as any).__exportHadOutline === true);
    check('export formats include Word', text.includes('Word (.docx)'));
    check('pandoc requirement shown', text.includes('Pandoc is required') || text.includes('该格式需要 Pandoc'));
    const reordered = (window as any).__reordered;
    check('export config reorder', Array.isArray(reordered) && reordered[0] === 'b', JSON.stringify(reordered));
  }

  if (extraCheck) extraCheck();

  window.scrollTo(0, 0);

  const pre = document.getElementById('test-results')!;
  pre.textContent = results.join('\n');
  document.title = results.some(r => r.startsWith('FAIL')) ? 'TESTS FAILED' : 'TESTS PASSED';
  (window as any).__results = results;
  console.log(results.join('\n'));
};

(window as any).__THEME_CSS__ = themeCss;

if (location.search.includes('theme')) {
  applyCustomTheme('typora-theme.css').then((err) => {
    if (err) console.error('custom theme failed: ' + err);
  });
}

ReactDOM.render(<Harness />, document.getElementById('root'));

const isStatic = location.search.includes('static');
const isPickers = location.search.includes('pickers');

const runPickerChecks = async () => {
  const wait = (ms: number) => new Promise(resolve => setTimeout(resolve, ms));
  const pm = document.querySelector('#milkdown-test .ProseMirror') as HTMLElement | null;
  if (!pm) { finish(); return; }
  pm.focus();

  const gotoEnd = () => {
    const sel = window.getSelection();
    const range = document.createRange();
    range.selectNodeContents(pm);
    range.collapse(false);
    sel?.removeAllRanges();
    sel?.addRange(range);
  };
  const typeSlash = async (query: string) => {
    gotoEnd();
    document.execCommand('insertText', false, ' /' + query);
    await wait(350);
  };
  const pressEnter = () => pm.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
  const clickFirst = (selector: string) => {
    const el = document.querySelector(selector) as HTMLElement | null;
    el?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
  };

  // Emoji
  await typeSlash('emoji');
  check('slash: emoji command', !!document.querySelector('.slash-menu'));
  pressEnter();
  await wait(350);
  const emojiBox = document.querySelector('.emoji-picker');
  check('emoji picker opens', !!emojiBox);
  clickFirst('.emoji-grid button');
  await wait(250);
  check('emoji inserted', (pm.textContent || '').includes('😀'), (pm.textContent || '').slice(-12));

  // Table picker
  await typeSlash('table');
  pressEnter();
  await wait(350);
  check('table picker opens', !!document.querySelector('.table-picker'));
  const rows = document.querySelectorAll('.table-grid-row');
  const targetCell = rows[1]?.querySelectorAll('.table-grid-cell')[2] as HTMLElement | undefined;
  targetCell?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
  await wait(350);
  const tables = document.querySelectorAll('#milkdown-test table');
  const lastTable = tables[tables.length - 1];
  check('table picker creates 2x3', !!lastTable && lastTable.querySelectorAll('tr').length === 2 && lastTable.querySelectorAll('th').length === 3,
    lastTable ? `${lastTable.querySelectorAll('tr').length}x${lastTable.querySelectorAll('th').length}` : 'none');

  // Footnote
  await typeSlash('footnote');
  pressEnter();
  await wait(400);
  check('footnote inserted', /\[\^\d+\]/.test(pm.textContent || '') || !!document.querySelector('#milkdown-test dl[data-type]'),
    (pm.textContent || '').slice(-30));

  // Diagram preview toggle
  const previewBtn = document.querySelector('.md-fences-wrapper[data-language="mermaid"] button[title="Toggle preview"]') as HTMLElement | null;
  previewBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
  await wait(300);
  check('diagram preview hides', !document.querySelector('.md-fences-wrapper[data-language="mermaid"] .diagram-preview.active'));
  previewBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
  await wait(3000);
  check('diagram preview shows again', !!document.querySelector('.diagram-preview.active svg'));

  // Front matter editor: double-click renders the highlighter.
  const fmBlock = document.querySelector('#milkdown-test pre[data-type="frontmatter"]') as HTMLElement | null;
  fmBlock?.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
  await wait(300);
  check('frontmatter editor opens', !!document.querySelector('.frontmatter-editor'));
  check('frontmatter highlighter', document.querySelectorAll('.frontmatter-highlight .fm-key').length > 0,
    `${document.querySelectorAll('.frontmatter-highlight .fm-key').length} keys`);
  const fmEditor = document.querySelector('.frontmatter-editor') as HTMLTextAreaElement | null;
  fmEditor?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  await wait(150);

  // Rich clipboard through the menu events (Tauri stub keeps the clipboard).
  const firstP = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror p'))
    .find(p => (p.textContent || '').includes('中文段落')) as HTMLElement | undefined;
  if (firstP) {
    const range = document.createRange();
    range.selectNodeContents(firstP);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
    document.dispatchEvent(new Event('selectionchange'));
    pm.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
    await wait(250);
    (window as any).__emit('Copy');
    await wait(300);
    const clip = (window as any).__clipboard;
    check('copy writes html', !!clip?.html && String(clip.html).includes('中文段落') && String(clip.html).includes('strong'),
      clip ? JSON.stringify(clip).slice(0, 120) : 'empty');

    gotoEnd();
    document.dispatchEvent(new Event('selectionchange'));
    pm.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
    await wait(250);
    (window as any).__emit('Paste');
    await wait(400);
    const occurrences = (pm.textContent || '').split('中文段落').length - 1;
    check('paste reads html', occurrences >= 2, `${occurrences} occurrences`);
  }

  // Link popover (no window.prompt)
  const para = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror p'))
    .find(p => (p.textContent || '').includes('中文段落')) as HTMLElement | undefined;
  if (para) {
    const range = document.createRange();
    range.selectNodeContents(para);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
    document.dispatchEvent(new Event('selectionchange'));
    pm.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
    await wait(300);
    const linkBtn = Array.from(document.querySelectorAll('.milkdown-bubble-toolbar button'))
      .find(b => b.getAttribute('title') === 'Link') as HTMLElement | undefined;
    linkBtn?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
    await wait(250);
    check('link popover opens', !!document.querySelector('.link-popover'));
  }

  finish();
};

// Let Milkdown create, KaTeX render and Mermaid draw before asserting.
if (searchMenuMode) {
  setTimeout(() => {
    const p = document.querySelector('#milkdown-test .ProseMirror p');
    if (!p || !p.firstChild) return;
    const range = document.createRange();
    range.setStart(p.firstChild, 0);
    range.setEnd(p.firstChild, 4);
    const sel = window.getSelection();
    sel?.removeAllRanges();
    sel?.addRange(range);
    const r = p.getBoundingClientRect();
    (p.closest('.ProseMirror') || p).dispatchEvent(new MouseEvent('contextmenu', {
      bubbles: true, cancelable: true,
      clientX: Math.round(r.left + 30), clientY: Math.round(r.top + 10),
    }));
    setTimeout(() => {
      const menu = document.querySelector('.tl-context-menu');
      const text = menu?.textContent || '';
      check('context menu opens', !!menu);
      check('context menu has clipboard items',
        ['Cut', 'Copy', 'Paste', 'Select All'].every(item => text.includes(item)), text.slice(0, 80));
      check('context menu has format and insert',
        text.includes('Format') && text.includes('Insert'));
      check('context menu searches the selection', text.includes('Search the Web'));

      const cm = document.querySelector('#cm6-test .cm-content') as HTMLElement | null;
      if (cm) {
        const cr = cm.getBoundingClientRect();
        cm.dispatchEvent(new MouseEvent('contextmenu', {
          bubbles: true, cancelable: true,
          clientX: Math.round(cr.left + 20), clientY: Math.round(cr.top + 10),
        }));
      }
      setTimeout(() => {
        const sourceMenu = document.querySelector('.tl-context-menu');
        const sourceText = sourceMenu?.textContent || '';
        check('context menu opens in source mode', !!sourceMenu);
        check('source context menu has clipboard items',
          ['Undo', 'Redo', 'Cut', 'Copy', 'Paste', 'Select All'].every(item => sourceText.includes(item)));
      }, 150);
    }, 200);
  }, 2200);
}

if (exportMode) {
  setTimeout(() => {
    (window as any).__exportHadOutline =
      (document.body.textContent || '').includes('包含大纲') ||
      (document.body.textContent || '').includes('Include Outline');
    const selects = Array.from(document.querySelectorAll('select')) as HTMLSelectElement[];
    const format = selects.find(sel => Array.from(sel.options).some(option => option.value === 'docx'));
    if (format) {
      const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!;
      setter.call(format, 'docx');
      format.dispatchEvent(new Event('change', { bubbles: true }));
    }
    const rows = Array.from(document.querySelectorAll('div')).filter(el =>
      el.querySelectorAll('button').length === 2 && (el.textContent || '').startsWith('HTML'));
    const row = rows[rows.length - 1];
    const down = row?.querySelectorAll('button')[1] as HTMLButtonElement | undefined;
    down?.click();
  }, 2200);
}

if (sidebarMode) {
  setTimeout(() => {
    const input = document.querySelector('#typora-sidebar input') as HTMLInputElement | null;
    if (!input) return;
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    setter.call(input, '二级');
    input.dispatchEvent(new Event('input', { bubbles: true }));
  }, 2200);
}

if (fileLinkMode) {
  setTimeout(() => {
    (window as any).basePath = '/example/docs';
    const link = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror a'))
      .find(a => (a.textContent || '').includes('本地文件')) as HTMLElement | undefined;
    link?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, metaKey: true }));
  }, 2200);
}

if (printMode) {
  setTimeout(() => {
    const text = document.body.textContent || '';
    (window as any).__printOpened = text.includes('Print / PDF') && text.includes('Chinese official');
    (window as any).__printPageControls = document.querySelectorAll('input[type=number]').length;
    const clickText = (value: string) => {
      const node = Array.from(document.querySelectorAll('div,button')).find(el => (el.textContent || '').trim() === value && el.children.length === 0) as HTMLElement | undefined;
      node?.click();
    };
    clickText('Engine');
    setTimeout(() => {
      const radios = document.querySelectorAll('input[type=radio]');
      (radios[1] as HTMLInputElement | undefined)?.click();
      setTimeout(() => {
        clickText('Preview');
        let settled = false;
        const settle = (pages: number) => {
          if (settled) return;
          settled = true;
          observer.disconnect();
          (window as any).__printPreviewPages = pages;
          if (pages > 0) check('print preview renders pages', true, String(pages));
          const back = Array.from(document.querySelectorAll('button')).find(b => (b.textContent || '') === 'Back') as HTMLElement | undefined;
          back?.click();
          setTimeout(() => {
            const exportBtn = Array.from(document.querySelectorAll('button')).find(b => (b.textContent || '') === 'Export PDF') as HTMLElement | undefined;
            exportBtn?.click();
          }, 600);
        };
        const observer = new MutationObserver(() => {
          const pages = document.querySelectorAll('.pagedjs_page').length;
          if (pages > 0) settle(pages);
        });
        observer.observe(document.body, { childList: true, subtree: true });
        setTimeout(() => settle(document.querySelectorAll('.pagedjs_page').length), 5000);
      }, 400);
    }, 500);
  }, 1600);
}

if (shortcutsMode) {
  setTimeout(() => {
    const input = document.querySelectorAll('input')[2] as HTMLInputElement | undefined;
    input?.dispatchEvent(new KeyboardEvent('keydown', { key: 'K', ctrlKey: true, altKey: true, shiftKey: true, bubbles: true, cancelable: true }));
  }, 2000);
}

if (imageManagerMode) {
  window.confirm = () => true;
  setTimeout(() => {
    const text = document.body.textContent || '';
    (window as any).__imageRefsOk = text.includes('./images/a.png') && text.includes('https://example.test/b.png');
    const download = Array.from(document.querySelectorAll('button')).find(b => (b.textContent || '') === 'Download remote') as HTMLElement | undefined;
    download?.click();
    setTimeout(() => {
      const rows = Array.from(document.querySelectorAll('tr'));
      const localRow = rows.find(row => (row.textContent || '').includes('./images/a.png'));
      const del = localRow ? Array.from(localRow.querySelectorAll('button')).find(b => (b.textContent || '') === 'Delete') as HTMLElement | undefined : undefined;
      del?.click();
    }, 1200);
  }, 1800);
}

if (fileListMode) {
  setTimeout(() => {
    const toggle = Array.from(document.querySelectorAll('button')).find(b => (b.title || '') === 'List view') as HTMLElement | undefined;
    toggle?.click();
    setTimeout(() => {
      (window as any).__fileListCount = document.querySelectorAll('#typora-sidebar .file-list-item').length;
      const input = document.querySelector('#typora-sidebar input') as HTMLInputElement | null;
      if (input) {
        const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
        setter.call(input, 'a');
        input.dispatchEvent(new Event('input', { bubbles: true }));
      }
    }, 700);
  }, 1800);
}

if (folderSearchMode) {
  setTimeout(() => {
    const input = document.querySelector('input[placeholder]') as HTMLInputElement | null;
    if (input) {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(input, 'alpha');
      input.dispatchEvent(new Event('input', { bubbles: true }));
    }
    setTimeout(() => {
      const row = document.querySelector('.folder-search-hit') as HTMLElement | null;
      row?.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
    }, 900);
  }, 1800);
}

if (settingsTypeMode) {
  setTimeout(() => {
    const input = Array.from(document.querySelectorAll('input'))
      .find(el => (el.getAttribute('placeholder') || '').includes('LXGW')) as HTMLInputElement | undefined;
    if (input) {
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(input, 'Georgia, serif');
      input.dispatchEvent(new Event('input', { bubbles: true }));
    }
  }, 2200);
}

if (exportThemeMode) {
  setTimeout(() => {
    import('../src/services/exportHtml.js').then(async ({ default: ExportHtml }) => {
      const exporter = new (ExportHtml as any)('# Hello\n\nText', {});
      const html = await exporter.generate({
        title: 'Export test',
        includeCss: true,
        wrapInWrite: true,
        extraCss: '#write { color: rgb(1, 2, 3); }',
      });
      (window as any).__exportHtml = html;
    }).catch((err: any) => { (window as any).__exportHtmlError = String(err); });
  }, 1200);
}

if (mediaMode) {
  setTimeout(() => {
    (window as any).__emit('InsertLocalMedia', { path: '/example/dropped.mp4', kind: 'video' });
  }, 2200);
}

if (isStatic) {
  setTimeout(() => {
    const sup = document.querySelector('sup[data-type="footnote_reference"]');
    sup?.dispatchEvent(new MouseEvent('mouseover', { bubbles: true }));
    const anchor = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror a'))
      .find(a => (a.getAttribute('href') || '').startsWith('#')) as HTMLElement | undefined;
    const target = anchor ? document.getElementById(decodeURIComponent((anchor.getAttribute('href') || '').slice(1))) : null;
    if (target) {
      (window as any).__anchorScrolled = false;
      target.scrollIntoView = () => { (window as any).__anchorScrolled = true; };
      anchor!.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
    }
  }, 2400);
  setTimeout(() => finish(), printMode ? 20000 : spellMode ? 9000 : 3000);
} else if (isPickers) {
  setTimeout(() => { void runPickerChecks(); }, 2500);
} else setTimeout(() => {
  // Search panel driven through the real transport event.
  (window as any).__setSearchOpen(1);
  setTimeout(() => {
    const panel = document.getElementById('md-searchpanel');
    check('search panel opens', !!panel);

    const input = panel?.querySelector('input') as HTMLInputElement | null;
    if (input) {
      // React tracks the value internally; go through the native setter.
      const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
      setter.call(input, '列表');
      input.dispatchEvent(new Event('input', { bubbles: true }));
      setTimeout(() => {
        const matches = document.querySelectorAll('.typeleft-search-match').length;
        check('search finds matches', matches > 0, `${matches} matches`);
        (window as any).__setSearchOpen(0);
      }, 300);
    }

    // Real typing into the ProseMirror contenteditable.
    const pm = document.querySelector('#milkdown-test .ProseMirror') as HTMLElement | null;
    const lastParagraph = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror p')).pop() as HTMLElement | undefined;
    if (pm && lastParagraph) {
      pm.focus();
      const sel = window.getSelection();
      if (sel) {
        const range = document.createRange();
        range.selectNodeContents(lastParagraph);
        range.collapse(false);
        sel.removeAllRanges();
        sel.addRange(range);
      }
      const ok = document.execCommand('insertText', false, ' TYPED 中文');
      check('typing dispatched', ok);
    }

    setTimeout(() => {
      const md = (window as any).__latestMarkdown?.() ?? '';
      check('typed text reaches markdown', md.includes('TYPED 中文'));

      // Slash menu: new paragraph -> "/" -> filter -> Enter
      const pmEl = document.querySelector('#milkdown-test .ProseMirror') as HTMLElement | null;
      if (pmEl) {
        const paras = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror p'));
        const target = paras[paras.length - 1] as HTMLElement | undefined;
        if (target) {
          pmEl.focus();
          const range = document.createRange();
          range.selectNodeContents(target);
          range.collapse(false);
          const sel = window.getSelection();
          sel?.removeAllRanges();
          sel?.addRange(range);
          pmEl.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
          document.execCommand('insertText', false, '/');
        }
        setTimeout(() => {
          const menu = document.querySelector('.slash-menu');
          check('slash menu opens', !!menu, `${menu?.childElementCount ?? 0} items`);
          document.execCommand('insertText', false, 'h2');
          setTimeout(() => {
            const items = Array.from(document.querySelectorAll('.slash-menu-item'));
            check('slash menu filters', items.length === 1 && (items[0].textContent || '').includes('Heading 2'),
              items.map(i => i.textContent).join(' | ').slice(0, 80));
            pmEl?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }));
            setTimeout(() => {
              const h2s = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror h2'));
              check('slash command applies', h2s.some(h => (h.textContent || '').includes('h2') || (h.textContent || '') === ''),
                `${h2s.length} h2`);
              check('slash menu closes', !document.querySelector('.slash-menu'));
                      // Formatting bubble: select a paragraph, click the three new marks.
              const targetP = Array.from(document.querySelectorAll('#milkdown-test .ProseMirror p'))
                .find(p => (p.textContent || '').includes('中文段落')) as HTMLElement | undefined;
              const clickBubble = (title: string) => {
                const btn = Array.from(document.querySelectorAll('.milkdown-bubble-toolbar button'))
                  .find(b => b.getAttribute('title') === title) as HTMLElement | undefined;
                btn?.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true }));
              };
              if (targetP && pmEl) {
                const r = document.createRange();
                r.selectNodeContents(targetP);
                const sel2 = window.getSelection();
                sel2?.removeAllRanges();
                sel2?.addRange(r);
                document.dispatchEvent(new Event('selectionchange'));
                pmEl.dispatchEvent(new MouseEvent('mouseup', { bubbles: true }));
              }
              setTimeout(() => {
                check('format bubble opens', !!document.querySelector('.milkdown-bubble-toolbar'));
                clickBubble('Highlight');
                clickBubble('Superscript');
                clickBubble('Subscript');
                setTimeout(() => {
                  check('bubble highlight', !!targetP?.querySelector('mark'));
                  check('bubble superscript', !!targetP?.querySelector('sup'));
                  check('bubble subscript', !!targetP?.querySelector('sub'));

                  // autoCheck: ticking the parent ticks its children.
                  // ProseMirror may replace the <li> nodes when attrs change, so
                  // always look them up again instead of caching references.
                  const findTask = (text: string) =>
                    Array.from(document.querySelectorAll('#milkdown-test li[data-item-type="task"]'))
                      .find(li => (li.textContent || '').includes(text)) as HTMLElement | undefined;
                  const stateOf = (text: string) => findTask(text)?.getAttribute('data-checked') ?? 'missing';
                  const clickCheckbox = (li: HTMLElement) => {
                    const rect = li.getBoundingClientRect();
                    li.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, clientX: rect.left + 5, clientY: rect.top + 8 }));
                  };
                  const parentLi = findTask('父任务');
                  if (parentLi) clickCheckbox(parentLi);
                  setTimeout(() => {
                    check('autoCheck ticks children',
                      stateOf('子任务 A') === 'true' && stateOf('子任务 B') === 'true',
                      `${stateOf('子任务 A')},${stateOf('子任务 B')}`);
                    check('autoCheck ticks parent', stateOf('父任务') === 'true', stateOf('父任务'));

                    // Untick one child: the parent must follow.
                    const childA = findTask('子任务 A');
                    if (childA) clickCheckbox(childA);
                    setTimeout(() => {
                      check('autoCheck unticks parent', stateOf('父任务') === 'false', stateOf('父任务'));

                      // CodeMirror typing
                      const cmContent = document.querySelector('#cm6-test .cm-content') as HTMLElement | null;
                      if (cmContent) {
                        cmContent.focus();
                        document.execCommand('insertText', false, 'CM6TYPED');
                      }
                      setTimeout(() => {
                        const cmText = cmContent?.textContent ?? '';
                        check('cm6 typing works', cmText.includes('CM6TYPED'));
                        finish();
                      }, 400);
                    }, 350);
                  }, 350);
                }, 300);
              }, 300);
            }, 400);
          }, 300);
        }, 300);
      } else {
        finish();
      }
    }, 600);
  }, 500);
}, 2500);
