const $ = (sel, root = document) => root.querySelector(sel);
const $$ = (sel, root = document) => [...root.querySelectorAll(sel)];

/* ---------- Theme toggle ---------- */
const themeToggle = $('#theme-toggle');
themeToggle.addEventListener('click', () => {
  const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
  document.documentElement.dataset.theme = next;
  try { localStorage.setItem('bm-theme', next); } catch (e) { /* private mode */ }
});

/* ---------- Reading progress ---------- */
const progressBar = $('#progress-bar');
const updateProgress = () => {
  const doc = document.documentElement;
  const max = doc.scrollHeight - doc.clientHeight;
  progressBar.style.width = (max > 0 ? (doc.scrollTop / max) * 100 : 0) + '%';
};
document.addEventListener('scroll', updateProgress, { passive: true });
updateProgress();

/* ---------- Footprint popover ---------- */
const fpBtn = $('#footprint-btn');
const fpPopover = $('#footprint-popover');
const fpClose = $('#footprint-close');

const fmtKB = (bytes) => (bytes / 1024).toFixed(1) + ' KB';

const renderFootprint = () => {
  let total = 0;
  const rows = [];
  const nav = performance.getEntriesByType('navigation')[0];
  if (nav) {
    const size = nav.transferSize || nav.encodedBodySize || 0;
    total += size;
    rows.push({ name: '/ (document)', size });
  }
  for (const res of performance.getEntriesByType('resource')) {
    const size = res.transferSize || res.encodedBodySize || 0;
    total += size;
    let name = res.name;
    try { name = new URL(res.name).pathname; } catch (e) { /* keep raw */ }
    rows.push({ name, size });
  }
  $('#fp-transfer').textContent = fmtKB(total);
  const list = $('#fp-resources');
  list.textContent = '';
  for (const row of rows) {
    const div = document.createElement('div');
    div.className = 'fp-res';
    const name = document.createElement('span');
    name.textContent = row.name;
    const size = document.createElement('span');
    size.textContent = fmtKB(row.size);
    div.append(name, size);
    list.append(div);
  }
};

const openPopover = () => {
  renderFootprint();
  fpPopover.hidden = false;
  fpBtn.setAttribute('aria-expanded', 'true');
  fpClose.focus();
};
const closePopover = () => {
  fpPopover.hidden = true;
  fpBtn.setAttribute('aria-expanded', 'false');
  fpBtn.focus();
};
fpBtn.addEventListener('click', () => (fpPopover.hidden ? openPopover() : closePopover()));
fpClose.addEventListener('click', closePopover);
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !fpPopover.hidden) closePopover();
});
document.addEventListener('click', (e) => {
  if (!fpPopover.hidden && !fpPopover.contains(e.target) && !fpBtn.contains(e.target)) {
    fpPopover.hidden = true;
    fpBtn.setAttribute('aria-expanded', 'false');
  }
});

/* ---------- Mobile drawer ---------- */
const menuBtn = $('#menu-btn');
const drawer = $('#mobile-drawer');
const backdrop = $('#drawer-backdrop');
const drawerClose = $('#drawer-close');

const openDrawer = () => {
  drawer.hidden = false;
  backdrop.hidden = false;
  menuBtn.setAttribute('aria-expanded', 'true');
  drawerClose.focus();
};
const closeDrawer = () => {
  drawer.hidden = true;
  backdrop.hidden = true;
  menuBtn.setAttribute('aria-expanded', 'false');
  menuBtn.focus();
};
menuBtn.addEventListener('click', () => (drawer.hidden ? openDrawer() : closeDrawer()));
drawerClose.addEventListener('click', closeDrawer);
backdrop.addEventListener('click', closeDrawer);
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !drawer.hidden) closeDrawer();
});
$$('.drawer-list a').forEach((a) => a.addEventListener('click', closeDrawer));

