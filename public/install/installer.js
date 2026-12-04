(() => {
  const THEMES = {
    atom: { name: "Atom", text: "Bright and clean, with light colors." },
    dusk: { name: "Dusk", text: "Dark and calm, with the hotel view behind every page." },
    official: { name: "Official", text: "The classic hotel look, with large artwork." },
  };
  const STEPS = ["hotel", "theme", "owner", "players", "done"];

  const screen = document.getElementById("screen");
  const steps = document.getElementById("steps");
  let state = null;
  let buildTimer = null;
  let finished = false;

  function cookie(name) {
    const match = document.cookie.match(new RegExp(`(?:^|; )${name}=([^;]*)`));
    return match ? decodeURIComponent(match[1]) : "";
  }

  async function api(method, path, body) {
    if (method !== "GET" && !cookie("XSRF-TOKEN")) {
      await fetch("/sanctum/csrf-cookie", { credentials: "same-origin" });
    }
    const response = await fetch(`/api/install${path}`, {
      method,
      credentials: "same-origin",
      headers: {
        Accept: "application/json",
        "Content-Type": "application/json",
        "X-XSRF-TOKEN": cookie("XSRF-TOKEN"),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const data = response.status === 204 ? null : await response.json().catch(() => null);
    if (!response.ok) {
      const error = new Error(data?.message || `The server answered ${response.status}.`);
      error.status = response.status;
      error.errors = data?.errors || {};
      throw error;
    }
    return data?.data ?? null;
  }

  function show(name, step) {
    clearInterval(buildTimer);
    screen.replaceChildren(document.getElementById(`tpl-${name}`).content.cloneNode(true));
    steps.hidden = !step;
    if (step) {
      const current = STEPS.indexOf(step);
      steps.querySelectorAll("li").forEach((item, index) => {
        item.classList.toggle("done", index < current);
        item.classList.toggle("current", index === current);
      });
    }
    screen.querySelector("[autofocus]")?.focus();
    screen.querySelector("[data-confetti]")?.addEventListener("click", confetti);
    if (name === "installed" || name === "done") confetti();
  }

  function confetti() {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const canvas = document.createElement("canvas");
    canvas.className = "confetti";
    document.body.append(canvas);
    const context = canvas.getContext("2d");
    const ratio = window.devicePixelRatio || 1;
    const width = innerWidth;
    const height = innerHeight;
    canvas.width = width * ratio;
    canvas.height = height * ratio;
    context.scale(ratio, ratio);

    const colors = ["#ac93da", "#957cc3", "#e4d2ff", "#eab308", "#fde047", "#f472b6", "#34d399", "#60a5fa"];
    const pieces = [];
    const burst = (x, angle, count) => {
      for (let i = 0; i < count; i++) {
        const spread = angle + (Math.random() - 0.5) * 0.9;
        const speed = 9 + Math.random() * 11;
        pieces.push({
          x, y: height + 10,
          vx: Math.cos(spread) * speed, vy: -Math.sin(spread) * speed * 1.35,
          size: 6 + Math.random() * 7, spin: Math.random() * 6, turn: (Math.random() - 0.5) * 0.3,
          wobble: Math.random() * 6, color: colors[i % colors.length], round: Math.random() < 0.3, life: 0,
        });
      }
    };
    burst(0, Math.PI / 3, 110);
    burst(width, (Math.PI * 2) / 3, 110);
    for (let i = 0; i < 70; i++) {
      pieces.push({
        x: Math.random() * width, y: -20 - Math.random() * height * 0.6, vx: (Math.random() - 0.5) * 2, vy: 2 + Math.random() * 2,
        size: 6 + Math.random() * 6, spin: Math.random() * 6, turn: (Math.random() - 0.5) * 0.2,
        wobble: Math.random() * 6, color: colors[i % colors.length], round: Math.random() < 0.3, life: 0,
      });
    }

    const started = performance.now();
    const frame = (now) => {
      const fade = Math.max(0, 1 - (now - started - 3500) / 1500);
      context.clearRect(0, 0, width, height);
      for (const piece of pieces) {
        piece.life += 1;
        piece.vx *= 0.985;
        piece.vy = piece.vy * 0.985 + 0.32;
        piece.x += piece.vx + Math.sin((piece.life + piece.wobble * 10) / 12) * 0.8;
        piece.y += piece.vy;
        piece.spin += piece.turn;
        context.save();
        context.globalAlpha = fade;
        context.translate(piece.x, piece.y);
        context.rotate(piece.spin);
        context.fillStyle = piece.color;
        if (piece.round) {
          context.beginPath();
          context.arc(0, 0, piece.size / 2.4, 0, Math.PI * 2);
          context.fill();
        } else {
          context.fillRect(-piece.size / 2, -piece.size / 4, piece.size, (piece.size / 2) * Math.abs(Math.cos(piece.life / 8)) + 1);
        }
        context.restore();
      }
      if (fade > 0) requestAnimationFrame(frame);
      else canvas.remove();
    };
    requestAnimationFrame(frame);
  }

  function showErrors(form, error) {
    form.querySelectorAll("[data-error]").forEach((line) => (line.textContent = ""));
    const fields = Object.entries(error.errors || {});
    if (!fields.length) {
      const fallback = form.querySelector("[data-error]");
      if (fallback) fallback.textContent = error.message;
      return;
    }
    for (const [field, messages] of fields) {
      const key = field === "password_confirmation" ? "password" : field;
      const line = form.querySelector(`[data-error="${key}"]`) || form.querySelector("[data-error]");
      if (line) line.textContent = messages[0];
    }
  }

  function onSubmit(form, handler) {
    form.addEventListener("submit", async (event) => {
      event.preventDefault();
      const button = form.querySelector("button[type=submit]");
      button.disabled = true;
      button.classList.add("busy");
      try {
        await handler(new FormData(form));
      } catch (error) {
        showErrors(form, error);
      } finally {
        button.disabled = false;
        button.classList.remove("busy");
      }
    });
  }

  function bindBack(step) {
    screen.querySelector("[data-back]")?.addEventListener("click", () => go(STEPS[STEPS.indexOf(step) - 1]));
  }

  async function load() {
    state = await api("GET", "");
    return state;
  }

  async function start() {
    const code = new URLSearchParams(location.search).get("code");
    await load();
    if (state.installed) return show("installed");
    if (state.in_progress) {
      show("in-progress");
      screen.querySelector("[data-reload]").addEventListener("click", () => location.reload());
      return;
    }
    if (!state.unlocked && code) {
      try {
        await api("POST", "/unlock", { code });
        history.replaceState(null, "", location.pathname);
        await load();
      } catch {
        // The form below shows the error when the owner tries again.
      }
    }
    if (!state.unlocked) return unlockScreen();
    go("hotel");
  }

  function unlockScreen() {
    show("unlock");
    onSubmit(screen.querySelector("form"), async (data) => {
      await api("POST", "/unlock", { code: data.get("code").trim() });
      await load();
      go("hotel");
    });
  }

  function go(step) {
    ({ hotel, theme, owner, players, done })[step]();
  }

  function hotel() {
    show("hotel", "hotel");
    const form = screen.querySelector("form");
    form.hotel_name.value = state.settings.hotel_name;
    form.querySelector(`[value="${state.settings.cms_color_mode === "light" ? "light" : "dark"}"]`).checked = true;
    onSubmit(form, async (data) => {
      const settings = { hotel_name: data.get("hotel_name").trim(), cms_color_mode: data.get("cms_color_mode") };
      await api("PUT", "/settings", settings);
      Object.assign(state.settings, settings);
      go("theme");
    });
  }

  function theme() {
    show("theme", "theme");
    const list = screen.querySelector(".themes");
    const confirm = screen.querySelector("[data-confirm-theme]");
    let selected = null;

    for (const key of state.theme.options) {
      const card = document.createElement("button");
      card.type = "button";
      card.className = "theme";
      card.setAttribute("role", "radio");
      card.setAttribute("aria-checked", "false");
      card.dataset.theme = key;
      card.innerHTML = `<img src="/install/themes/${key}.webp" alt="" loading="lazy"><span class="theme-name"></span><span class="theme-text"></span>`;
      card.querySelector(".theme-name").textContent = THEMES[key]?.name || key;
      card.querySelector(".theme-text").textContent = THEMES[key]?.text || "";
      if (key === state.theme.current) card.classList.add("active");
      card.addEventListener("click", () => {
        selected = key;
        list.querySelectorAll(".theme").forEach((item) => {
          const on = item === card;
          item.classList.toggle("selected", on);
          item.setAttribute("aria-checked", String(on));
        });
        confirm.disabled = false;
        confirm.textContent = `Use ${THEMES[key]?.name || key}`;
      });
      list.append(card);
    }

    bindBack("theme");
    const chosen = state.theme.build.theme;
    if (chosen && state.theme.build.state !== "idle") {
      list.querySelector(`[data-theme="${chosen}"]`)?.click();
      showBuild(state.theme.build);
      nextButton(confirm);
    }

    confirm.addEventListener("click", async () => {
      if (confirm.dataset.next) return go("owner");
      confirm.disabled = true;
      confirm.classList.add("busy");
      try {
        const build = await api("PUT", "/theme", { theme: selected });
        state.theme.current = selected;
        state.theme.build = build;
        showBuild(build);
        nextButton(confirm);
      } catch (error) {
        showBuildError(error.message);
      } finally {
        confirm.disabled = false;
        confirm.classList.remove("busy");
      }
    });
  }

  function nextButton(button) {
    button.dataset.next = "1";
    button.textContent = "Continue";
    button.disabled = false;
    screen.querySelectorAll(".theme").forEach((card) =>
      card.addEventListener("click", () => {
        delete button.dataset.next;
      }),
    );
  }

  function showBuildError(message) {
    const panel = screen.querySelector(".build");
    panel.hidden = false;
    panel.className = "build failed";
    panel.textContent = message;
  }

  function showBuild(build) {
    const panel = screen.querySelector(".build");
    if (!panel || !build || build.state === "idle") return;
    const name = THEMES[build.theme]?.name || build.theme;
    panel.hidden = false;
    panel.className = `build ${build.state}`;
    panel.replaceChildren();

    const title = document.createElement("p");
    title.className = "build-title";
    panel.append(title);

    if (build.state === "building" && finished) {
      title.textContent = `Your site is still building with the ${name} theme. It shows the new theme in a few minutes.`;
    } else if (build.state === "building") {
      title.textContent = `Building your site with the ${name} theme. This takes a few minutes, and you can continue meanwhile.`;
      clearInterval(buildTimer);
      buildTimer = setInterval(async () => {
        try {
          const next = await api("GET", "/theme");
          state.theme.build = next;
          if (next.state !== "building") showBuild(next);
        } catch {
          clearInterval(buildTimer);
        }
      }, 3000);
    } else if (build.state === "succeeded") {
      clearInterval(buildTimer);
      title.textContent = `Your site now uses the ${name} theme.`;
    } else if (build.state === "failed") {
      clearInterval(buildTimer);
      title.textContent = `The ${name} build failed. Fix the problem below, then choose the theme again.`;
      const output = document.createElement("pre");
      output.textContent = build.output;
      panel.append(output);
    } else if (build.state === "manual") {
      title.textContent = `The ${name} theme is saved. To use it, run these commands in your Nuxt folder on the server, then restart the Nuxt service:`;
      const commands = document.createElement("pre");
      commands.textContent = `ATOM_THEME=${build.theme} npm run build`;
      const tip = document.createElement("p");
      tip.className = "hint";
      tip.textContent = "Tip: set THEME_BUILD_COMMAND in the atom-rust .env file, and the installer runs the build for you next time.";
      panel.append(commands, tip);
    }
  }

  function owner() {
    const account = state.owner;
    if (account && !account.claimable) {
      show("owner-exists", "owner");
      screen.querySelector("[data-owner]").textContent = account.username;
      screen.querySelector("[data-next]").addEventListener("click", () => go("players"));
      bindBack("owner");
      return;
    }

    show("owner-claim", "owner");
    bindBack("owner");
    onSubmit(screen.querySelector("form"), async (data) => {
      const form = Object.fromEntries(data);
      if (form.password !== form.password_confirmation) {
        throw Object.assign(new Error(""), { errors: { password: ["The two passwords are not the same."] } });
      }
      await api("PUT", "/owner", form);
      state.owner = { username: form.username, claimable: false, claimed: true };
      go("players");
    });
  }

  function players() {
    show("players", "players");
    const form = screen.querySelector("form");
    form.registration_open.checked = state.settings.disable_registration !== "1";
    for (const key of ["start_credits", "start_duckets", "start_diamonds", "max_accounts_per_ip"]) {
      form[key].value = state.settings[key] || "0";
    }
    bindBack("players");
    onSubmit(form, async (data) => {
      const settings = {
        disable_registration: data.get("registration_open") ? "0" : "1",
        start_credits: Number(data.get("start_credits")),
        start_duckets: Number(data.get("start_duckets")),
        start_diamonds: Number(data.get("start_diamonds")),
        max_accounts_per_ip: Number(data.get("max_accounts_per_ip")),
      };
      await api("PUT", "/settings", settings);
      await api("POST", "/complete");
      go("done");
    });
  }

  function done() {
    const build = state.theme.build;
    finished = true;
    show("done", "done");
    screen.querySelector("[data-hotel-link]").href = state.hotel_url || "/";
    showBuild(build);
  }

  start().catch((error) => {
    screen.innerHTML = '<h1>Something went wrong</h1><p class="lead"></p>';
    screen.querySelector(".lead").textContent = `${error.message} Reload the page to try again.`;
  });
})();
