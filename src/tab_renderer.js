let stripNode, homeNode, homeIndex = 0, scrollTarget = null;
const tabNodes = new Map();
let stripNaturalWidth = 0;
function layoutTabs() {
  if (!stripNode) return;
  const children = [...tabBar.children].filter(node => !node.hidden);
  const gap = parseFloat(getComputedStyle(tabBar).columnGap) || 0;
  const reserved = children.reduce((sum, node) => {
    if (node === stripNode) return sum;
    if (node.classList.contains('spacer')) return sum + (parseFloat(getComputedStyle(node).minWidth) || 0);
    return sum + node.getBoundingClientRect().width;
  }, gap * Math.max(0, children.length - 1));
  const available = Math.max(0, tabBar.clientWidth - reserved);
  const width = Math.min(stripNaturalWidth, available) + 'px';
  if (stripNode.style.width !== width) stripNode.style.width = width;
}

function initializeTabBar() {
  homeNode = document.createElement('button');
  homeNode.className = 'home-tab';
  homeNode.innerHTML = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path d="M2 7.5 8 2l6 5.5M4 6v8h3V10h2v4h3V6"/></svg>';
  homeNode.onclick = () => send('switch:' + homeIndex);
  stripNode = document.createElement('div');
  stripNode.className = 'tab-strip';
  stripNode.addEventListener('scrollend', () => { scrollTarget = null; });
  const add = document.createElement('button');
  add.className = 'plus'; add.textContent = '+'; add.onclick = () => send('new');
  const spacer = document.createElement('div');
  spacer.className = 'spacer';
  let dragStart;
  spacer.onpointerdown = event => {
    if (event.button !== 0) return;
    dragStart = { x: event.clientX, y: event.clientY };
    spacer.setPointerCapture(event.pointerId);
  };
  spacer.onpointermove = event => {
    if (!dragStart || !event.buttons) return;
    if (Math.hypot(event.clientX - dragStart.x, event.clientY - dragStart.y) > 5) {
      dragStart = null;
      if (spacer.hasPointerCapture(event.pointerId)) spacer.releasePointerCapture(event.pointerId);
      send('drag-window');
    }
  };
  spacer.onpointerup = spacer.onpointercancel = () => { dragStart = null; };
  const minimize = document.createElement('button');
  minimize.className = 'window-control'; minimize.innerHTML = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="M4 10h12"/></svg>'; minimize.onclick = () => send('minimize');
  const maximize = document.createElement('button');
  maximize.className = 'window-control'; maximize.innerHTML = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true"><rect x="4" y="4" width="12" height="12" rx="1.5"/></svg>'; maximize.onclick = () => send('maximize');
  const exit = document.createElement('button');
  exit.className = 'window-control'; exit.innerHTML = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15"/></svg>'; exit.onclick = () => send('window-close');
  tabBar.append(homeNode, stripNode, add, spacer, minimize, maximize, exit);
  new ResizeObserver(() => layoutTabs()).observe(tabBar);
  return { add, minimize, maximize, exit };
}

function createTabNode() {
  const node = document.createElement('div');
  const icon = document.createElement('span');
  icon.className = 'tab-icon';
  const select = document.createElement('button');
  select.className = 'tab-select';
  const lock = document.createElement('button');
  lock.className = 'tab-lock';
  const close = document.createElement('button');
  close.className = 'tab-close';
  close.innerHTML = '<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><path d="m5 5 10 10M15 5 5 15"/></svg>';
  const record = { node, icon, select, lock, close, index: 0, item: null, iconKey: '', awake: null };
  select.onclick = () => send('switch:' + record.index);
  lock.onclick = () => send('awake:' + record.index);
  close.onclick = () => send('close:' + record.index);
  node.onclick = event => { if (!event.target.closest('button')) send('switch:' + record.index); };
  node.oncontextmenu = event => showTabMenu(event, record.item);
  node.append(icon, select, lock, close);
  return record;
}