/* ---------- Reading lens switcher + TOC sync ---------- */
const LENSES = ['standard', 'tinfoil', 'eli5'];
const STANDARD_SECTIONS = ['#comparator', '#case-study', '#pros-cons', '#how-it-works'];
const LENS_META = {
  standard: {
    toc: [
      ['#overview', 'Overview'],
      ['#comparator', 'Stack Comparator'],
      ['#case-study', 'Live Case Study'],
      ['#pros-cons', 'Pros & Cons'],
      ['#scorecard', 'Decision Scorecard'],
      ['#how-it-works', 'How Migration Works'],
      ['#agent-kit', 'Agent Kit & Downloads'],
    ],
    banner: '',
  },
  tinfoil: {
    toc: [
      ['#overview', 'Overview'],
      ['#lens-tinfoil', 'Tinfoil Dossier'],
      ['#scorecard', 'Decision Scorecard'],
      ['#agent-kit', 'Agent Kit & Downloads'],
    ],
    banner: "Tinfoil Hat Mode engaged. The five exhibits below are 100% real numbers wearing a 100% tinfoil costume — the Engineer's Guide is one click away when you want the straight version.",
  },
  eli5: {
    toc: [
      ['#overview', 'Overview'],
      ['#lens-eli5', 'ELI5 Storybook'],
      ['#scorecard', 'Decision Scorecard'],
      ['#agent-kit', 'Agent Kit & Downloads'],
    ],
    banner: "Explain-Like-I'm-5 Mode: the same researched guide, retold as a story about a circus truck, a pocket lunchbox, and a very strict robot teacher.",
  },
};

const modeBanner = $('#mode-banner');
const modeBannerText = $('#mode-banner-text');
const tocList = $('.toc-list');
const drawerList = $('.drawer-list');
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

const animateIn = (el) => {
  if (!el || reducedMotion.matches) return;
  el.classList.remove('anim-in');
  void el.offsetWidth;
  el.classList.add('anim-in');
};

const rebuildToc = (mode) => {
  for (const list of [tocList, drawerList]) {
    if (!list) continue;
    list.textContent = '';
    for (const [href, label] of LENS_META[mode].toc) {
      const li = document.createElement('li');
      const a = document.createElement('a');
      a.href = href;
      a.textContent = label;
      if (list === tocList) a.className = 'toc-link';
      else a.addEventListener('click', closeDrawer);
      li.append(a);
      list.append(li);
    }
  }
};

let spy;
const setupSpy = () => {
  if (spy) spy.disconnect();
  const targets = $$('.toc-link')
    .map((link) => $(link.getAttribute('href')))
    .filter(Boolean);
  spy = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          $$('.toc-link').forEach((l) =>
            l.classList.toggle('active', l.getAttribute('href') === '#' + entry.target.id)
          );
        }
      }
    },
    { rootMargin: '-20% 0px -70% 0px' }
  );
  targets.forEach((t) => spy.observe(t));
};

const setLens = (mode, { updateUrl = true } = {}) => {
  if (!LENSES.includes(mode)) mode = 'standard';
  document.documentElement.dataset.lens = mode;
  STANDARD_SECTIONS.forEach((sel) => {
    const s = $(sel);
    if (s) s.hidden = mode !== 'standard';
  });
  $('#lens-tinfoil').hidden = mode !== 'tinfoil';
  $('#lens-eli5').hidden = mode !== 'eli5';
  $$('[data-lens-btn]').forEach((b) => {
    const on = b.dataset.lensBtn === mode;
    b.classList.toggle('active', on);
    b.setAttribute('aria-pressed', String(on));
  });
  modeBanner.hidden = mode === 'standard';
  modeBannerText.textContent = LENS_META[mode].banner;
  rebuildToc(mode);
  setupSpy();
  if (updateUrl) {
    const url = new URL(window.location.href);
    if (mode === 'standard') url.searchParams.delete('mode');
    else url.searchParams.set('mode', mode);
    history.replaceState(null, '', url);
  }
  const shown = mode === 'standard'
    ? STANDARD_SECTIONS.map((sel) => $(sel))
    : [$('#lens-' + mode)];
  shown.forEach((s) => animateIn(s));
  updateProgress();
};

$$('[data-lens-btn]').forEach((btn) => {
  btn.addEventListener('click', () => setLens(btn.dataset.lensBtn));
});

setLens(new URLSearchParams(window.location.search).get('mode'), { updateUrl: false });

