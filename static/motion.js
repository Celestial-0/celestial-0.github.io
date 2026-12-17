/* Choreography adapted from nauqh/nauqh.github.io; content and native dialogs
   remain usable when this enhancement or the optional scroll library fails. */
(() => {
  'use strict';

  const root = document.documentElement;
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const header = document.getElementById('header');
  const hero = document.querySelector('.home__data');
  const contact = document.getElementById('contact');
  // Published reading pages have no homepage curtain, hero grid, or footer reveal.
  if (!hero || !contact) return;
  const loader = document.getElementById('loading-screen');
  let introRunning = false;
  let contentStarted = false;
  let lenis = null;

  if (!reducedMotion.matches && typeof window.Lenis === 'function') {
    lenis = new window.Lenis({
      // Let Lenis stop scheduling frames between scrolls.
      autoRaf: true,
      duration: 1.2,
      easing: t => Math.min(1, 1.001 - Math.pow(2, -10 * t)),
      smoothWheel: true,
    });
  }

  function syncScrollLock() {
    if (!lenis) return;
    if (introRunning || document.querySelector('dialog[open]')) lenis.stop();
    else lenis.start();
  }
  document.addEventListener('portfolio:dialogstate', syncScrollLock);
  document.querySelectorAll('dialog').forEach(element => element.setAttribute('data-lenis-prevent', ''));
  // Keep card swipes native without interrupting the page's vertical scroll animation.
  document.querySelector('.stack')?.setAttribute('data-lenis-prevent-horizontal', '');

  const home = document.querySelector('.home');
  function fitHeroGrid() {
    const sectionBox = home.getBoundingClientRect();
    const contentBox = hero.getBoundingClientRect();
    const box = { top: contentBox.top - sectionBox.top, left: contentBox.left - sectionBox.left,
      bottom: contentBox.bottom - sectionBox.top, right: contentBox.right - sectionBox.left };
    Object.entries(box).forEach(([side, value]) => home.style.setProperty(`--grid-${side}`, `${value}px`));
  }
  new ResizeObserver(fitHeroGrid).observe(hero);
  document.fonts.ready.then(fitHeroGrid);
  addEventListener('resize', fitHeroGrid, { passive: true });
  fitHeroGrid();

  // Follow the same reveal threshold and short, local stagger as the source.
  const revealElements = [...document.querySelectorAll([
    '.section__title', '.about__content p', '.about__content a',
    '.stack', '.experience-layout', '.project-card', '.research-entry',
    '.background-entry', '.building-card', '.blogs-grid', '.contact__signature',
    '.orchestration__lead', '.orchestration__flow', '.orchestration__foot',
  ].join(','))];
  ['.about__content p', '.about__content a', '.project-card'].forEach(selector => {
    document.querySelectorAll(selector).forEach((element, index) => {
      const position = selector === '.project-card' ? index % 2 : index;
      element.style.setProperty('--reveal-delay', `${Math.min(position, 4) * 60}ms`);
    });
  });
  revealElements.forEach(element => element.setAttribute('data-reveal', ''));
  const reveal = element => {
    element.classList.add('revealed');
    if (element.classList.contains('section__title')) element.classList.add('is-visible');
  };
  const observer = new IntersectionObserver(entries => {
    entries.forEach(entry => {
      if (!entry.isIntersecting) return;
      reveal(entry.target);
      observer.unobserve(entry.target);
    });
  }, { threshold: .08, rootMargin: '0px 0px -20px 0px' });

  // A link and its paragraph can both be waiting for their own reveal. Keep
  // the whole path visible even if focus moves again before the next frame.
  function revealTarget(target) {
    for (let element = target; element; element = element.parentElement) {
      if (!element.hasAttribute('data-reveal')) continue;
      element.dataset.reveal = 'instant';
      reveal(element);
      observer.unobserve(element);
    }
  }
  document.addEventListener('focusin', event => revealTarget(event.target), true);

  const sections = [...document.querySelectorAll('main > section, footer.contact')];
  const contactInner = contact.querySelector('.contact__inner');

  function updateHeader() {
    let active = sections[0];
    for (const section of sections) {
      // The footer starts with pink sky. Switch the header at the navy foreground.
      const edge = section === contact ? contactInner : section;
      if (edge.getBoundingClientRect().top <= header.offsetHeight) active = section;
    }
    const style = getComputedStyle(active);
    const color = style.backgroundColor;
    const dark = active === contact;
    header.style.backgroundColor = color === 'rgba(0, 0, 0, 0)' ? '#ffffff' : color;
    header.style.setProperty('--header-fg', dark ? '#ffffff' : '#000000');
    header.style.setProperty('--header-accent', style.getPropertyValue('--section-accent').trim() || '#6b7280');
  }
  let framePending = false;
  addEventListener('scroll', () => {
    if (framePending) return;
    framePending = true;
    requestAnimationFrame(() => {
      updateHeader();
      framePending = false;
    });
  }, { passive: true });
  addEventListener('resize', updateHeader, { passive: true });
  updateHeader();

  // Native hash targets remain the fallback, including when Lenis is unavailable.
  function layoutTop(target) {
    let top = target.getBoundingClientRect().top + scrollY;
    for (let element = target; element; element = element.parentElement) {
      if (element.hasAttribute('data-reveal')) top -= new DOMMatrixReadOnly(getComputedStyle(element).transform).m42;
    }
    return top;
  }
  function scrollWithLenis(target, options = {}) {
    const clearance = parseFloat(getComputedStyle(target).scrollMarginTop);
    lenis.scrollTo(layoutTop(target) - clearance, options);
  }
  document.addEventListener('portfolio:navigate', event => {
    event.preventDefault();
    const target = event.detail.target;
    revealTarget(target);
    if (lenis) scrollWithLenis(target);
    else scrollTo({ top: layoutTop(target) - parseFloat(getComputedStyle(root).scrollPaddingTop), behavior: reducedMotion.matches ? 'instant' : 'smooth' });
  });
  function hashTarget() {
    let id;
    try { id = decodeURIComponent(location.hash.slice(1)); } catch { return; }
    return document.getElementById(id);
  }
  addEventListener('hashchange', () => {
    const target = hashTarget();
    if (!target) return;
    revealTarget(target);
    // The browser may already have jumped while Lenis still has the previous position.
    if (lenis) scrollWithLenis(target, { immediate: true });
  });

  function startContent() {
    if (contentStarted) return;
    contentStarted = true;
    introRunning = false;
    syncScrollLock();
    header.classList.remove('header--pre-reveal');
    hero.classList.add('hero-revealed');
    revealElements.forEach(element => {
      if (reducedMotion.matches) reveal(element);
      else observer.observe(element);
    });
    revealTarget(document.activeElement);
    if (location.hash) revealTarget(hashTarget());
    document.dispatchEvent(new CustomEvent('loadingComplete'));
  }

  const introEvents = new AbortController();
  let countFrame;
  let introTimeout;
  function finishIntro() {
    introEvents.abort();
    if (countFrame !== undefined) cancelAnimationFrame(countFrame);
    clearTimeout(introTimeout);
    loader.remove();
    startContent();
  }

  // Some touch browsers retarget the click after its original hit area is
  // removed. A fresh press or keyboard action always gets through.
  function guardDismissal(press) {
    const guard = new AbortController();
    const options = { capture: true, signal: guard.signal };
    const clear = () => {
      clearTimeout(expiry);
      guard.abort();
    };
    const expiry = setTimeout(clear, 1000);
    [press.type, 'pointercancel', 'touchcancel', 'keydown', 'blur', 'pagehide'].forEach(type => {
      addEventListener(type, clear, options);
    });
    addEventListener('click', event => {
      clear();
      if (!event.detail) return;
      event.preventDefault();
      event.stopImmediatePropagation();
    }, options);
  }
  function interruptIntro(event) {
    if (event?.type === 'pointerdown' || event?.type === 'touchstart') guardDismissal(event);
    root.classList.add('intro-interrupted');
    finishIntro();
  }

  let seenIntro = false;
  try {
    seenIntro = sessionStorage.getItem('portfolio:intro') === 'seen';
    if (!seenIntro) sessionStorage.setItem('portfolio:intro', 'seen');
  } catch { /* Session storage can be unavailable in private browsing. */ }

  root.classList.add('motion-ready');
  if (seenIntro || reducedMotion.matches || location.hash || document.activeElement !== document.body) {
    interruptIntro();
  } else {
    const options = { capture: true, passive: true, signal: introEvents.signal };
    ['pointerdown', 'touchstart', 'wheel', 'keydown', 'focusin', 'hashchange', 'beforeprint', 'pagehide'].forEach(type => {
      addEventListener(type, interruptIntro, options);
    });
    // Fail open if the exit transition is suppressed or a frame is skipped.
    introTimeout = setTimeout(interruptIntro, 1000);
    introRunning = true;
    syncScrollLock();
    loader.hidden = false;
    header.classList.add('header--pre-reveal');
    const logo = loader.querySelector('.loading__logo');
    const navLogo = header.querySelector('.nav__logo-svg');
    logo.append(navLogo.cloneNode(true));
    const digits = loader.querySelector('.loading__digits');
    const fill = loader.querySelector('.loading__fill');
    const columns = [['', '1'], ['', 1, 2, 3, 4, 5, 6, 7, 8, 9, 0], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0]];
    const strips = columns.map(cells => {
      const strip = document.createElement('span');
      strip.className = 'loading__strip';
      cells.forEach(cell => {
        const digit = document.createElement('span');
        digit.textContent = cell;
        strip.append(digit);
      });
      digits.append(strip);
      return strip;
    });
    digits.append('%');
    const started = performance.now();

    function fly() {
      const from = logo.getBoundingClientRect();
      const to = navLogo.getBoundingClientRect();
      const dx = to.left + to.width / 2 - from.left - from.width / 2;
      const dy = to.top + to.height / 2 - from.top - from.height / 2;
      logo.style.color = getComputedStyle(navLogo).color;
      logo.style.transform = `translate(${dx}px, ${dy}px) scale(${to.width / from.width})`;
      loader.querySelector('.loading__counter').addEventListener('transitionend', finishIntro, options);
      loader.classList.add('loading--exit');
      startContent();
    }

    countFrame = requestAnimationFrame(function tick(now) {
      const elapsed = Math.max(0, now - started);
      const progress = Math.min(elapsed / 320, 1);
      const value = 100 * (1 - (1 - progress) ** 2);
      const ones = value % 10;
      const carry = Math.max(0, ones - 9);
      const tens = Math.floor(value / 10);
      [Math.floor(value / 100) + (tens === 9 ? carry : 0), tens + carry, ones].forEach((position, index) => {
        strips[index].style.transform = `translateY(${-position}em)`;
      });
      fill.style.transform = `scaleX(${value / 100})`;
      if (elapsed < 360) countFrame = requestAnimationFrame(tick);
      else fly();
    });
  }

  reducedMotion.addEventListener('change', () => {
    if (reducedMotion.matches) {
      lenis?.destroy();
      lenis = null;
      if (loader.isConnected) interruptIntro();
      observer.disconnect();
      revealElements.forEach(reveal);
      updateHeader();
    }
  });

})();