function updateTabIcon(record, item) {
  let mark = brandIcon(item.address);
  if (!mark && (!item.address || item.address.startsWith('elite://') || item.address === 'about:blank')) {
    const title = (item.title || '').trim().toLowerCase();
    if (title === 'twitch') mark = brandIcon('https://www.twitch.tv');
    else if (title === 'youtube') mark = brandIcon('https://www.youtube.com');
  }
  let fallback = (item.title || 'W').trim().charAt(0) || 'W';
  let source = '';
  const internal = item.address === 'elite://newtab' || item.address === 'about:blank';
  if (!mark && !internal) {
    try {
      const url = new URL(item.address);
      if (url.protocol === 'http:' || url.protocol === 'https:') source = item.icon || url.origin + '/favicon.ico';
    } catch (_) {}
  }
  const key = mark || (internal ? 'newtab' : source || 'letter:' + fallback);
  if (key === record.iconKey) return;
  record.iconKey = key;
  const icon = record.icon;
  icon.className = 'tab-icon' + (mark ? ' brand-mark' : '');
  if (mark) { icon.innerHTML = mark; return; }
  if (internal) {
    icon.innerHTML = '<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><rect x="2" y="3" width="12" height="10" rx="2"/><path d="M2 6h12M5 4.5h1"/></svg>';
    return;
  }
  icon.textContent = fallback;
  if (!source) return;
  const image = document.createElement('img');
  image.alt = '';
  image.onload = () => { if (record.iconKey === key) icon.replaceChildren(image); };
  image.src = source;
}

let tabControls;
window.renderTabs = (names, activeIndex) => {
  if (activeIndex !== renderedActive) wheelTarget = activeIndex;
  renderedNames = names;
  renderedActive = activeIndex;
  if (!stripNode) tabControls = initializeTabBar();
  homeIndex = names.findIndex(item => item.home);
  homeNode.hidden = homeIndex < 0;
  homeNode.classList.toggle('active', homeIndex === activeIndex);
  homeNode.title = t('home');
  homeNode.setAttribute('aria-label', t('home'));
  tabControls.add.title = t('newTabAction');
  tabControls.minimize.title = t('minimize');
  tabControls.maximize.title = t('maximize');
  tabControls.exit.title = t('closeWindow');

  const visible = names.map((item, index) => ({ item, index })).filter(({ item }) => !item.home);
  const ids = new Set(visible.map(({ item }) => item.id));
  for (const [id, record] of tabNodes) {
    if (!ids.has(id)) { record.node.remove(); tabNodes.delete(id); }
  }
  stripNaturalWidth = Math.max(0, visible.length * 170 + (visible.length - 1) * 5);
  layoutTabs();
  visible.forEach(({ item, index }, position) => {
    let record = tabNodes.get(item.id);
    if (!record) { record = createTabNode(); tabNodes.set(item.id, record); }
    record.index = index;
    record.item = item;
    const classes = 'tab-item ' + (item.keepAwake ? 'awake' : 'asleep') + (index === activeIndex ? ' active' : '');
    if (record.node.className !== classes) record.node.className = classes;
    const title = item.address === 'elite://newtab' ? t('newTab') : item.title;
    record.node.title = title;
    if (record.select.textContent !== title) record.select.textContent = title;
    record.select.title = title;
    record.close.title = t('closeTab');
    record.lock.title = item.keepAwake ? t('sleep') : t('keepAwake');
    record.lock.setAttribute('aria-label', record.lock.title);
    if (record.awake !== item.keepAwake) {
      record.awake = item.keepAwake;
      record.lock.innerHTML = item.keepAwake ? lockOpen : lockClosed;
    }
    updateTabIcon(record, item);
    if (stripNode.children[position] !== record.node) {
      stripNode.insertBefore(record.node, stripNode.children[position] || null);
    }
  });
  if (tabMode === 'scroll' && previousActive !== activeIndex) {
    const active = stripNode.querySelector('.tab-item.active');
    if (active) {
      const left = active.offsetLeft;
      const right = left + active.offsetWidth;
      const base = scrollTarget ?? stripNode.scrollLeft;
      let target = base;
      if (left < target) target = left;
      else if (right > target + stripNode.clientWidth) target = right - stripNode.clientWidth;
      target = Math.max(0, Math.min(target, stripNode.scrollWidth - stripNode.clientWidth));
      if (target !== base) {
        const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        scrollTarget = target;
        stripNode.scrollTo({ left: target, behavior: reduced ? 'instant' : 'smooth' });
      }
    }
  }
  previousActive = activeIndex;
};