/* ---------- Generic tab groups ---------- */
const wireTabs = (tabSel, panelSel, dataKey) => {
  const tabs = $$(tabSel);
  const panels = $$(panelSel);
  tabs.forEach((tab) => {
    tab.addEventListener('click', () => {
      tabs.forEach((t) => {
        const on = t === tab;
        t.classList.toggle('active', on);
        t.setAttribute('aria-selected', String(on));
      });
      panels.forEach((p) => {
        const hide = p.dataset[dataKey] !== tab.dataset[dataKey === 'panel' ? 'tab' : 'kit'];
        p.hidden = hide;
        if (!hide) animateIn(p);
      });
    });
  });
};
wireTabs('.cmp-tab', '.cmp-panel', 'panel');
wireTabs('.kit-tab', '.kit-panel', 'kitPanel');

/* ---------- Pros & Cons filter ---------- */
const filterBtns = $$('.filter-btn');
const pcCards = $$('.pc-card');
filterBtns.forEach((btn) => {
  btn.addEventListener('click', () => {
    filterBtns.forEach((b) => b.classList.toggle('active', b === btn));
    const f = btn.dataset.filter;
    pcCards.forEach((card) => {
      card.classList.toggle('pc-hidden', f !== 'all' && card.dataset.cat !== f);
    });
    animateIn($('.pc-grid'));
  });
});

/* ---------- Decision scorecard ---------- */
const ANSWER_NOTES = {
  solo: ['+', 'Solo/AI-assisted building is the sweet spot: an agent plus rustc replaces the framework scaffolding a big team would otherwise need.'],
  team: ['−', 'A large React-specialist team has real coordination value in a framework ecosystem — rewriting under them creates friction and retraining cost.'],
  crud: ['+', 'Content, CRUD, and dashboard UIs are exactly what SSR HTML + a sprinkle of ES modules do best.'],
  canvas: ['−', 'Figma/Notion-grade real-time canvas UI is the one place rich client frameworks still earn their keep. Vanilla is possible, but it is a serious engineering budget.'],
  pain: ['+', 'If RAM bills, CVE firefighting, and churn fatigue are already hurting, the migration pays for itself — see the apps-1 numbers above.'],
  happy: ['−', 'If the current stack is healthy and you are shipping fast, a rewrite is a solution in search of a problem. Revisit when the pain is real.'],
  long: ['+', 'Long-lived assets benefit most: stable HTML/CSS/Rust means the codebase still builds cleanly in five years with near-zero maintenance.'],
  mvp: ['−', 'A 2-week throwaway MVP should use whatever is fastest today. Bare metal shines over years, not days.'],
  api: ['+', 'A clean REST/JSON seam means mobile and extension clients never notice the backend was rewritten underneath them.'],
  coupled: ['−', 'When clients are deeply coupled to a React meta-framework (RSC payloads, server actions), de-frameworking means rebuilding those clients too — budget accordingly.'],
};

const verdictCard = $('#verdict-card');
const verdictTitle = $('#verdict-title');
const verdictBody = $('#verdict-body');
const verdictScore = $('#verdict-score');
const meterFill = $('#verdict-meter-fill');
const answers = new Map();

const renderVerdict = () => {
  const answered = answers.size;
  const score = [...answers.values()].reduce((sum, a) => sum + a.score, 0);
  meterFill.style.setProperty('--w', (score / 10) * 100 + '%');
  verdictScore.textContent = answered
    ? `Score: ${score} / 10 · ${answered} of 5 answered`
    : '';
  verdictCard.classList.remove('verdict-go', 'verdict-hybrid', 'verdict-stick');
  if (answered === 0) {
    verdictTitle.textContent = 'Answer the questions';
    verdictBody.innerHTML = '<p>Pick one option per question. The verdict updates instantly — and it will talk you <em>out</em> of a rewrite if that\'s the honest answer.</p>';
    return;
  }
  const notes = [...answers.values()].map((a) => {
    const [sign, text] = ANSWER_NOTES[a.tag];
    return `<li><strong>${sign === '+' ? 'For:' : 'Against:'}</strong> ${text}</li>`;
  });
  let title, cls, summary;
  if (answered < 5) {
    title = 'Keep going…';
    cls = 'verdict-hybrid';
    summary = `<p>Partial score ${score}/10 with ${5 - answered} question${5 - answered === 1 ? '' : 's'} left. Current signals:</p>`;
  } else if (score >= 8) {
    title = 'Go Bare Metal (Rust + Vanilla)';
    cls = 'verdict-go';
    summary = '<p><strong>Strong candidate.</strong> Your profile matches the apps that gain the most: small team, standard UI, real pain, long horizon, clean API seam. Follow the staged protocol below — never a big-bang rewrite.</p>';
  } else if (score >= 4) {
    title = 'Take the Hybrid Path';
    cls = 'verdict-hybrid';
    summary = '<p><strong>Partial fit.</strong> Move the backend to Rust (or static hosting) where it hurts, but keep a lightweight frontend layer — htmx, a small ES-module setup, or an isolated interactive island — where your complexity lives. Don\'t force a purist rewrite.</p>';
  } else {
    title = 'Stick With Your Framework (For Now)';
    cls = 'verdict-stick';
    summary = '<p><strong>Honest answer: don\'t rewrite.</strong> Your answers say the framework is currently earning its keep. Adopt the cheap wins instead — build-time CSS, trimmed dependencies, strict CSP — and revisit if RAM bills, CVEs, or churn start hurting.</p>';
  }
  verdictCard.classList.add(cls);
  verdictTitle.textContent = title;
  verdictBody.innerHTML = summary + '<ul>' + notes.join('') + '</ul>';
};

