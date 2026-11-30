(() => {
  "use strict";

  const page = document.body.dataset.page;
  const app = document.getElementById("app");
  const modalRoot = document.getElementById("modal-root");
  const catalogElement = document.getElementById("crema-catalog");
  const catalog = catalogElement ? JSON.parse(catalogElement.textContent) : { grinders: [], equipment: [] };
  const grinderTypes = { FLAT_BURR: "Flat burr", CONICAL_BURR: "Conical burr", BLADE: "Blade", OTHER: "Other" };
  const equipmentKinds = { ESPRESSO_MACHINE: "Espresso machine", POUR_OVER: "Pour-over", IMMERSION: "Immersion", MOKA_POT: "Moka pot", OTHER: "Other" };
  const roastLevels = ["Light", "Medium-Light", "Medium", "Medium-Dark", "Dark"];
  let toastTimer;

  function el(tag, attrs = {}, ...children) {
    const node = document.createElement(tag);
    for (const [key, value] of Object.entries(attrs || {})) {
      if (value === undefined || value === null || value === false) continue;
      if (key === "class") node.className = value;
      else if (key === "text") node.textContent = value;
      else if (key.startsWith("on") && typeof value === "function") node.addEventListener(key.slice(2), value);
      else if (key === "value" || key === "checked") node[key] = value;
      else if (value === true) node.setAttribute(key, "");
      else node.setAttribute(key, String(value));
    }
    for (const child of children.flat(Infinity)) {
      if (child === undefined || child === null || child === false) continue;
      node.append(child instanceof Node ? child : document.createTextNode(String(child)));
    }
    return node;
  }

  function btn(label, onClick, kind = "secondary", type = "button") {
    return el("button", { class: `btn ${kind}`, type, onclick: onClick }, label);
  }

  function clear(node) {
    while (node.firstChild) node.removeChild(node.firstChild);
    return node;
  }

  function notify(message) {
    const toast = document.getElementById("toast");
    toast.textContent = message;
    toast.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.classList.remove("show"), 2800);
  }

  async function api(path, options = {}) {
    const response = await fetch(path, options);
    if (response.status === 401 && !path.endsWith("/login")) {
      window.location.href = "/login";
      throw new Error("Please log in again.");
    }
    const data = response.status === 204 ? null : await response.json().catch(() => null);
    if (!response.ok) {
      const error = new Error(data?.error || `Request failed (${response.status})`);
      error.status = response.status;
      throw error;
    }
    return data;
  }

  function send(path, method, data) {
    return api(path, {
      method,
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(data),
    });
  }

  function formatDate(value) {
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? "—" : new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "short", year: "numeric" }).format(date);
  }

  function daysBetween(from, to) {
    const a = new Date(from);
    const b = new Date(to);
    return Math.round((Date.UTC(b.getUTCFullYear(), b.getUTCMonth(), b.getUTCDate()) - Date.UTC(a.getUTCFullYear(), a.getUTCMonth(), a.getUTCDate())) / 86400000);
  }

  function today() {
    const date = new Date();
    return `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  }

  function gearName(item, fallback = "Unnamed gear") {
    return [item?.manufacturer, item?.model].filter(Boolean).join(" ") || fallback;
  }

  function stars(rating) {
    return rating ? "★".repeat(rating) + "☆".repeat(5 - rating) : "—";
  }

  function numberText(value, suffix = "") {
    return value === null || value === undefined ? "—" : `${value}${suffix}`;
  }

  function field(label, name, options = {}) {
    const input = options.type === "textarea"
      ? el("textarea", { name, rows: options.rows || 2, placeholder: options.placeholder, required: options.required, maxlength: options.maxlength }, options.value || "")
      : options.type === "select"
        ? el("select", { name, required: options.required }, (options.options || []).map(option => {
            const [value, text] = Array.isArray(option) ? option : [option, option];
            return el("option", { value, selected: String(value) === String(options.value ?? "") }, text);
          }))
        : el("input", { name, type: options.type || "text", value: options.value ?? "", placeholder: options.placeholder, required: options.required, min: options.min, max: options.max, step: options.step, maxlength: options.maxlength });
    return el("label", {}, label, input);
  }

  function values(form) {
    return Object.fromEntries(new FormData(form).entries());
  }

  function nullable(value) {
    const trimmed = String(value ?? "").trim();
    return trimmed || null;
  }

  function numberValue(value) {
    return String(value ?? "").trim() === "" ? null : Number(value);
  }

  function formError(form, error) {
    const target = form.querySelector(".error");
    target.textContent = error?.message || "Couldn't save. Check the fields and try again.";
  }

  function openModal(title, content) {
    clear(modalRoot);
    const close = () => { clear(modalRoot); document.body.style.overflow = ""; };
    const closeButton = el("button", { class: "icon-button", type: "button", "aria-label": "Close", onclick: close }, "×");
    const modal = el("section", { class: "modal", role: "dialog", "aria-modal": "true", "aria-label": title },
      el("div", { class: "modal-head" }, el("h2", { text: title }), closeButton), content);
    const backdrop = el("div", { class: "modal-backdrop", onclick: event => { if (event.target === backdrop) close(); } }, modal);
    modalRoot.append(backdrop);
    document.body.style.overflow = "hidden";
    const escape = event => {
      if (event.key === "Escape") { close(); document.removeEventListener("keydown", escape); }
    };
    document.addEventListener("keydown", escape);
    modal.querySelector("input, select, textarea")?.focus();
    return close;
  }

  function main(...children) {
    const container = el("main", { class: "container" }, ...children);
    app.replaceChildren(container);
    return container;
  }

  function showLoadError(error) {
    main(el("section", { class: "card card-pad" }, el("h1", { text: "Something went wrong" }), el("p", { class: "muted", text: error.message })));
  }

  function beanForm(bean, onSaved, hostModal = true) {
    const editing = Boolean(bean);
    const form = el("form", { class: "stack" });
    form.append(
      el("div", { class: "grid two" },
        field("Name *", "name", { value: bean?.name, required: true, placeholder: "Ethiopia Guji" }),
        field("Roast date *", "roastDate", { type: "date", value: bean?.roastDate?.slice(0, 10), required: true })),
      el("div", { class: "grid two" },
        field("Roaster", "roaster", { value: bean?.roaster, placeholder: "Square Mile" }),
        field("Origin", "origin", { value: bean?.origin, placeholder: "Ethiopia" }),
        field("Variety", "variety", { value: bean?.variety, placeholder: "Heirloom" }),
        field("Process", "process", { value: bean?.process, placeholder: "Washed / Natural / Honey" }),
        field("Roast level", "roastLevel", { type: "select", value: bean?.roastLevel, options: [["", "Not specified"], ...roastLevels] }),
        field("Altitude", "altitude", { value: bean?.altitude, placeholder: "1800–2100 masl" })),
      field("Tasting notes", "tastingNotes", { value: bean?.tastingNotes, placeholder: "blueberry, jasmine, dark chocolate" }),
      field("Notes", "notes", { type: "textarea", value: bean?.notes }),
      el("p", { class: "error", role: "alert" }),
      el("div", { class: "form-actions" }, btn(editing ? "Save changes" : "Add bean", null, "primary", "submit"))
    );
    form.addEventListener("submit", async event => {
      event.preventDefault();
      const submit = form.querySelector("button[type=submit]");
      submit.disabled = true;
      const data = values(form);
      for (const key of Object.keys(data)) if (key !== "name" && key !== "roastDate") data[key] = nullable(data[key]);
      if (!editing) for (const key of Object.keys(data)) if (data[key] === null) delete data[key];
      try {
        await send(editing ? `/api/beans/${bean.id}` : "/api/beans", editing ? "PATCH" : "POST", data);
        notify(editing ? "Bean updated" : "Bean added to your library");
        await onSaved();
      } catch (error) {
        formError(form, error);
        submit.disabled = false;
      }
    });
    if (hostModal) {
      const close = openModal(editing ? "Edit bean" : "Add a new bean", form);
      const original = onSaved;
      form.addEventListener("submit", event => { if (!event.defaultPrevented && !form.querySelector("button[type=submit]").disabled) close(); }, { once: false });
      return { form, close, original };
    }
    return form;
  }

  function beanCard(bean) {
    const age = daysBetween(bean.roastDate, new Date());
    return el("a", { class: "card bean-card", href: `/coffee/${encodeURIComponent(bean.id)}` },
      el("div", { class: "row spread" }, el("h2", { text: bean.name }), bean.archived ? el("span", { class: "badge archived", text: "Archived" }) : null),
      el("p", { class: "bean-meta", text: [bean.roaster, bean.origin].filter(Boolean).join(" · ") || "Origin not specified" }),
      el("p", { class: "bean-meta", text: [bean.process, bean.roastLevel].filter(Boolean).join(" · ") }),
      bean.tastingNotes ? el("p", { class: "bean-meta", text: bean.tastingNotes }) : null,
      el("div", { class: "card-bottom" },
        el("span", { class: "badge", text: `${age} day${age === 1 ? "" : "s"} old` }),
        el("span", { class: "small muted", text: `${bean.brewCount} brew${bean.brewCount === 1 ? "" : "s"}` })),
      el("div", { class: "row spread" },
        el("span", { class: "small muted", text: `Roasted ${formatDate(bean.roastDate)}` }),
        el("span", { class: "rating small", title: bean.bestRating ? `Best rating: ${bean.bestRating}/5` : "No ratings yet", text: bean.bestRating ? stars(bean.bestRating) : "Not rated" })),
      bean.latestBrew ? el("p", { class: "small muted", text: `Latest: ${bean.latestBrew.methodLabel} · ${formatDate(bean.latestBrew.brewDate)}` }) : null
    );
  }

  async function loadCoffee() {
    let archived = new URLSearchParams(location.search).get("view") === "archived";
    let beans = await api(`/api/beans?archived=${archived}`);
    const heading = el("div", { class: "page-head" },
      el("div", {}, el("p", { class: "eyebrow", text: "YOUR COFFEE LIBRARY" }), el("h1", { text: "Coffee" }), el("p", { class: "muted", text: "Every bag, every brew, one delicious journal." })),
      btn("+ Add bean", () => {
        const form = beanForm(null, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadCoffee(); });
        return form;
      }, "primary"));
    const tabs = el("div", { class: "tabs", role: "tablist" },
      el("button", { class: `tab ${archived ? "" : "active"}`, role: "tab", "aria-selected": !archived, onclick: () => { history.pushState({}, "", "/coffee"); loadCoffee(); } }, "Active"),
      el("button", { class: `tab ${archived ? "active" : ""}`, role: "tab", "aria-selected": archived, onclick: () => { history.pushState({}, "", "/coffee?view=archived"); loadCoffee(); } }, "Archived"));
    const search = el("input", { class: "search", type: "search", placeholder: "Search name, roaster, origin…", "aria-label": "Search beans" });
    const grid = el("div", { class: "bean-grid" });
    const draw = () => {
      const query = search.value.trim().toLocaleLowerCase();
      const filtered = beans.filter(bean => [bean.name, bean.roaster, bean.origin].filter(Boolean).some(value => value.toLocaleLowerCase().includes(query)));
      grid.replaceChildren(...(filtered.length ? filtered.map(beanCard) : [el("div", { class: "card empty" }, query ? `No beans match “${search.value}”.` : archived ? "No archived beans yet." : "No beans yet — add your first bag above.")]));
    };
    search.addEventListener("input", draw);
    main(heading, tabs, search, grid);
    draw();
  }

  function optionRows(items, selected, includeArchived = false) {
    const options = [["", "— none —"]];
    for (const item of items) {
      if (!item.archived || item.id === selected || includeArchived) options.push([item.id, gearName(item) + (item.archived ? " (archived)" : "")]);
    }
    return options;
  }

  function brewForm(beanId, brew, methods, grinders, equipment, onSaved, inModal = false) {
    const editing = Boolean(brew);
    const form = el("form", { class: "stack" });
    const methodOptions = methods.map(method => [method.id, method.label]);
    form.append(
      el("div", { class: "grid three" },
        field("Method *", "methodId", { type: "select", required: true, value: brew?.methodId || methodOptions[0]?.[0], options: methodOptions }),
        field("Brew date *", "brewDate", { type: "date", required: true, value: brew?.brewDate?.slice(0, 10) || today() }),
        field("Grind setting", "grindSetting", { type: "number", min: 0, max: 100, step: .1, value: brew?.grindSetting, placeholder: "3.5" })),
      el("div", { class: "grid two" },
        field("Grinder", "grinderId", { type: "select", value: brew?.grinderId, options: optionRows(grinders, brew?.grinderId) }),
        field("Equipment", "equipmentId", { type: "select", value: brew?.equipmentId, options: optionRows(equipment, brew?.equipmentId) })),
      el("div", { class: "grid three" },
        field("Dose (g)", "doseG", { type: "number", min: .01, step: .1, value: brew?.doseG, placeholder: "18" }),
        field("Yield (g)", "yieldG", { type: "number", min: .01, step: .1, value: brew?.yieldG, placeholder: "36" }),
        field("Time (s)", "brewTimeSec", { type: "number", min: 1, step: 1, value: brew?.brewTimeSec, placeholder: "28" })),
      field("Rating", "rating", { type: "select", value: brew?.rating, options: [["", "No rating"], [1, "★ 1"], [2, "★★ 2"], [3, "★★★ 3"], [4, "★★★★ 4"], [5, "★★★★★ 5"]] }),
      field("Notes", "notes", { type: "textarea", value: brew?.notes, placeholder: "What worked? What would you change?" }),
      el("p", { class: "error", role: "alert" }),
      el("div", { class: "form-actions" }, btn(editing ? "Save changes" : "Log brew", null, "primary", "submit"))
    );
    form.addEventListener("submit", async event => {
      event.preventDefault();
      const submit = form.querySelector("button[type=submit]");
      submit.disabled = true;
      const raw = values(form);
      const data = {
        methodId: raw.methodId,
        brewDate: raw.brewDate,
        grinderId: nullable(raw.grinderId),
        equipmentId: nullable(raw.equipmentId),
        grindSetting: numberValue(raw.grindSetting),
        doseG: numberValue(raw.doseG),
        yieldG: numberValue(raw.yieldG),
        brewTimeSec: numberValue(raw.brewTimeSec),
        rating: numberValue(raw.rating),
        notes: nullable(raw.notes),
      };
      if (!editing) for (const key of Object.keys(data)) if (data[key] === null && key !== "grinderId" && key !== "equipmentId") delete data[key];
      try {
        await send(editing ? `/api/beans/${beanId}/brews/${brew.id}` : `/api/beans/${beanId}/brews`, editing ? "PATCH" : "POST", data);
        notify(editing ? "Brew updated" : "Brew logged");
        await onSaved();
      } catch (error) {
        formError(form, error);
        submit.disabled = false;
      }
    });
    if (inModal) openModal("Edit brew", form);
    return form;
  }

  function dialInTable(bean) {
    const best = new Map();
    for (const brew of bean.brews) {
      if (brew.grindSetting === null) continue;
      const key = `${brew.methodId}:${brew.grinderId || "none"}`;
      const current = best.get(key);
      if (!current || (brew.rating || 0) > (current.rating || 0) || ((brew.rating || 0) === (current.rating || 0) && new Date(brew.brewDate) > new Date(current.brewDate))) best.set(key, brew);
    }
    if (!best.size) return null;
    const rows = [...best.values()].map(brew => {
      const ratio = brew.doseG && brew.yieldG ? `1:${(brew.yieldG / brew.doseG).toFixed(1)}` : "—";
      return el("tr", {},
        el("td", { text: brew.method.label }),
        el("td", { text: brew.grinderRef ? gearName(brew.grinderRef, "Unnamed grinder") : brew.grinder || "No grinder" }),
        el("td", { text: brew.equipmentRef ? gearName(brew.equipmentRef) : "—" }),
        el("td", { text: brew.grindSetting }),
        el("td", { text: `${numberText(brew.doseG, "g")} / ${numberText(brew.yieldG, "g")}` }),
        el("td", { text: ratio }),
        el("td", { text: numberText(brew.brewTimeSec, "s") }),
        el("td", { class: "rating", text: stars(brew.rating) }));
    });
    return el("section", { class: "card card-pad section" }, el("h2", { text: "Dial-in summary" }), el("p", { class: "muted small", text: "Your best-rated setting for each method and grinder." }),
      el("div", { class: "table-wrap" }, el("table", {}, el("thead", {}, el("tr", {}, ...["Method", "Grinder", "Equipment", "Setting", "Dose / yield", "Ratio", "Time", "Rating"].map(text => el("th", { text })))), el("tbody", {}, ...rows))));
  }

  const SVG_NS = "http://www.w3.org/2000/svg";
  function svgEl(tag, attrs = {}, ...children) {
    const node = document.createElementNS(SVG_NS, tag);
    for (const [key, value] of Object.entries(attrs)) node.setAttribute(key, String(value));
    for (const child of children) node.append(child);
    return node;
  }

  function chartPanel(title, points, min, max) {
    const width = 360, height = 190, left = 34, right = 12, top = 14, bottom = 28;
    const first = points[0].date.getTime(), last = points.at(-1).date.getTime();
    const x = time => first === last ? left + (width - left - right) / 2 : left + (time - first) / (last - first) * (width - left - right);
    const y = value => max === min ? top + (height - top - bottom) / 2 : top + (1 - (value - min) / (max - min)) * (height - top - bottom);
    const svg = svgEl("svg", { viewBox: `0 0 ${width} ${height}`, class: "chart", role: "img", "aria-label": title });
    for (const tick of [min, (min + max) / 2, max]) {
      svg.append(svgEl("line", { x1: left, x2: width - right, y1: y(tick), y2: y(tick), class: "grid-line" }));
      const label = svgEl("text", { x: left - 5, y: y(tick) + 3, "text-anchor": "end" });
      label.textContent = Number.isInteger(tick) ? String(tick) : tick.toFixed(1);
      svg.append(label);
    }
    svg.append(svgEl("polyline", { points: points.map(point => `${x(point.date.getTime())},${y(point.value)}`).join(" "), class: "series" }));
    for (const point of points) {
      const circle = svgEl("circle", { cx: x(point.date.getTime()), cy: y(point.value), r: 3.2, class: "point" });
      const tooltip = svgEl("title");
      tooltip.textContent = `${formatDate(point.date)} — ${point.value}`;
      circle.append(tooltip);
      svg.append(circle);
    }
    const tickIndices = [...new Set([0, Math.floor((points.length - 1) / 2), points.length - 1])];
    for (const index of tickIndices) {
      const label = svgEl("text", { x: x(points[index].date.getTime()), y: height - 7, "text-anchor": index === 0 ? "start" : index === points.length - 1 ? "end" : "middle" });
      label.textContent = formatDate(points[index].date);
      svg.append(label);
    }
    return el("div", {}, el("h3", { class: "small muted", text: title }), svg);
  }

  function brewChart(brews) {
    const sorted = [...brews].sort((a, b) => new Date(a.brewDate) - new Date(b.brewDate));
    const ratings = sorted.filter(brew => brew.rating !== null).map(brew => ({ date: new Date(brew.brewDate), value: brew.rating }));
    const grinds = sorted.filter(brew => brew.grindSetting !== null).map(brew => ({ date: new Date(brew.brewDate), value: brew.grindSetting }));
    if (ratings.length < 2 && grinds.length < 2) return null;
    const panels = [];
    if (ratings.length >= 2) panels.push(chartPanel("Rating over time", ratings, 1, 5));
    if (grinds.length >= 2) {
      const values = grinds.map(point => point.value), min = Math.min(...values), max = Math.max(...values);
      const padding = max === min ? Math.max(Math.abs(min) * .05, 1) : (max - min) * .05;
      panels.push(chartPanel("Grind setting trend", grinds, min - padding, max + padding));
    }
    return el("section", { class: "card card-pad section" }, el("h2", { text: "Brew history" }), el("div", { class: "chart-grid" }, ...panels));
  }

  function grindText(brew) {
    const grinder = brew.grinderRef ? gearName(brew.grinderRef, "Unnamed grinder") : brew.grinder;
    if (grinder && brew.grindSetting !== null) return `${grinder} · ${brew.grindSetting}`;
    if (grinder) return grinder;
    if (brew.grindSetting !== null) return String(brew.grindSetting);
    return brew.grindSize || "—";
  }

  function brewTable(bean, methods, grinders, equipment) {
    if (!bean.brews.length) return el("p", { class: "muted", text: "No brews logged yet — log your first brew below." });
    const rows = bean.brews.map(brew => el("tr", {},
      el("td", { text: formatDate(brew.brewDate) }),
      el("td", { text: brew.method.label }),
      el("td", { text: grindText(brew) }),
      el("td", { text: brew.equipmentRef ? gearName(brew.equipmentRef) : "—" }),
      el("td", { text: `${numberText(brew.doseG, "g")} / ${numberText(brew.yieldG, "g")} / ${numberText(brew.brewTimeSec, "s")}` }),
      el("td", { text: `${daysBetween(bean.roastDate, brew.brewDate)} days` }),
      el("td", { class: "rating", text: stars(brew.rating) }),
      el("td", { text: brew.notes || "" }),
      el("td", { class: "actions" },
        el("button", { class: "link-button", type: "button", onclick: () => brewForm(bean.id, brew, methods, grinders, equipment, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadBean(); }, true) }, "Edit"),
        el("button", { class: "link-button danger-text", type: "button", onclick: async event => {
          if (!confirm("Delete this brew? This can't be undone.")) return;
          event.currentTarget.disabled = true;
          try { await api(`/api/beans/${bean.id}/brews/${brew.id}`, { method: "DELETE" }); notify("Brew deleted"); await loadBean(); }
          catch (error) { notify(error.message); event.currentTarget.disabled = false; }
        } }, "Delete"))));
    return el("div", { class: "card table-wrap" }, el("table", {},
      el("thead", {}, el("tr", {}, ...["Date", "Method", "Grind", "Equipment", "Dose / yield / time", "Age", "Rating", "Notes", ""].map(text => el("th", { text })))),
      el("tbody", {}, ...rows)));
  }

  async function loadBean() {
    const beanId = document.body.dataset.beanId;
    const [bean, methods, grinders, equipment] = await Promise.all([
      api(`/api/beans/${encodeURIComponent(beanId)}`), api("/api/brew-methods"), api("/api/grinders"), api("/api/equipment"),
    ]);
    const age = daysBetween(bean.roastDate, new Date());
    const best = bean.brews.reduce((value, brew) => Math.max(value, brew.rating || 0), 0);
    const header = el("section", { class: "card hero" },
      el("div", { class: "page-head" },
        el("div", {},
          el("a", { class: "small muted", href: "/coffee" }, "← Back to coffee"),
          el("h1", {}, bean.name, " ", bean.archived ? el("span", { class: "badge archived", text: "Archived" }) : null),
          el("p", { class: "muted", text: [bean.roaster, bean.origin, bean.variety].filter(Boolean).join(" · ") || "Coffee journal" }),
          el("p", { class: "muted small", text: [bean.process, bean.roastLevel, bean.altitude].filter(Boolean).join(" · ") }),
          bean.tastingNotes ? el("p", { text: bean.tastingNotes }) : null,
          bean.notes ? el("p", { class: "small", text: bean.notes }) : null),
        el("div", { class: "hero-actions" },
          btn("Edit bean", () => beanForm(bean, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadBean(); })),
          btn(bean.archived ? "Unarchive" : "Archive", async () => { await send(`/api/beans/${bean.id}`, "PATCH", { archived: !bean.archived }); await loadBean(); }))),
      el("div", { class: "stat-row" },
        el("div", { class: "stat" }, el("strong", { text: bean.brews.length }), el("span", { text: "BREWS LOGGED" })),
        el("div", { class: "stat" }, el("strong", { text: age }), el("span", { text: "DAYS SINCE ROAST" })),
        el("div", { class: "stat" }, el("strong", { text: best ? `${best}/5` : "—" }), el("span", { text: "BEST RATING" })),
        el("div", { class: "stat" }, el("strong", { text: formatDate(bean.roastDate) }), el("span", { text: "ROAST DATE" }))));
    const addSection = el("section", { class: "section" }, el("h2", { text: "Log a brew" }), el("div", { class: "card card-pad" }, brewForm(bean.id, null, methods, grinders, equipment, loadBean)));
    main(header, dialInTable(bean), brewChart(bean.brews), el("section", { class: "section" }, el("h2", { text: "Brew log" }), brewTable(bean, methods, grinders, equipment)), addSection);
  }

  function gearForm(kind, item, onSaved) {
    const isGrinder = kind === "grinders";
    const editing = Boolean(item);
    const form = el("form", { class: "stack" });
    const presets = isGrinder ? catalog.grinders : catalog.equipment;
    const typeKey = isGrinder ? "type" : "kind";
    const preset = field("Quick-fill from catalog", "catalogSlug", { type: "select", value: item?.catalogSlug, options: [["", "Custom entry"], ...presets.map(entry => [entry.slug, `${entry.brand} ${entry.model}`])] });
    preset.querySelector("select").addEventListener("change", event => {
      const entry = presets.find(candidate => candidate.slug === event.target.value);
      if (!entry) return;
      form.elements.manufacturer.value = entry.brand;
      form.elements.model.value = entry.model;
      form.elements[typeKey].value = isGrinder ? entry.type : entry.kind;
    });
    const labels = isGrinder ? grinderTypes : equipmentKinds;
    form.append(preset,
      el("div", { class: "grid two" },
        field("Manufacturer", "manufacturer", { value: item?.manufacturer, placeholder: isGrinder ? "Timemore" : "Lelit" }),
        field("Model", "model", { value: item?.model, placeholder: isGrinder ? "Sculptor 078s" : "Bianca V3" })),
      field(isGrinder ? "Type" : "Kind", typeKey, { type: "select", value: item?.[typeKey], options: [["", "Not specified"], ...Object.entries(labels)] }),
      field("Notes", "notes", { type: "textarea", value: item?.notes }),
      el("p", { class: "error", role: "alert" }),
      el("div", { class: "form-actions" }, btn(editing ? "Save changes" : isGrinder ? "Add grinder" : "Add equipment", null, "primary", "submit")));
    form.addEventListener("submit", async event => {
      event.preventDefault();
      const submit = form.querySelector("button[type=submit]");
      submit.disabled = true;
      const raw = values(form);
      const data = Object.fromEntries(Object.entries(raw).map(([key, value]) => [key, nullable(value)]));
      if (!editing) for (const key of Object.keys(data)) if (data[key] === null) delete data[key];
      try {
        await send(editing ? `/api/${kind}/${item.id}` : `/api/${kind}`, editing ? "PATCH" : "POST", data);
        notify(`${isGrinder ? "Grinder" : "Equipment"} ${editing ? "updated" : "added"}`);
        await onSaved();
      } catch (error) { formError(form, error); submit.disabled = false; }
    });
    openModal(editing ? `Edit ${isGrinder ? "grinder" : "equipment"}` : `Add ${isGrinder ? "grinder" : "equipment"}`, form);
    return form;
  }

  function gearCard(kind, item) {
    const isGrinder = kind === "grinders";
    const typeKey = isGrinder ? "type" : "kind";
    const labels = isGrinder ? grinderTypes : equipmentKinds;
    return el("article", { class: "card gear-card" },
      el("div", { class: "row spread" },
        el("div", {}, el("h3", { text: gearName(item, isGrinder ? "Unnamed grinder" : "Unnamed equipment") }), item.archived ? el("span", { class: "badge archived", text: "Archived" }) : null,
          el("p", { class: "small muted", text: `${labels[item[typeKey]] || item[typeKey] || "Type not specified"} · ${item.brewCount} brew${item.brewCount === 1 ? "" : "s"}` }),
          item.notes ? el("p", { class: "small", text: item.notes }) : null),
        el("div", { class: "gear-actions" },
          btn("Edit", () => gearForm(kind, item, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadGear(); }), "secondary small-btn"),
          btn(item.archived ? "Unarchive" : "Archive", async () => { await send(`/api/${kind}/${item.id}`, "PATCH", { archived: !item.archived }); await loadGear(); }, "secondary small-btn"),
          btn("Delete", async () => {
            if (!confirm(`Delete ${gearName(item)}?`)) return;
            try { await api(`/api/${kind}/${item.id}`, { method: "DELETE" }); notify("Gear deleted"); await loadGear(); }
            catch (error) { notify(error.status === 409 ? "This gear has brew logs. Archive it instead." : error.message); }
          }, "danger small-btn"))));
  }

  async function loadGear() {
    const [grinders, equipment] = await Promise.all([api("/api/grinders"), api("/api/equipment")]);
    main(
      el("div", { class: "page-head" }, el("div", {}, el("p", { class: "eyebrow", text: "YOUR BREWING SETUP" }), el("h1", { text: "Gear" }), el("p", { class: "muted", text: "Keep your grinders and brewers ready for every log." })), el("a", { class: "small muted", href: "/coffee" }, "← Back to coffee")),
      el("section", { class: "section" },
        el("div", { class: "row spread" }, el("h2", { text: "Grinders" }), btn("+ Add grinder", () => gearForm("grinders", null, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadGear(); }), "primary")),
        el("div", { class: "gear-list" }, ...(grinders.length ? grinders.map(item => gearCard("grinders", item)) : [el("p", { class: "muted", text: "No grinders yet." })]))),
      el("section", { class: "section" },
        el("div", { class: "row spread" }, el("h2", { text: "Equipment" }), btn("+ Add equipment", () => gearForm("equipment", null, async () => { clear(modalRoot); document.body.style.overflow = ""; await loadGear(); }), "primary")),
        el("div", { class: "gear-list" }, ...(equipment.length ? equipment.map(item => gearCard("equipment", item)) : [el("p", { class: "muted", text: "No equipment yet." })]))));
  }

  function initLogin() {
    const form = document.getElementById("login-form");
    form.addEventListener("submit", async event => {
      event.preventDefault();
      const password = document.getElementById("login-password").value;
      const error = document.getElementById("login-error");
      const submit = form.querySelector("button[type=submit]");
      error.textContent = "";
      submit.disabled = true;
      submit.textContent = "Checking…";
      try {
        await send("/api/login", "POST", { password });
        const candidate = new URLSearchParams(location.search).get("next") || "/coffee";
        const safe = candidate.startsWith("/") && !candidate.startsWith("//") && !candidate.includes("\\") && !/[\u0000-\u001f\u007f]/.test(candidate) ? candidate : "/coffee";
        location.href = safe;
      } catch (requestError) {
        error.textContent = requestError.status === 401 ? "Wrong password." : requestError.status === 429 ? "Too many attempts. Try again later." : "Couldn't log in. Try again.";
        submit.disabled = false;
        submit.textContent = "Log in";
      }
    });
  }

  if (page === "login") {
    initLogin();
    return;
  }

  document.querySelector(`[data-nav="${page === "gear" ? "gear" : "coffee"}"]`)?.classList.add("active");
  const logout = document.getElementById("logout");
  logout.hidden = document.body.dataset.auth !== "true";
  logout.addEventListener("click", async () => {
    try { await api("/api/logout", { method: "POST" }); } finally { location.href = "/login"; }
  });

  const load = page === "coffee" ? loadCoffee : page === "gear" ? loadGear : loadBean;
  load().catch(showLoadError);
})();
