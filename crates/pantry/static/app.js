"use strict";

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

async function api(path, options = {}) {
  const response = await fetch(path, options);
  const data = response.status === 204 ? null : await response.json().catch(() => null);
  if (!response.ok) {
    const error = new Error(data?.error || "request_failed");
    error.status = response.status;
    error.data = data;
    throw error;
  }
  return data;
}

function formError(form, message) {
  const target = $("[data-error]", form);
  if (target) target.textContent = message || "";
}

function jsonOptions(method, body) {
  return {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  };
}

$$('[data-logout]').forEach((button) => {
  button.addEventListener("click", async () => {
    try { await api("/api/auth/logout", { method: "POST" }); } catch {}
    window.location.assign("/login");
  });
});

const loginForm = $("#login-form");
if (loginForm) {
  loginForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const button = $("button[type=submit]", loginForm);
    button.disabled = true;
    formError(loginForm, "");
    const fields = new FormData(loginForm);
    try {
      await api("/api/auth/login", jsonOptions("POST", {
        email: fields.get("email"), password: fields.get("password"),
      }));
      window.location.assign(fields.get("next") || "/");
    } catch (error) {
      formError(loginForm, error.status === 401 ? "Wrong email or password." : "Couldn't log in. Try again.");
    } finally { button.disabled = false; }
  });
}

const signupForm = $("#signup-form");
if (signupForm) {
  signupForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const button = $("button[type=submit]", signupForm);
    button.disabled = true;
    formError(signupForm, "");
    const fields = new FormData(signupForm);
    try {
      await api("/api/auth/signup", jsonOptions("POST", {
        name: fields.get("name"), email: fields.get("email"), password: fields.get("password"),
      }));
      window.location.assign("/");
    } catch (error) {
      formError(signupForm, error.status === 409
        ? "That email already has an account. Try logging in."
        : "Check your details — password needs at least 8 characters.");
    } finally { button.disabled = false; }
  });
}

const passwordForm = $("#change-password-form");
if (passwordForm) {
  passwordForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const fields = new FormData(passwordForm);
    formError(passwordForm, "");
    $("[data-success]", passwordForm).textContent = "";
    if (fields.get("newPassword") !== fields.get("confirmPassword")) {
      formError(passwordForm, "Passwords don't match.");
      return;
    }
    const button = $("button[type=submit]", passwordForm);
    button.disabled = true;
    try {
      await api("/api/auth/change-password", jsonOptions("POST", {
        currentPassword: fields.get("currentPassword"), newPassword: fields.get("newPassword"),
      }));
      passwordForm.reset();
      $("[data-success]", passwordForm).textContent = "Password changed.";
    } catch (error) {
      formError(passwordForm, error.status === 401
        ? "Your current password is incorrect."
        : "Couldn't change password. Check your details and try again.");
    } finally { button.disabled = false; }
  });
}

const pantryForm = $("#pantry-form");
if (pantryForm) {
  pantryForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const fields = new FormData(pantryForm);
    const button = $("button[type=submit]", pantryForm);
    button.disabled = true;
    formError(pantryForm, "");
    try {
      await api("/api/pantry", jsonOptions("POST", {
        name: fields.get("name"), category: fields.get("category") || undefined,
      }));
      window.location.reload();
    } catch (error) {
      formError(pantryForm, error.status === 409
        ? "That item is already in your pantry."
        : "Couldn't save the item. Check the fields and try again.");
      button.disabled = false;
    }
  });
}

$$('[data-delete-pantry]').forEach((button) => {
  button.addEventListener("click", async () => {
    button.disabled = true;
    try {
      await api(`/api/pantry/${encodeURIComponent(button.dataset.deletePantry)}`, { method: "DELETE" });
      window.location.reload();
    } catch {
      button.textContent = "Try again";
      button.disabled = false;
    }
  });
});

function normalize(value) {
  return value.toLowerCase().trim().replace(/\s+/g, " ").replace(/(es|s)$/, "");
}

function inPantry(ingredient, pantry) {
  const normalized = normalize(ingredient);
  return normalized.length > 0 && pantry.some((name) => {
    const pantryName = normalize(name);
    return pantryName.length > 0 && (normalized.includes(pantryName) || pantryName.includes(normalized));
  });
}

function ingredientLabel(ingredient) {
  const amount = ingredient.unit ? `${ingredient.quantity} ${ingredient.unit}` : `${ingredient.quantity}`;
  return `${amount} ${ingredient.name}${ingredient.notes ? ` (${ingredient.notes})` : ""}`;
}

