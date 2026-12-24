/* Caelestia for Windows — website behaviour.
 * No dependencies and no build step. Everything here is progressive:
 * the page reads fine with JavaScript disabled.
 *
 * 1. Mobile menu toggle for the top bar.
 * 2. Screenshot gallery tabs (click, Left/Right/Home/End keys, ARIA state).
 * 3. Copy buttons for the command blocks on the download section.
 * 4. Scroll spy that marks the current section in the top bar.
 */
(() => {
  "use strict";

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));
  const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)");

  /* ---------------------------------------------------------------- */
  /* 1. Mobile menu                                                    */
  /* ---------------------------------------------------------------- */
  const topbar = $("#topbar");
  const menuToggle = $(".menu-toggle");

  if (topbar && menuToggle) {
    const setOpen = (open) => {
      topbar.classList.toggle("is-open", open);
      menuToggle.setAttribute("aria-expanded", String(open));
      menuToggle.setAttribute("aria-label", open ? "Close menu" : "Open menu");
    };

    menuToggle.addEventListener("click", () => {
      setOpen(!topbar.classList.contains("is-open"));
    });

    $$(".nav-tabs a", topbar).forEach((link) => {
      link.addEventListener("click", () => setOpen(false));
    });

    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape" && topbar.classList.contains("is-open")) {
        setOpen(false);
        menuToggle.focus();
      }
    });

    document.addEventListener("click", (event) => {
      if (topbar.classList.contains("is-open") && !topbar.contains(event.target)) {
        setOpen(false);
      }
    });
  }

  /* ---------------------------------------------------------------- */
  /* 2. Screenshot tabs                                                */
  /* ---------------------------------------------------------------- */
  const tabs = $$('[role="tab"][aria-controls]');
  const panelFor = (tab) => document.getElementById(tab.getAttribute("aria-controls"));

  const selectTab = (tab, { focus = false } = {}) => {
    tabs.forEach((item) => {
      const active = item === tab;
      item.setAttribute("aria-selected", String(active));
      item.tabIndex = active ? 0 : -1;
      const panel = panelFor(item);
      if (panel) panel.hidden = !active;
    });

    // Warm the two neighbouring screenshots so the next click is instant.
    const index = tabs.indexOf(tab);
    [index - 1, index + 1].forEach((offset) => {
      const neighbour = tabs[(offset + tabs.length) % tabs.length];
      const panel = neighbour && panelFor(neighbour);
      const img = panel && panel.querySelector('img[loading="lazy"]');
      if (img) img.loading = "eager";
    });

    if (focus) tab.focus();

    // Keep the active tab visible in the horizontal scroller on small screens.
    if (tab.scrollIntoView) {
      tab.scrollIntoView({
        block: "nearest",
        inline: "center",
        behavior: reduceMotion.matches ? "auto" : "smooth",
      });
    }
  };

  tabs.forEach((tab, index) => {
    tab.tabIndex = tab.getAttribute("aria-selected") === "true" ? 0 : -1;

    tab.addEventListener("click", () => selectTab(tab));

    tab.addEventListener("keydown", (event) => {
      let next = null;
      if (event.key === "ArrowRight") next = tabs[(index + 1) % tabs.length];
      else if (event.key === "ArrowLeft") next = tabs[(index - 1 + tabs.length) % tabs.length];
      else if (event.key === "Home") next = tabs[0];
      else if (event.key === "End") next = tabs[tabs.length - 1];

      if (next) {
        event.preventDefault();
        selectTab(next, { focus: true });
      }
    });
  });

  /* ---------------------------------------------------------------- */
  /* 3. Copy buttons                                                   */
  /* ---------------------------------------------------------------- */
  const copyText = async (text) => {
    if (navigator.clipboard && window.isSecureContext) {
      try {
        await navigator.clipboard.writeText(text);
        return true;
      } catch {
        // Fall through to the older path below.
      }
    }

    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.top = "-1000px";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();

    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    area.remove();
    return ok;
  };

  // Screen readers get their own announcement: the buttons carry an
  // aria-label, so changing the visible label text alone is not spoken.
  const copyStatus = $("#copy-status");

  $$("[data-copy]").forEach((button) => {
    const target = document.getElementById(button.getAttribute("data-copy"));
    if (!target) return;
    const label = button.querySelector(".copy-label");
    const what = (button.getAttribute("aria-label") || "command").replace(/^Copy\s+/i, "");
    let timer = 0;

    button.addEventListener("click", async () => {
      const ok = await copyText(target.textContent.trim());
      button.classList.toggle("is-copied", ok);
      if (label) label.textContent = ok ? "Copied" : "Press Ctrl+C";

      if (copyStatus) {
        copyStatus.textContent = "";
        window.setTimeout(() => {
          copyStatus.textContent = ok ? "Copied " + what : "Copy failed. Select the command and press Ctrl+C.";
        }, 60);
      }

      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        button.classList.remove("is-copied");
        if (label) label.textContent = "Copy";
      }, 1900);
    });
  });

  /* ---------------------------------------------------------------- */
  /* 4. Scroll spy                                                     */
  /* ---------------------------------------------------------------- */
  const navLinks = $$(".nav-tabs a[href^='#']");
  const targets = navLinks
    .map((link) => ({ link, section: document.getElementById(link.getAttribute("href").slice(1)) }))
    .filter((item) => item.section);

  if (targets.length) {
    let ticking = false;

    const updateCurrent = () => {
      ticking = false;
      const probe = window.scrollY + Math.min(window.innerHeight * 0.35, 260);
      let current = targets[0];

      targets.forEach((item) => {
        if (item.section.offsetTop <= probe) current = item;
      });

      // At the very bottom, always highlight the last section.
      if (window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 4) {
        current = targets[targets.length - 1];
      }

      targets.forEach((item) => {
        if (item === current) item.link.setAttribute("aria-current", "true");
        else item.link.removeAttribute("aria-current");
      });
    };

    const requestUpdate = () => {
      if (!ticking) {
        ticking = true;
        window.requestAnimationFrame(updateCurrent);
      }
    };

    window.addEventListener("scroll", requestUpdate, { passive: true });
    window.addEventListener("resize", requestUpdate);
    updateCurrent();
  }
})();
