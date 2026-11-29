/* Horizon — interactions du site (aucune dépendance) */
(() => {
  "use strict";

  const $  = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];

  /* --- Hébergement en cadre (FreePi) : la navigation reste dans le cadre --- */
  if (window.top !== window.self) {
    document.addEventListener("click", (e) => {
      const a = e.target.closest && e.target.closest("a[href]");
      if (!a) return;
      const href = a.getAttribute("href");
      if (!href || href.startsWith("#") || /^(https?:|mailto:|tel:)/.test(href)) return;
      if (a.target === "_blank") return;
      e.preventDefault();
      const [path, hash] = href.split("#");
      const sep = path.includes("?") ? "&" : "?";
      window.location.href = path + sep + "_fpf=1" + (hash ? "#" + hash : "");
    }, true);
  }

  /* --- Barre de progression + nav collée + menu mobile --- */
  const bar = $(".progress");
  const nav = $(".nav");
  if (nav || bar) {
    const onScroll = () => {
      nav?.classList.toggle("is-stuck", window.scrollY > 8);
      if (bar) {
        const max = document.documentElement.scrollHeight - window.innerHeight;
        bar.style.width = (max > 0 ? (window.scrollY / max) * 100 : 0) + "%";
      }
    };
    onScroll();
    addEventListener("scroll", onScroll, { passive: true });
    addEventListener("resize", onScroll);
  }
  if (nav) {

    const burger = $(".nav__burger", nav);
    burger?.addEventListener("click", () => {
      const open = nav.classList.toggle("open");
      burger.setAttribute("aria-expanded", String(open));
    });
    $$(".nav__links a", nav).forEach(a =>
      a.addEventListener("click", () => nav.classList.remove("open")));
  }

  /* --- Apparition au défilement --- */
  const reveals = $$(".reveal");
  if (reveals.length) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach((e, i) => {
        if (!e.isIntersecting) return;
        const el = e.target;
        setTimeout(() => el.classList.add("in"), (el.dataset.delay || 0) * 1);
        io.unobserve(el);
      });
    }, { threshold: 0.12, rootMargin: "0px 0px -40px 0px" });
    reveals.forEach((el, i) => {
      if (!el.dataset.delay) el.dataset.delay = String((i % 4) * 70);
      io.observe(el);
    });
  }

  /* --- Visionneuse de captures --- */
  const lb = $("#lightbox");
  if (lb) {
    const img = $("img", lb);
    const close = () => { lb.classList.remove("open"); img.src = ""; };
    $$(".gallery figure").forEach(fig => {
      fig.addEventListener("click", () => {
        const src = fig.querySelector("img")?.src;
        if (!src) return;
        img.src = src;
        img.alt = fig.querySelector("figcaption")?.textContent || "";
        lb.classList.add("open");
      });
    });
    lb.addEventListener("click", (e) => { if (e.target !== img) close(); });
    $(".lightbox__close", lb)?.addEventListener("click", close);
    addEventListener("keydown", (e) => { if (e.key === "Escape") close(); });
  }

  /* --- Copie des blocs de code --- */
  $$(".code").forEach(block => {
    const btn = block.querySelector(".code__copy");
    const pre = block.querySelector("pre");
    if (!btn || !pre) return;
    btn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(pre.innerText.trim());
        const old = btn.textContent;
        btn.textContent = "copié ✓";
        setTimeout(() => (btn.textContent = old), 1400);
      } catch {
        btn.textContent = "copie impossible";
      }
    });
  });

  /* --- Recherche dans la documentation --- */
  const search = $("#doc-search");
  if (search) {
    const cards = $$(".docs-grid .doc-card, .docs-grid .doc-title");
    const empty = $("#docs-empty");
    const filter = () => {
      const q = search.value.trim().toLowerCase();
      let shown = 0;
      $$(".doc-card").forEach(card => {
        const hay = (card.dataset.keywords || "") + " " + card.textContent.toLowerCase();
        const hit = !q || hay.includes(q);
        card.hidden = !hit;
        if (hit) shown++;
      });
      if (empty) empty.hidden = shown > 0;
      // masque les titres de catégorie sans résultat
      $$(".docs-grid h2").forEach(h => {
        let n = h.nextElementSibling, any = false;
        while (n && n.tagName !== "H2") {
          if (n.classList.contains("doc-card") && !n.hidden) any = true;
          n = n.nextElementSibling;
        }
        h.hidden = !any;
      });
    };
    search.addEventListener("input", filter);
    document.addEventListener("keydown", (e) => {
      if (e.key === "/" && document.activeElement !== search) {
        e.preventDefault(); search.focus();
      }
    });
  }

  /* --- Onglets du téléchargement (notes par OS) --- */
  $$("[data-tabs]").forEach(group => {
    const buttons = $$("[data-tab]", group);
    const panels = $$("[data-panel]", group);
    buttons.forEach((btn, i) => {
      btn.addEventListener("click", () => {
        buttons.forEach(b => b.classList.remove("active"));
        panels.forEach(p => (p.hidden = true));
        btn.classList.add("active");
        const target = panels.find(p => p.dataset.panel === btn.dataset.tab);
        if (target) target.hidden = false;
      });
      if (i === 0) btn.click();
    });
  });

  /* --- Barres du tableau de performances --- */
  const perf = $(".perf");
  if (perf) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach(e => {
        if (!e.isIntersecting) return;
        $$(".bar > i", perf).forEach(bar => {
          bar.style.width = (bar.dataset.value || "60") + "%";
        });
        io.disconnect();
      });
    }, { threshold: 0.3 });
    io.observe(perf);
  }

  /* --- Compteurs animés --- */
  const counters = $$("[data-count]");
  if (counters.length) {
    const io = new IntersectionObserver((entries) => {
      entries.forEach(e => {
        if (!e.isIntersecting) return;
        const el = e.target;
        const target = parseFloat(el.dataset.count);
        const dec = (el.dataset.dec | 0);
        const suffix = el.dataset.suffix || "";
        const fmt = new Intl.NumberFormat("fr-FR", { minimumFractionDigits: dec, maximumFractionDigits: dec });
        let start = null;
        const step = (t) => {
          start ??= t;
          const p = Math.min(1, (t - start) / 1200);
          const v = target * (1 - Math.pow(1 - p, 3));
          el.textContent = fmt.format(p >= 1 ? target : v) + suffix;
          if (p < 1) requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
        io.unobserve(el);
      });
    }, { threshold: 0.6 });
    counters.forEach(c => io.observe(c));
  }

  /* --- Lien de navigation actif selon le défilement --- */
  const sideLinks = $$('.docs-side nav a[href^="#"]');
  if (sideLinks.length) {
    const sections = sideLinks
      .map(a => ({ a, el: document.querySelector(a.getAttribute("href")) }))
      .filter(x => x.el);
    addEventListener("scroll", () => {
      const y = window.scrollY + 140;
      let current = sections[0];
      sections.forEach(s => { if (s.el.offsetTop <= y) current = s; });
      sideLinks.forEach(a => a.classList.remove("active"));
      current?.a.classList.add("active");
    }, { passive: true });
  }
})();