$$('.q-option').forEach((btn) => {
  btn.addEventListener('click', () => {
    const q = btn.dataset.q;
    $$(`.q-option[data-q="${q}"]`).forEach((b) => b.classList.remove('selected'));
    btn.classList.add('selected');
    answers.set(q, { score: Number(btn.dataset.score), tag: btn.dataset.tag });
    renderVerdict();
  });
});

$('#scorecard-reset').addEventListener('click', () => {
  answers.clear();
  $$('.q-option').forEach((b) => b.classList.remove('selected'));
  renderVerdict();
});

/* ---------- Copy buttons + toast ---------- */
const toast = $('#toast');
let toastTimer;
const showToast = (msg) => {
  toast.textContent = msg;
  toast.hidden = false;
  toast.classList.add('show');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toast.classList.remove('show');
    setTimeout(() => { toast.hidden = true; }, 200);
  }, 1800);
};

const copyText = async (text) => {
  if (navigator.clipboard && window.isSecureContext !== false) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch (e) { /* fall through to legacy path */ }
  }
  const ta = document.createElement('textarea');
  ta.value = text;
  ta.style.position = 'fixed';
  ta.style.opacity = '0';
  document.body.append(ta);
  ta.select();
  let ok = false;
  try { ok = document.execCommand('copy'); } catch (e) { ok = false; }
  ta.remove();
  return ok;
};

$$('[data-copy]').forEach((btn) => {
  btn.addEventListener('click', async () => {
    const target = document.getElementById(btn.dataset.copy);
    if (!target) return;
    const ok = await copyText(target.textContent);
    showToast(ok ? 'Copied to clipboard' : 'Copy failed — select the text manually');
    if (ok) {
      btn.classList.add('copied');
      setTimeout(() => btn.classList.remove('copied'), 1500);
    }
  });
});

