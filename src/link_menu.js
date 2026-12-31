(() => {
  if (!/^https?:$/.test(location.protocol)) return;
  const labels = {
    tr: 'Yeni sekmede aç', en: 'Open in new tab',
    de: 'In neuem Tab öffnen', es: 'Abrir en una pestaña nueva'
  };
  let language = '__LANGUAGE__', menu = null;
  window.__eliteSetLinkLanguage = value => { if (labels[value]) language = value; };
  const close = () => { if (menu) { menu.remove(); menu = null; } };
  const linkAt = event => {
    const anchor = event.composedPath().find(node => node instanceof HTMLAnchorElement && node.href);
    return anchor && /^https?:\/\//i.test(anchor.href) ? anchor.href : null;
  };
  const open = url => { close(); if (window.ipc) window.ipc.postMessage(token + '|background-tab:' + url); };
  window.addEventListener('contextmenu', event => {
    if (!event.isTrusted) return;
    const url = linkAt(event);
    close();
    if (!url) return;
    event.preventDefault(); event.stopImmediatePropagation();
    menu = document.createElement('div');
    menu.style.cssText = 'position:fixed;z-index:2147483647;display:block';
    const root = menu.attachShadow({mode:'closed'});
    const style = document.createElement('style');
    style.textContent = 'button{font:13px "Segoe UI",sans-serif;background:#292c31;color:#f2f3f5;border:1px solid #51565e;border-radius:8px;padding:10px 14px;cursor:pointer;box-shadow:0 4px 14px #0005}button:hover,button:focus-visible{background:#3b4148;outline:1px solid #7dc5b1}';
    const button = document.createElement('button');
    button.type = 'button'; button.textContent = labels[language] || labels.tr;
    button.onclick = () => open(url);
    root.append(style, button);
    document.documentElement.append(menu);
    const bounds = menu.getBoundingClientRect();
    menu.style.left = Math.max(0, Math.min(event.clientX, innerWidth - bounds.width)) + 'px';
    menu.style.top = Math.max(0, Math.min(event.clientY, innerHeight - bounds.height)) + 'px';
    button.focus({preventScroll:true});
  }, true);
  window.addEventListener('click', event => {
    if (!event.isTrusted || !(event.ctrlKey || event.metaKey) || event.button !== 0) return;
    const url = linkAt(event);
    if (url) { event.preventDefault(); event.stopImmediatePropagation(); open(url); }
  }, true);
  window.addEventListener('auxclick', event => {
    if (!event.isTrusted || event.button !== 1) return;
    const url = linkAt(event);
    if (url) { event.preventDefault(); event.stopImmediatePropagation(); open(url); }
  }, true);
  window.addEventListener('mousedown', event => {
    if (menu && !event.composedPath().includes(menu)) close();
    if (event.isTrusted && event.button === 1 && linkAt(event)) event.preventDefault();
  }, true);
  window.addEventListener('keydown', event => { if (event.key === 'Escape') close(); }, true);
  window.addEventListener('scroll', close, true);
  window.addEventListener('blur', close);
})();