function setupCookGuide(guide) {
  if (!guide || guide.dataset.ready) return;
  guide.dataset.ready = "true";
  const steps = $$('[data-cook-step]', guide);
  const toggle = $("#cook-toggle", guide);
  const controls = $("#cook-controls", guide);
  const progress = $("#cook-progress", guide);
  const back = $("#cook-back", guide);
  const next = $("#cook-next", guide);
  let current = 0;
  let cooking = false;
  function update() {
    guide.classList.toggle("cooking", cooking);
    steps.forEach((step, index) => step.classList.toggle("current", index === current));
    controls.hidden = !cooking;
    progress.hidden = !cooking;
    progress.textContent = `Step ${current + 1} of ${steps.length}`;
    toggle.textContent = cooking ? "View all" : "Cook mode";
    back.disabled = current === 0;
    next.disabled = current === steps.length - 1;
  }
  toggle.addEventListener("click", () => { cooking = !cooking; update(); });
  back.addEventListener("click", () => { current = Math.max(0, current - 1); update(); });
  next.addEventListener("click", () => { current = Math.min(steps.length - 1, current + 1); update(); });
  steps.forEach((step, index) => step.addEventListener("click", () => {
    if (cooking) { current = index; update(); }
  }));
  update();
}

setupCookGuide($("#cook-guide"));

function recipeView(recipe, pantry) {
  const view = element("div", "recipe-grid");
  const left = element("div", "stack");
  const shoppingSection = element("section");
  const shoppingHeading = element("div", "section-heading");
  const shoppingTitle = element("h2", "", "Shopping list");
  const copy = element("button", "btn btn-secondary btn-sm", "Copy");
  copy.type = "button";
  shoppingHeading.append(shoppingTitle, copy);
  const shoppingList = element("ul", "simple-list");
  shoppingSection.append(shoppingHeading, shoppingList);
  const ingredientSection = element("section");
  ingredientSection.append(element("h2", "", "Ingredients"));
  const ingredientList = element("ul", "ingredient-list");
  ingredientSection.append(ingredientList);
  left.append(shoppingSection, ingredientSection);
  const checked = recipe.ingredients.map((ingredient) => inPantry(ingredient.name, pantry));

  function updateShopping() {
    const missing = recipe.ingredients.filter((_, index) => !checked[index]);
    shoppingSection.hidden = missing.length === 0;
    shoppingTitle.textContent = `Shopping list (${missing.length})`;
    shoppingList.replaceChildren(...missing.map((ingredient) => element("li", "", ingredientLabel(ingredient))));
    copy.onclick = async () => {
      try {
        await navigator.clipboard.writeText(missing.map((ingredient) => `- ${ingredientLabel(ingredient)}`).join("\n"));
        copy.textContent = "Copied";
        setTimeout(() => { copy.textContent = "Copy"; }, 1500);
      } catch {}
    };
  }

  recipe.ingredients.forEach((ingredient, index) => {
    const item = element("li");
    const label = element("label", ingredient.checked ? "in-pantry" : "");
    const checkbox = element("input");
    checkbox.type = "checkbox";
    checkbox.checked = checked[index];
    checkbox.addEventListener("change", () => {
      checked[index] = checkbox.checked;
      item.classList.toggle("in-pantry", checked[index]);
      updateShopping();
    });
    label.append(checkbox, document.createTextNode(` ${ingredientLabel(ingredient)}`));
    item.append(label);
    if (!inPantry(ingredient.name, pantry)) {
      const add = element("button", "btn btn-secondary btn-sm", "+ Pantry");
      add.type = "button";
      add.addEventListener("click", async () => {
        add.disabled = true;
        try {
          await api("/api/pantry", jsonOptions("POST", { name: ingredient.name }));
          pantry.push(ingredient.name);
          checked[index] = true;
          checkbox.checked = true;
          item.classList.add("in-pantry");
          add.textContent = "Added";
          updateShopping();
        } catch (error) {
          if (error.status === 409) {
            checked[index] = true;
            checkbox.checked = true;
            add.textContent = "Added";
            updateShopping();
          } else {
            add.textContent = "Try again";
            add.disabled = false;
          }
        }
      });
      item.append(add);
    }
    ingredientList.append(item);
  });
  updateShopping();

  const guide = element("section");
  guide.id = "cook-guide";
  const heading = element("div", "section-heading");
  heading.append(element("h2", "", "Steps"));
  const toggle = element("button", "btn btn-secondary btn-sm", "Cook mode");
  toggle.id = "cook-toggle";
  toggle.type = "button";
  heading.append(toggle);
  const progress = element("p", "muted");
  progress.id = "cook-progress";
  const steps = element("ol", "steps");
  recipe.steps.forEach((step) => {
    const item = element("li");
    item.dataset.cookStep = "";
    item.append(element("span", "step-number", String(step.stepNumber)), element("p", "", step.instruction));
    steps.append(item);
  });
  const controls = element("div", "button-row");
  controls.id = "cook-controls";
  const back = element("button", "btn btn-secondary", "Back");
  back.id = "cook-back";
  back.type = "button";
  const next = element("button", "btn btn-primary", "Next");
  next.id = "cook-next";
  next.type = "button";
  controls.append(back, next);
  guide.append(heading, progress, steps, controls);
  view.append(left, guide);
  setupCookGuide(guide);
  return view;
}