/* ---------- Prompt pack ---------- */
const PROMPTS = [
  {
    title: 'Stage 0 — Full Codebase & Live Dependency Audit',
    model: 'Claude Opus / Gemini Pro (High)',
    text: `We are going to de-framework this application and rebuild it in Rust (Axum + Askama SSR + Vanilla ES Modules + SQLx/SQLite, or pure static HTML/CSS/JS if no backend is needed) on an isolated staging subdomain (staging.<YOUR_DOMAIN>) before cutting over production.

DO NOT WRITE ANY IMPLEMENTATION CODE YET. Perform a thorough, read-only audit of the entire repository and write MIGRATION_AUDIT.md containing:
1. Complete Page Route Inventory: every static/dynamic route, error page, redirect, rewrite, canonical URL, robots.txt, sitemap.xml, OG/meta tags, and JSON-LD.
2. Complete API Inventory: every (HTTP_METHOD, PATH), request/response JSON contract, auth/RBAC rule, and rate limit.
3. Database & Storage Audit: every table, schema/migration, JSONB column, raw SQL query, index, sequence, cache layer, and file upload/object storage path.
4. Auth, Security & External Integrations: password hash algorithm, session/cookie/JWT format (and what is required to keep existing users logged in), OAuth, CSRF, CSP, payments/webhooks, email, and cron jobs.
5. CSS, Fonts, Icons & Static Assets Audit: every stylesheet, Tailwind/PostCSS config & custom tokens, theme classes (dark/CSS vars), font loading (next/font, Google Fonts, local WOFF2), icon libraries, public/ files, and image optimization routes (/_next/image).
6. Sibling Clients & Sidecars: any mobile apps, extensions, or external workers that talk to this backend, plus any pre-existing live bugs you discover.

Be exhaustive—cite exact file paths for every finding.`,
  },
  {
    title: 'Stage 1 — Architecture Blueprint & Spec (Owner Sign-Off Gate)',
    model: 'Claude Opus / Gemini Pro (High)',
    text: `Using MIGRATION_AUDIT.md, author a comprehensive, single-source-of-truth MIGRATION_BLUEPRINT.md to rebuild this application in Rust + Vanilla Web (zero runtime Node/React/Next.js/Vue/Prisma/Tailwind/Python frameworks) with 100% 1:1 visual, CSS, UX, API, and functional parity.

Your blueprint MUST cover:
1. Executive Pushbacks: explicitly call out anything that should NOT be rewritten (sibling mobile/extension clients, specialized media sidecars) and any open owner decisions needed before coding.
2. Target Architecture & Workspace Layout: Rust crate layout living alongside the untouched legacy app (rust/), exact crates (axum, askama, sqlx/rusqlite, tower-http, etc.), and whether any purely static routes can be served directly by the reverse proxy.
3. Day-1 CSS, Font, Icon & Asset Parity Pipeline: exact strategy so CSS cannot regress (build-time standalone @tailwindcss/cli scanning Askama templates + Vanilla JS into content-hashed CSS with zero runtime Node, OR exact token/preflight extraction; self-hosted WOFF2 fonts; build-time SVG icon macros; exact /public URL parity; CSP/MIME checks).
4. Vanilla ES Modules DOM Architecture: route-scoped <script type="module"> modules, safe DOM construction (no unsafe innerHTML), and how every interactive UI component (modals, drawers, forms, filters, dark mode) will work.
5. Auth, Security & Data Compatibility: session/cookie compatibility, CSRF, nonce/strict CSP, RBAC, SSRF protection, and DB migration/compatibility plan.
6. Strict Staging Isolation (STAGING_SAFE_MODE): how staging.<YOUR_DOMAIN> runs completely isolated from production (separate cloned DB with zero prod credentials, trapped emails via Mailpit, sandboxed webhooks/billing, quarantined crons, robots.txt Disallow: /, Basic Auth/Access gate).
7. Single-Touch Vertical Slice Plan: ordered vertical slices where each vertical is built to 100% completion (zero placeholder UI) and verified with Playwright before advancing.
8. 100% Parity Verification Matrix, Controlled Cutover Runbook (with <5s rollback), and Owner-Gated Decommissioning Checklist.

End by listing the exact decisions you need me to approve before Stage 2 begins. Do not start coding until I sign off.`,
  },
  {
    title: 'Stage 2 — Isolated Staging Spine + CSS/Asset Verification (Vertical 0)',
    model: 'Claude Sonnet / Gemini Pro (Standard)',
    text: `MIGRATION_BLUEPRINT.md is approved with these decisions:
<PASTE YOUR ANSWERS TO OPEN QUESTIONS HERE>

Execute Vertical 0 (Staging Spine & Visual Foundation) cleanly alongside the untouched legacy app:
1. Scaffold the Rust workspace (rust/), DB pool/migrations, auth/session/CSRF/CSP middleware, /healthz, and the build-time CSS + self-hosted fonts + SVG icon + static asset pipeline from MIGRATION_BLUEPRINT.md.
2. Set up the isolated staging deployment config (staging.<YOUR_DOMAIN>) with STAGING_SAFE_MODE=1 so production is 100% untouched.
3. Build the first complete page (base layout + header + navigation + footer + homepage) with full styling.
4. Run unit/integration tests AND a Playwright verification script comparing https://<YOUR_DOMAIN>/ vs https://staging.<YOUR_DOMAIN>/ across desktop (1440x900) and mobile (390x844).
5. Confirm: 0 console errors, 0 pageerrors, 0 HTTP >=400 assets, all stylesheets & fonts loaded, and matching computed styles on html, body, header, nav, h1, and footer. Fix any CSS/asset mismatch before reporting back.`,
  },
  {
    title: 'Stage 3 — Full 100% 1:1 Staging Parity Audit (Pre-Cutover Gate)',
    model: 'Claude Opus / Gemini Pro (High + Vision)',
    text: `All verticals are deployed on https://staging.<YOUR_DOMAIN>. Run a ruthless, 100% 1:1 parity audit comparing production (https://<YOUR_DOMAIN>) against staging (https://staging.<YOUR_DOMAIN>):

1. Run the full Playwright parity suite across EVERY route in MIGRATION_AUDIT.md on desktop (1440x900) and mobile (390x844):
   - Verify 0 pageerrors, 0 console.errors, 0 failed/404 asset requests, 0 broken images, 0 unloaded stylesheets, and 0 unintended horizontal overflow.
   - Compare computed CSS styles and visually inspect side-by-side screenshots (including modals, menus, forms, dark/light themes, and error states).
2. Run full Playwright E2E user journeys: auth (login/signup/logout/OAuth/password reset), every CRUD flow, search/filters/pagination, file uploads, test-mode payments/webhooks, email capture (Mailpit), and admin dashboards.
3. Run automated API contract, redirect, SEO (<title>, meta, canonical, JSON-LD, robots.txt, sitemap.xml), and security negative tests (CSRF 403, auth 401, RBAC 403, XSS escaping, rate limits).
4. Benchmark RAM usage, Docker image size, cold start, and p50/p99 TTFB vs production.
5. Write PARITY_REPORT.md. If ANY discrepancy exists—even a minor CSS spacing, font weight, or border mismatch—fix it and re-verify with Playwright until the report is 100% green.

DO NOT CUT OVER PRODUCTION YET. Present PARITY_REPORT.md for my sign-off.`,
  },
  {
    title: 'Stage 4A — Controlled Production Cutover (Keep Instant Rollback Ready)',
    model: 'Claude Opus / Gemini Pro (High)',
    text: `I have reviewed PARITY_REPORT.md and approve production cutover for <YOUR_DOMAIN>.

Execute the Controlled Cutover Runbook from MIGRATION_BLUEPRINT.md:
1. Confirm zero unverified commits, warm up the production Rust container on its internal port (STAGING_SAFE_MODE unset), and verify /healthz.
2. Quiesce crons/background writers, perform the brief read-only write freeze + final atomic DB sync, and run automated table row-count, sequence, and FK integrity verification across EVERY table. Abort and revert immediately if any count disagrees.
3. Perform the atomic reverse-proxy switch (Caddy/Nginx graceful reload), point crons to the Rust service, and STOP (do NOT delete!) the legacy app container and legacy DB volume so <5-second rollback stays available during the soak period.
4. Immediately run the Playwright live smoke suite (zero console/asset/CSS errors, auth, core routes, SEO, /healthz) and capture live docker stats / RAM usage.

DO NOT DECOMMISSION OR DELETE LEGACY FILES/CONTAINERS YET. Report the cutover result and rollback command.`,
  },
  {
    title: 'Stage 4B — Gated Decommissioning (Run ONLY After Clean Soak Period)',
    model: 'Claude Opus / Gemini Pro (High)',
    text: `The production soak period on <YOUR_DOMAIN> is clean and I explicitly approve decommissioning the legacy stack now.

Execute the Decommissioning Runbook:
1. Verify final production health, recent backups, and zero error spikes in logs.
2. Create an archived snapshot of the legacy DB/config and tag git with pre-decommission-legacy.
3. Retire and remove legacy app containers, unused BaaS/runtime sidecars, and temporary staging.<YOUR_DOMAIN> containers/volumes/proxy blocks/DNS entries (confirm with me first if we should keep staging alive).
4. Remove legacy framework directories and unused dependencies from the repo in a clean commit, and update README.md / Makefile / CI / deploy docs.
5. Run the full automated test suite, live Playwright smoke check, and report final production server RAM, CPU, and disk savings.`,
  },
];

const promptTitle = $('#prompt-title');
const promptModel = $('#prompt-model');
const promptText = $('#prompt-text');

const selectPrompt = (i) => {
  const p = PROMPTS[i];
  promptTitle.textContent = p.title;
  promptModel.textContent = p.model;
  promptText.textContent = p.text;
};
$$('.prompt-pill').forEach((pill) => {
  pill.addEventListener('click', () => {
    $$('.prompt-pill').forEach((p) => p.classList.toggle('active', p === pill));
    selectPrompt(Number(pill.dataset.prompt));
  });
});
selectPrompt(0);
