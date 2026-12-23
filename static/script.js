/* Accessible progressive enhancements for the Zola-rendered portfolio. */
(() => {
  'use strict';

  const root = document.documentElement;
  const reducedMotion = window.matchMedia('(prefers-reduced-motion: reduce)');
  const header = document.getElementById('header');
  const menu = document.getElementById('site-menu');
  const menuToggle = document.getElementById('navMenuBtn');
  const search = document.getElementById('searchModal');
  const dialogs = [menu, search].filter(Boolean);
  const dialogOpeners = new WeakMap();
  const closingDialogs = new WeakMap();
  const supportsDialogs = menu && typeof menu.showModal === 'function';

  // The inline sitemap and all Markdown remain visible in older browsers.
  if (supportsDialogs) root.classList.add('js');

  function syncDialogState() {
    document.body.classList.toggle('dialog-open', dialogs.some(dialog => dialog.open));
    menuToggle.setAttribute('aria-expanded', String(menu.open));
    syncSearchExpanded();
    header.classList.remove('header--hidden');
    document.dispatchEvent(new CustomEvent('portfolio:dialogstate'));
  }

  function markMenuLocation() {
    // Published pages already identify their collection. Only home has local links.
    const links = menu.querySelectorAll('.nav-overlay__menu a[href^="#"]');
    if (!links.length) return;
    const readingLine = Math.max(header.offsetHeight + 24, window.innerHeight / 3);
    // The last sheet, Contact, can be too short to reach the reading line.
    const atBottom = window.scrollY + window.innerHeight >= root.scrollHeight - 2;
    let current;
    for (const section of document.querySelectorAll('main > section, footer.contact')) {
      if (!atBottom && section.getBoundingClientRect().top > readingLine) break;
      current = section.id;
    }
    for (const link of links) {
      if (link.hash === `#${current}`) link.setAttribute('aria-current', 'location');
      else link.removeAttribute('aria-current');
    }
  }

  function closeDialog(dialog, immediate = false) {
    if (!dialog.open) return Promise.resolve();
    if (closingDialogs.has(dialog) && !immediate) return closingDialogs.get(dialog);
    const finish = () => {
      dialog.close();
      dialog.inert = false;
      dialog.classList.remove('is-closing', 'is-handoff');
      closingDialogs.delete(dialog);
      // During a handoff the incoming dialog owns the scroll lock.
      if (!immediate) syncDialogState();
    };
    if (immediate || reducedMotion.matches) {
      finish();
      return Promise.resolve();
    }
    dialog.inert = true;
    dialog.classList.add('is-closing');
    const transitions = dialog.getAnimations?.({ subtree: true }) || [];
    const pending = Promise.allSettled(transitions.map(animation => animation.finished)).then(() => {
      if (closingDialogs.get(dialog) === pending) finish();
    });
    closingDialogs.set(dialog, pending);
    return pending;
  }

  function openDialog(dialog) {
    const outgoing = dialogs.find(other => other !== dialog && other.open);
    if (dialog === menu || outgoing === menu) dialogOpeners.set(dialog, menuToggle);
    else if (!dialog.open) dialogOpeners.set(dialog, document.activeElement);
    closingDialogs.delete(dialog);
    dialog.inert = false;
    dialog.classList.remove('is-closing');
    dialog.classList.toggle('is-handoff', Boolean(outgoing));
    if (dialog === menu) markMenuLocation();
    // Keep the page inert throughout a handoff, avoiding a full-page style pass.
    if (!dialog.open) dialog.showModal();
    if (outgoing) closeDialog(outgoing, true);
    if (dialog === menu) {
      const list = menu.querySelector('.nav-overlay__menu');
      const current = list.querySelector('[aria-current="location"]');
      list.scrollTop = current ? current.offsetTop - (list.clientHeight - current.offsetHeight) / 2 : 0;
    }
    syncDialogState();
  }

  if (supportsDialogs) {
    menuToggle.setAttribute('aria-haspopup', 'dialog');
    menuToggle.setAttribute('aria-controls', menu.id);
    menuToggle.setAttribute('aria-expanded', 'false');
    menuToggle.addEventListener('click', event => {
      event.preventDefault();
      openDialog(menu);
    });

    dialogs.forEach(dialog => {
      dialog.querySelectorAll('[data-close-dialog]').forEach(button => {
        button.hidden = false;
        button.addEventListener('click', () => closeDialog(dialog));
      });
      dialog.addEventListener('close', () => {
        syncDialogState();
        // Instant closes can fire before focus leaves the outgoing dialog.
        const focus = document.activeElement;
        if (!dialogs.some(other => other.open) && (focus === document.body || dialog.contains(focus))) {
          dialogOpeners.get(dialog)?.focus({ preventScroll: true });
        }
      });
      dialog.addEventListener('cancel', event => {
        event.preventDefault();
        closeDialog(dialog);
      });
      // Backdrop clicks close; clicks in a scrolled sheet do not.
      let pointerStartedOutside = false;
      const outside = event => {
        const bounds = dialog.getBoundingClientRect();
        return event.clientX < bounds.left || event.clientX > bounds.right ||
          event.clientY < bounds.top || event.clientY > bounds.bottom;
      };
      dialog.addEventListener('pointerdown', event => {
        pointerStartedOutside = event.target === dialog && outside(event);
      });
      dialog.addEventListener('click', event => {
        if (pointerStartedOutside && event.target === dialog && outside(event)) closeDialog(dialog);
        pointerStartedOutside = false;
      });
    });

    menu.querySelectorAll('a[href^="#"]').forEach(link => {
      link.addEventListener('click', async event => {
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        event.preventDefault();
        await closeDialog(menu);
        if (dialogs.some(dialog => dialog.open)) return;
        const target = document.getElementById(link.hash.slice(1));
        if (!target) return;
        history.pushState(null, '', link.hash);
        scrollToTarget(target);
      });
    });
  }

  // Accessible experience tabs. All entries are ordinary articles without JS.
  const panels = [...document.querySelectorAll('.experience-entry')];
  const tabList = document.getElementById('experienceTabs');
  const narrowLayout = matchMedia('(max-width: 768px)');
  const tabs = [];

  function positionExperience(selected) {
    if (!narrowLayout.matches) {
      tabList.style.setProperty('--tab-top', `${selected.offsetTop}px`);
      return;
    }
    // Only move the strip. Scrolling ancestors would also move the page.
    const left = selected.offsetLeft;
    const right = left + selected.offsetWidth;
    if (left < tabList.scrollLeft) tabList.scrollLeft = left;
    else if (right > tabList.scrollLeft + tabList.clientWidth) tabList.scrollLeft = right - tabList.clientWidth;
  }

  function selectExperience(index, focus = false) {
    panels.forEach((panel, position) => {
      panel.hidden = position !== index;
      tabs[position].setAttribute('aria-selected', String(position === index));
      tabs[position].tabIndex = position === index ? 0 : -1;
    });
    if (focus) tabs[index].focus({ preventScroll: true });
    positionExperience(tabs[index]);
  }

  if (tabList && panels.length > 1) {
    tabList.hidden = false;
    tabList.setAttribute('role', 'tablist');
    const updateOrientation = () => tabList.setAttribute('aria-orientation', narrowLayout.matches ? 'horizontal' : 'vertical');
    narrowLayout.addEventListener('change', updateOrientation);
    updateOrientation();
    document.querySelector('.experience-layout').classList.add('is-tabbed');

    panels.forEach((panel, index) => {
      const tab = document.createElement('button');
      tab.type = 'button';
      tab.className = 'company-tab';
      tab.id = `experience-tab-${index}`;
      tab.textContent = panel.dataset.employer;
      tab.setAttribute('role', 'tab');
      tab.setAttribute('aria-controls', panel.id);
      panel.setAttribute('role', 'tabpanel');
      panel.setAttribute('aria-labelledby', tab.id);
      panel.tabIndex = 0;
      tab.addEventListener('click', () => selectExperience(index));
      tab.addEventListener('keydown', event => {
        if (event.altKey || event.ctrlKey || event.metaKey) return;
        let next = index;
        if (event.key === (narrowLayout.matches ? 'ArrowRight' : 'ArrowDown')) next = (index + 1) % panels.length;
        else if (event.key === (narrowLayout.matches ? 'ArrowLeft' : 'ArrowUp')) next = (index - 1 + panels.length) % panels.length;
        else if (event.key === 'Home') next = 0;
        else if (event.key === 'End') next = panels.length - 1;
        else return;
        event.preventDefault();
        selectExperience(next, true);
      });
      tabs.push(tab);
      tabList.append(tab);
    });
    selectExperience(0);
    const resizeTabs = new ResizeObserver(() => positionExperience(tabList.querySelector('[aria-selected="true"]')));
    resizeTabs.observe(tabList);
    tabs.forEach(tab => resizeTabs.observe(tab));
  }

  // Keep the native scroll-snap strip in charge of swipes and focus.
  function setupSkillStack(stack) {
    const controls = stack.parentElement.querySelector('.stack-controls');
    const [previous, next] = controls.querySelectorAll('button');
    const counter = controls.querySelector('.stack-position');
    const status = controls.querySelector('output');
    let cards, stops, current;
    let navigating = false;

    function update(index) {
      current = cards[index];
      previous.setAttribute('aria-disabled', String(index === 0));
      next.setAttribute('aria-disabled', String(index === cards.length - 1));
      counter.textContent = `${index + 1} / ${cards.length}`;
      const label = current.querySelector('.stack__label').textContent.trim();
      const announcement = `${label}, ${index + 1} of ${cards.length}`;
      if (status.textContent !== announcement) status.textContent = announcement;
    }

    function goTo(card, behavior = reducedMotion.matches ? 'instant' : 'smooth') {
      if (!card) return;
      if (controls.hidden) {
        current = card;
        return;
      }
      const index = cards.indexOf(card);
      // Repeated presses advance from the requested card during a smooth scroll.
      navigating = behavior === 'smooth' && 'onscrollend' in stack && Math.abs(stack.scrollLeft - stops[index]) > 1;
      update(index);
      stack.scrollTo({ left: stops[index], behavior });
    }

    function syncPosition() {
      if (controls.hidden || navigating) return;
      const left = stack.scrollLeft;
      const nearest = stops.reduce((best, stop, index) =>
        Math.abs(stop - left) < Math.abs(stops[best] - left) ? index : best, 0);
      if (cards[nearest] !== current) update(nearest);
    }

    function measure() {
      navigating = false;
      cards = [...stack.querySelectorAll('.stack__card')];
      const width = stack.clientWidth;
      const max = stack.scrollWidth - width;
      controls.hidden = !narrowLayout.matches || max <= 0 || cards.length < 2;
      if (controls.hidden) {
        stack.removeAttribute('tabindex');
        return;
      }
      stack.tabIndex = 0;
      // The first and last card can't fully center against the scroll limits.
      stops = cards.map(card => Math.max(0, Math.min(max, card.offsetLeft + (card.offsetWidth - width) / 2)));
      if (cards.includes(current)) goTo(current, 'instant');
      else syncPosition();
    }

    function step(direction) {
      goTo(cards[cards.indexOf(current) + direction]);
    }

    function onKey(event) {
      if (controls.hidden || event.altKey || event.ctrlKey || event.metaKey) return;
      if (event.key === 'ArrowLeft') step(-1);
      else if (event.key === 'ArrowRight') step(1);
      else if (event.key === 'Home') goTo(cards[0]);
      else if (event.key === 'End') goTo(cards[cards.length - 1]);
      else return;
      event.preventDefault();
      // A search jump may have focused the card that's now scrolling away.
      if (event.target.matches('.stack__card')) stack.focus({ preventScroll: true });
    }

    previous.addEventListener('click', () => step(-1));
    next.addEventListener('click', () => step(1));
    controls.addEventListener('keydown', onKey);
    stack.addEventListener('keydown', onKey);
    stack.addEventListener('scroll', syncPosition, { passive: true });
    stack.addEventListener('scrollend', () => {
      navigating = false;
      syncPosition();
    });
    new ResizeObserver(measure).observe(stack);
    new MutationObserver(measure).observe(stack, { childList: true });
    measure();
    return goTo;
  }

  const skillStack = document.getElementById('skills-stack');
  const goToSkill = skillStack && setupSkillStack(skillStack);

  // Adapt the two confirmed claims in ClaimLedger's mini_stale_001 example.
  function setupClaimTimeline(figure) {
    const range = figure.querySelector('input');
    const month = figure.querySelector('time');
    const output = figure.querySelector('output');
    const memories = figure.querySelectorAll('[data-city]');
    const fullDate = new Intl.DateTimeFormat('en-US', { month: 'long', year: 'numeric' });
    const stampDate = new Intl.DateTimeFormat('en-US', { month: 'short', year: 'numeric' });
    let touchStart;

    function update() {
      const date = new Date(2024, range.valueAsNumber, 1);
      // The old address stops being valid on the day of the move, January 1, 2025.
      const valid = memories[date.getFullYear() === 2024 ? 0 : 1];
      month.dateTime = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}`;
      month.textContent = fullDate.format(date);
      output.value = valid.dataset.city;
      valid.querySelector('.claim-timeline__date').textContent = stampDate.format(date).toUpperCase();
      memories.forEach(memory => memory.toggleAttribute('data-valid', memory === valid));
      range.setAttribute('aria-valuetext', `${month.textContent}, ${output.value}`);
    }

    range.addEventListener('input', update);
    // On narrow touch tracks, Chromium can leave a one-tick swipe just short of
    // the next value. Preserve the native range behavior, then complete that
    // horizontal gesture when the native control has not moved at all.
    range.addEventListener('pointerdown', event => {
      if (event.pointerType === 'touch' && event.isPrimary) {
        touchStart = { id: event.pointerId, x: event.clientX, y: event.clientY, value: range.valueAsNumber };
      }
    }, { passive: true });
    range.addEventListener('pointerup', event => {
      if (!touchStart || event.pointerId !== touchStart.id) return;
      const start = touchStart;
      touchStart = null;
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;
      const tick = range.clientWidth / (Number(range.max) - Number(range.min) + 1);
      if (Math.abs(dx) <= Math.abs(dy) || Math.abs(dx) < Math.max(8, tick * .55) || range.valueAsNumber !== start.value) return;
      const next = Math.max(Number(range.min), Math.min(Number(range.max), start.value + (dx > 0 ? 1 : -1)));
      if (next === start.value) return;
      range.value = String(next);
      range.dispatchEvent(new Event('input', { bubbles: true }));
    });
    range.addEventListener('pointercancel', () => { touchStart = null; });
    range.addEventListener('lostpointercapture', () => { touchStart = null; });
    range.addEventListener('focus', () => {
      if (range.matches(':focus-visible') && figure.offsetHeight + header.offsetHeight < innerHeight) {
        figure.scrollIntoView({ block: 'nearest', behavior: 'instant' });
      }
    });
    window.addEventListener('pageshow', update);
    update();
    figure.querySelector('.claim-timeline__control').hidden = false;
  }
  document.querySelectorAll('.claim-timeline').forEach(setupClaimTimeline);

  function revealHashTarget() {
    let id;
    try { id = decodeURIComponent(location.hash.slice(1)); } catch { return; }
    const target = document.getElementById(id);
    if (!target) return;
    prepareTarget(target);
    // Back and Forward can leave keyboard focus at the previous search result.
    if (target.hasAttribute('tabindex') && !dialogs.some(dialog => dialog.open)) {
      target.focus({ preventScroll: true });
    }
  }
  window.addEventListener('hashchange', revealHashTarget);
  revealHashTarget();

  // Compact cards retain their complete narrative for no-script and print access.
  // Every project trigger is an ordinary document link.
  if (supportsDialogs) document.querySelectorAll('.project-card__details').forEach(details => {
    details.hidden = true;
  });

  // Search uses the same build-generated representation on every shared route.
  const searchInput = document.getElementById('searchInput');
  const searchResults = document.getElementById('searchResults');
  const searchStatus = document.getElementById('searchStatus');
  const searchToggle = document.getElementById('searchToggle');
  let searchIndex = [];
  try {
    searchIndex = JSON.parse(document.getElementById('portfolio-search-data')?.textContent || '[]')
      .map(item => ({ ...item, text: `${item.title} ${item.section} ${item.text}`.toLowerCase() }));
  } catch (error) {
    console.warn('Portfolio search data could not be read.', error);
  }
  let activeResult = -1;

  function prepareTarget(target) {
    const panel = target.closest('.experience-entry');
    if (panel && tabs.length) selectExperience(panels.indexOf(panel));
    const card = target.closest('.stack__card');
    if (card) goToSkill?.(card);
  }

  function scrollToTarget(target) {
    prepareTarget(target);
    // Resolve any focus-driven reveal or tab entrance before measuring the destination.
    if (!target.hasAttribute('tabindex')) target.tabIndex = -1;
    target.focus({ preventScroll: true });
    const navigation = new CustomEvent('portfolio:navigate', { cancelable: true, detail: { target } });
    if (document.dispatchEvent(navigation)) {
      target.scrollIntoView({ behavior: reducedMotion.matches ? 'instant' : 'smooth', block: 'start' });
    }
  }

  // Ordinary authored fragment links use the same preparation as search/menu links.
  document.addEventListener('click', event => {
    const link = event.target.closest('a[href^="#"]');
    if (!link || event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    if (link.getAttribute('href') === '#site-menu' || link.hasAttribute('download') || link.target && link.target !== '_self') return;
    let id;
    try { id = decodeURIComponent(link.hash.slice(1)); } catch { return; }
    const target = document.getElementById(id);
    if (!target) return;
    event.preventDefault();
    history.pushState(null, '', link.hash);
    scrollToTarget(target);
  });

  async function navigateTo(target, hash) {
    await closeDialog(search);
    if (dialogs.some(dialog => dialog.open)) return;
    history.pushState(null, '', hash);
    scrollToTarget(target);
  }

  const searchClear = search?.querySelector('.search-clear');
  const searchEmpty = search?.querySelector('.search-empty');
  const searchKeys = search?.querySelector('.search-hint__navigation');
  const enterKey = document.createElement('kbd');
  enterKey.textContent = 'Enter';
  enterKey.setAttribute('aria-hidden', 'true');

  function syncSearchExpanded() {
    searchInput?.setAttribute('aria-expanded', String(Boolean(search?.open && !searchResults.hidden)));
  }

  function renderSearch() {
    const query = searchInput.value.trim().toLowerCase();
    const terms = query.split(/\s+/).filter(Boolean);
    const allMatches = searchIndex.filter(item => terms.every(term => item.text.includes(term)))
      .sort((a, b) => Number(b.title.toLowerCase().includes(query)) - Number(a.title.toLowerCase().includes(query)));
    const matches = allMatches.slice(0, 10);
    searchResults.replaceChildren();
    searchResults.scrollTop = 0;
    activeResult = -1;
    searchInput.removeAttribute('aria-activedescendant');
    searchClear.hidden = !searchInput.value;
    searchKeys.hidden = !matches.length;
    searchResults.hidden = !matches.length;
    searchEmpty.hidden = Boolean(matches.length);
    syncSearchExpanded();
    searchStatus.textContent = query
      ? `${allMatches.length} result${allMatches.length === 1 ? '' : 's'}${allMatches.length > matches.length ? `. Showing first ${matches.length}` : ''}.`
      : `Suggestions · ${matches.length} of ${allMatches.length}`;
    matches.forEach((item, index) => {
      const result = document.createElement('a');
      result.href = item.url;
      result.className = 'search-result';
      result.id = `search-result-${index}`;
      result.setAttribute('role', 'option');
      result.setAttribute('aria-selected', 'false');
      result.tabIndex = -1;
      const label = document.createElement('span');
      label.textContent = item.title;
      const context = document.createElement('small');
      context.textContent = item.section;
      result.append(label, context);
      // Enter defaults to the first link, but no option is selected until an arrow key.
      if (index === 0) result.append(enterKey);
      result.addEventListener('click', event => {
        if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        const url = new URL(result.href);
        if (url.origin !== location.origin || url.pathname !== location.pathname || url.search !== location.search || !url.hash) return;
        let id;
        try { id = decodeURIComponent(url.hash.slice(1)); } catch { return; }
        const target = document.getElementById(id);
        if (!target) return;
        event.preventDefault();
        navigateTo(target, url.hash);
      });
      searchResults.append(result);
    });
  }

  function startSearch() {
    searchInput.value = '';
    if (!search.open || closingDialogs.has(search)) openDialog(search);
    renderSearch();
    searchInput.focus();
  }

  if (supportsDialogs && search && searchToggle && searchInput && searchResults && searchStatus && searchClear && searchEmpty && searchKeys && searchIndex.length) {
    searchToggle.hidden = false;
    searchToggle.addEventListener('click', startSearch);
    searchClear.addEventListener('click', startSearch);
    searchInput.addEventListener('input', renderSearch);
    searchInput.addEventListener('keydown', event => {
      if (event.isComposing) return;
      // Search inputs otherwise consume the first Escape by clearing their value.
      if (event.key === 'Escape') {
        event.preventDefault();
        closeDialog(search);
        return;
      }
      const results = [...searchResults.querySelectorAll('a')];
      if (!results.length) return;
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault();
        activeResult = event.key === 'ArrowDown' ? (activeResult + 1) % results.length : activeResult < 0 ? results.length - 1 : (activeResult - 1 + results.length) % results.length;
        results.forEach((result, index) => {
          result.classList.toggle('is-active', index === activeResult);
          result.setAttribute('aria-selected', String(index === activeResult));
        });
        results[activeResult].append(enterKey);
        searchInput.setAttribute('aria-activedescendant', results[activeResult].id);
        results[activeResult].scrollIntoView({ block: 'nearest' });
      } else if (event.key === 'Enter') {
        event.preventDefault();
        results[Math.max(0, activeResult)].click();
      }
    });
    document.addEventListener('keydown', event => {
      const editing = event.target instanceof Element && event.target.closest('input, textarea, select, [contenteditable="true"]');
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'k' || event.key === '/' && !editing && !dialogs.some(dialog => dialog.open)) {
        event.preventDefault();
        if (event.repeat) return;
        if (search.open && !closingDialogs.has(search)) closeDialog(search);
        else startSearch();
      }
    });
  }

  // Shared mouse labels cover authored links and dynamic controls on every route.
  // Explicit data-cursor copy always wins; the native pointer and names stay intact.
  function cursorLabel(host) {
    if (host.matches(':disabled, [aria-disabled="true"]')) return '';
    if (host.hasAttribute('data-cursor')) return host.dataset.cursor;
    if (host === menuToggle) return 'take a look around';
    if (host === searchToggle) return 'find something good';
    if (host.hasAttribute('data-close-dialog')) return 'back to browsing';
    if (host.matches('.company-tab')) return 'my time here';
    if (host.matches('.search-result')) return 'take me there';
    if (!host.matches('a[href]')) return '';
    const url = new URL(host.href);
    if (url.protocol === 'mailto:') return 'write to me';
    if (host.hasAttribute('download')) return 'take a copy';
    if (url.protocol !== 'http:' && url.protocol !== 'https:') return '';
    if (url.origin === location.origin) {
      if (url.hash === '#site-menu') return 'take a look around';
      if (url.hash === '#contact') return 'say hi';
      if (url.hash === '#top') return 'beam me up';
      if (url.hash) return 'right this way';
      if (/^\/projects\/[^/]+\/$/.test(url.pathname)) return 'view project';
      if (url.pathname === '/projects/') return 'more things I built';
      if (/^\/research\/[^/]+\/$/.test(url.pathname)) return 'take a closer look';
      if (url.pathname === '/research/') return 'follow my curiosity';
      return 'take a look';
    }
    if (url.pathname.toLowerCase().endsWith('.pdf')) return 'read the paper';
    if (url.hostname === 'github.com') return url.pathname.split('/').filter(Boolean).length > 1 ? 'peek at the code' : 'see what I build';
    if (url.hostname === 'linkedin.com' || url.hostname.endsWith('.linkedin.com')) return "let's connect";
    if (url.hostname === 'leetcode.com') return 'a little problem solving';
    if (host.matches('.orchestration__tool')) return 'meet the tool';
    if (url.pathname.startsWith('/blog/')) return 'a little reading';
    return 'come explore';
  }

  const mouseLabels = matchMedia('(hover: hover) and (pointer: fine)');
  const tag = document.createElement('div');
  const tagLabel = document.createElement('span');
  tag.className = 'cursor-tag';
  tag.setAttribute('aria-hidden', 'true');
  // A popover stays above native menu/search dialogs without intercepting input.
  const topLayer = typeof tag.showPopover === 'function';
  if (topLayer) tag.setAttribute('popover', 'manual');
  tag.append(tagLabel);
  document.body.append(tag);
  let pointer = null;
  let cursorHost = null;

  function hideCursorTag() {
    tag.classList.remove('is-on');
    if (topLayer && tag.matches(':popover-open')) tag.hidePopover();
    cursorHost = null;
  }

  function resetCursorTag() {
    hideCursorTag();
    pointer = null;
  }

  function updateCursorTag(target) {
    const host = target instanceof Element ? target.closest('[data-cursor], a[href], button') : null;
    const text = host && !host.closest('[inert], [hidden]') ? cursorLabel(host) : '';
    if (!mouseLabels.matches || !pointer || !text) {
      hideCursorTag();
      return;
    }
    if (host !== cursorHost) {
      const dialog = host.closest('dialog[open]');
      // Keep the decorative popover within the active modal's non-inert subtree.
      const container = dialog || document.body;
      if (tag.parentElement !== container) container.append(tag);
      tagLabel.textContent = text;
      const section = host.closest('.section');
      const footer = host.closest('.contact');
      tag.style.setProperty('--tag-bg', footer ? '#5eead4' : getComputedStyle(section || host).getPropertyValue('--section-accent').trim() || '#374151');
      tag.style.setProperty('--tag-ink', footer ? '#0f172a' : '#ffffff');
      cursorHost = host;
    }
    if (topLayer && !tag.matches(':popover-open')) tag.showPopover();
    tag.style.transform = `translate(${pointer.x}px, ${pointer.y}px)`;
    tag.classList.toggle('is-up', pointer.y + 22 + tagLabel.offsetHeight > innerHeight);
    tag.classList.toggle('is-left', pointer.x + 14 + tagLabel.offsetWidth > innerWidth);
    tag.classList.add('is-on');
  }

  function followPointer(event) {
    if (event.pointerType !== 'mouse') {
      resetCursorTag();
      return;
    }
    pointer = { x: event.clientX, y: event.clientY };
    updateCursorTag(event.target);
  }
  addEventListener('pointerover', followPointer, { passive: true });
  addEventListener('pointermove', followPointer, { passive: true });
  addEventListener('scroll', () => {
    if (pointer) updateCursorTag(document.elementFromPoint(pointer.x, pointer.y));
  }, { passive: true, capture: true });
  root.addEventListener('pointerleave', resetCursorTag);
  addEventListener('pointerdown', resetCursorTag, { passive: true });
  addEventListener('keydown', resetCursorTag);
  addEventListener('blur', resetCursorTag);
  addEventListener('resize', resetCursorTag, { passive: true });
  document.addEventListener('portfolio:dialogstate', resetCursorTag);
  mouseLabels.addEventListener('change', resetCursorTag);

  // Header returns on upward scroll and tucks away at the end, as in the reference.
  const progress = document.querySelector('.scroll-progress');
  let lastScroll = window.scrollY;
  let framePending = false;
  function updateScroll() {
    const current = Math.max(0, window.scrollY);
    const available = document.documentElement.scrollHeight - window.innerHeight;
    progress.style.transform = `scaleX(${available > 0 ? Math.min(1, current / available) : 0})`;
    if (!dialogs.some(dialog => dialog.open)) {
      if (current <= 50 || reducedMotion.matches) header.classList.remove('header--hidden');
      else if (current >= available - 10) header.classList.add('header--hidden');
      else if (Math.abs(current - lastScroll) > 4) header.classList.toggle('header--hidden', current > lastScroll);
      if (Math.abs(current - lastScroll) > 4) lastScroll = current;
    }
    framePending = false;
  }
  window.addEventListener('scroll', () => {
    if (!framePending) {
      framePending = true;
      requestAnimationFrame(updateScroll);
    }
  }, { passive: true });
  window.addEventListener('resize', updateScroll, { passive: true });
  updateScroll();
})();