const generatorForm = $("#generator-form");
if (generatorForm) {
  let pantry = [];
  let generated = null;
  const ideaField = $("#idea-field");
  const ingredientsField = $("#ingredients-field");
  const pantryField = $("#use-pantry-field");
  const freeTextField = $("#free-text-field");
  api("/api/pantry").then((data) => {
    pantry = data.items.map((item) => item.name);
    $("#pantry-count").textContent = pantry.length ? `(${pantry.length} items)` : "";
  }).catch(() => {});
  $$('input[name="mode"]', generatorForm).forEach((radio) => {
    radio.addEventListener("change", () => {
      const idea = radio.value === "idea" && radio.checked;
      if (idea || radio.checked) {
        const mode = new FormData(generatorForm).get("mode");
        ideaField.hidden = mode !== "idea";
        ingredientsField.hidden = mode === "idea";
        pantryField.hidden = mode === "idea";
        freeTextField.hidden = mode === "idea";
      }
    });
  });
  function payload() {
    const fields = new FormData(generatorForm);
    const mode = fields.get("mode");
    const body = { mode, model: fields.get("model") };
    if (mode === "idea") {
      body.idea = fields.get("idea").trim();
    } else {
      const parts = [];
      if (fields.get("usePantry")) parts.push(...pantry);
      if (fields.get("ingredients").trim()) parts.push(fields.get("ingredients").trim());
      body.ingredients = parts.join(", ");
      if (fields.get("freeText").trim()) body.freeText = fields.get("freeText").trim();
    }
    if (fields.get("cuisine").trim()) body.cuisine = fields.get("cuisine").trim();
    if (fields.get("maxTime")) body.maxTime = Number(fields.get("maxTime"));
    if (fields.get("servings")) body.servings = Number(fields.get("servings"));
    return body;
  }
  function promptSummary(body) {
    const lines = [body.mode === "idea" ? `Create a recipe for: ${body.idea}` : "Generate a recipe with these constraints:"];
    if (body.mode !== "idea") lines.push(`- Ingredients on hand: ${body.ingredients}`);
    if (body.cuisine) lines.push(`- Cuisine: ${body.cuisine}`);
    if (body.maxTime) lines.push(`- Maximum total time: ${body.maxTime} minutes`);
    if (body.servings) lines.push(`- Servings: ${body.servings}`);
    if (body.freeText) lines.push(`- Additional request: ${body.freeText}`);
    return lines.join("\n");
  }
  const loadingPhrases = {
    ingredients: [
      "Raiding your pantry…",
      "Pairing flavours & aromatics…",
      "Balancing salt, heat & acidity…",
      "Converting everything to crisp metric weights…",
      "Writing self-contained cooking steps…",
      "Timing the stove & prep order…",
      "Plating up your recipe…",
    ],
    idea: [
      "Studying your dish idea…",
      "Mapping classic techniques & ratios…",
      "Selecting ingredients in metric weights…",
      "Balancing seasoning & texture…",
      "Writing clear, self-contained steps…",
      "Final tasting & plating…",
    ],
  };
  generatorForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const button = $("button[type=submit]", generatorForm);
    const loadingBox = $("[data-loading]", generatorForm);
    const phraseEl = $("[data-loading-phrase]", generatorForm);
    const metaEl = $("[data-loading-meta]", generatorForm);
    button.disabled = true;
    const buttonLabel = button.textContent;
    button.innerHTML = '<span class="btn-spinner" aria-hidden="true"></span>Generating…';
    loadingBox.hidden = false;
    formError(generatorForm, "");
    const body = payload();
    const modelLabel = ($("[name=model]", generatorForm)?.selectedOptions[0]?.textContent || "").split(" — ")[0].trim();
    const phrases = loadingPhrases[body.mode] || loadingPhrases.ingredients;
    let phraseIndex = 0;
    let fadeTimeout = null;
    const startedAt = Date.now();
    phraseEl.textContent = phrases[0];
    phraseEl.classList.remove("phrase-fade");
    metaEl.textContent = `${modelLabel} · 0s`;
    const phraseTimer = setInterval(() => {
      phraseIndex = (phraseIndex + 1) % phrases.length;
      phraseEl.classList.add("phrase-fade");
      fadeTimeout = setTimeout(() => {
        phraseEl.textContent = phrases[phraseIndex];
        phraseEl.classList.remove("phrase-fade");
      }, 220);
    }, 2200);
    const metaTimer = setInterval(() => {
      metaEl.textContent = `${modelLabel} · ${Math.floor((Date.now() - startedAt) / 1000)}s`;
    }, 1000);
    try {
      const recipe = await api("/api/generate", jsonOptions("POST", body));
      generated = { recipe, prompt: promptSummary(body), model: body.model };
      const section = $("#generated");
      section.hidden = false;
      $("[data-recipe-title]", section).textContent = recipe.title;
      $("[data-recipe-servings]", section).textContent = recipe.servings ? `Serves ${recipe.servings}` : "";
      $("[data-recipe-view]", section).replaceChildren(recipeView(recipe, pantry));
      const save = $("#save-recipe");
      save.disabled = false;
      save.textContent = "Save recipe";
      $("[data-save-error]", section).textContent = "";
      section.scrollIntoView({ behavior: "smooth", block: "start" });
    } catch (error) {
      const messages = {
        invalid_model_output: "The model returned something we couldn't use. Try again.",
        openrouter_error: "The AI model had a hiccup — try again or switch models.",
        rate_limited: "Too many requests — give it a rest and try again later.",
        unknown_model: "That model isn't allowed. Pick another one.",
        missing_api_key: "OPENROUTER_API_KEY is not configured on the server.",
        invalid_request: body.mode === "idea" ? "Enter a dish idea first (at least 3 characters)." : "Add some ingredients (or enable your pantry) first.",
      };
      formError(generatorForm, messages[error.message] || "Generation failed. Please try again.");
    } finally {
      clearInterval(phraseTimer);
      clearInterval(metaTimer);
      if (fadeTimeout) clearTimeout(fadeTimeout);
      button.disabled = false;
      button.textContent = buttonLabel;
      loadingBox.hidden = true;
    }
  });
  $("#save-recipe").addEventListener("click", async () => {
    if (!generated) return;
    const save = $("#save-recipe");
    save.disabled = true;
    try {
      await api("/api/recipes", jsonOptions("POST", generated));
      save.textContent = "Saved ✓";
    } catch {
      save.disabled = false;
      $("[data-save-error]", $("#generated")).textContent = "Couldn't save. Try again.";
    }
  });
}

const editToggle = $("#edit-toggle");
if (editToggle) {
  const editForm = $("#edit-recipe-form");
  editToggle.addEventListener("click", () => { editForm.hidden = !editForm.hidden; });
  $("#edit-cancel").addEventListener("click", () => { editForm.hidden = true; });
  editForm.addEventListener("submit", async (event) => {
    event.preventDefault();
    const fields = new FormData(editForm);
    let ingredients;
    let steps;
    try {
      ingredients = JSON.parse(fields.get("ingredients"));
      steps = JSON.parse(fields.get("steps"));
    } catch {
      formError(editForm, "Ingredients and steps must be valid JSON.");
      return;
    }
    const body = {
      title: fields.get("title"), ingredients, steps,
      servings: fields.get("servings") ? Number(fields.get("servings")) : null,
    };
    try {
      await api(`/api/recipes/${encodeURIComponent(editForm.dataset.recipeId)}`, jsonOptions("PATCH", body));
      window.location.reload();
    } catch {
      formError(editForm, "Couldn't save. Check the recipe fields and try again.");
    }
  });
}

$$('[data-share-recipe]').forEach((button) => {
  button.addEventListener("click", async () => {
    button.disabled = true;
    try {
      await api(`/api/recipes/${encodeURIComponent(button.dataset.shareRecipe)}`, jsonOptions("PATCH", {
        isPublic: button.dataset.public !== "true",
      }));
      window.location.reload();
    } catch {
      button.textContent = "Try again";
      button.disabled = false;
    }
  });
});

$$('[data-delete-recipe]').forEach((button) => {
  button.addEventListener("click", async () => {
    if (!window.confirm("Delete this recipe? This can't be undone.")) return;
    button.disabled = true;
    try {
      await api(`/api/recipes/${encodeURIComponent(button.dataset.deleteRecipe)}`, { method: "DELETE" });
      window.location.assign("/saved");
    } catch {
      button.textContent = "Try again";
      button.disabled = false;
    }
  });
});

const search = $("#recipe-search");
const filter = $("#recipe-filter");
if (search && filter) {
  function filterRecipes() {
    const term = search.value.toLowerCase().trim();
    let visible = 0;
    $$('[data-recipe-item]').forEach((item) => {
      const matchesTerm = item.dataset.title.includes(term);
      const matchesFilter = filter.value === "all"
        || (filter.value === "shared") === (item.dataset.shared === "true");
      item.hidden = !(matchesTerm && matchesFilter);
      if (!item.hidden) visible += 1;
    });
    $("#no-filter-results").hidden = visible !== 0;
  }
  search.addEventListener("input", filterRecipes);
  filter.addEventListener("change", filterRecipes);
}
