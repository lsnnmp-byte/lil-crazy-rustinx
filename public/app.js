const state = {
  user: null,
  authenticated: false,
  authMode: "login",
  posts: [],
  people: [],
  projects: [],
  view: "home",
  query: "",
  commentsOpen: new Set(),
  feedSort: "newest",
  activeProject: null,
  editingProjectId: null,
};
localStorage.removeItem("gather-visitor-id");
localStorage.removeItem("gather-visitor-name");

const $ = (selector, root = document) => root.querySelector(selector);
const $$ = (selector, root = document) => [...root.querySelectorAll(selector)];
const escapeHtml = (value) => String(value).replace(/[&<>"']/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[char]);
const initials = (name) => String(name || "?").trim().split(/\s+/).slice(0, 2).map((part) => part[0] || "").join("").toUpperCase();
const avatarColors = ["#ead8ce|#774c42", "#dce6d8|#4e6953", "#e7dfc9|#776643", "#d8e3e7|#4e6770", "#e6ddeb|#725a79"];

function avatar(name, className = "", avatarUrl = null) {
  const hash = [...String(name || "")].reduce((sum, char) => sum + char.charCodeAt(0), 0);
  const [background, color] = avatarColors[hash % avatarColors.length].split("|");
  return `<span class="avatar ${className}" style="background:${background};color:${color}"><span class="avatar-initials">${escapeHtml(initials(name))}</span>${avatarUrl ? `<img class="avatar-image" src="${escapeHtml(avatarUrl)}" alt="" aria-hidden="true">` : ""}</span>`;
}

function setAvatarContent(element, name, avatarUrl) {
  const hash = [...String(name || "")].reduce((sum, char) => sum + char.charCodeAt(0), 0);
  const [background, color] = avatarColors[hash % avatarColors.length].split("|");
  element.style.background = background;
  element.style.color = color;
  element.replaceChildren();
  const fallback = document.createElement("span");
  fallback.className = "avatar-initials";
  fallback.textContent = initials(name);
  element.append(fallback);
  if (avatarUrl) {
    const image = document.createElement("img");
    image.className = "avatar-image";
    image.src = avatarUrl;
    image.alt = "";
    image.setAttribute("aria-hidden", "true");
    image.addEventListener("error", () => image.remove(), { once: true });
    element.append(image);
  }
}

function timeAgo(value) {
  const minutes = Math.max(0, Math.floor((Date.now() - Date.parse(value)) / 60000));
  if (minutes < 1) return "just now";
  if (minutes < 60) return `${minutes}m ago`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours}h ago`;
  const days = Math.floor(hours / 24);
  return days < 7 ? `${days}d ago` : new Date(value).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function toast(message) {
  const node = $("#toast");
  node.textContent = message;
  node.classList.add("show");
  clearTimeout(toast.timer);
  toast.timer = setTimeout(() => node.classList.remove("show"), 2600);
}

async function api(url, options = {}) {
  const headers = { "content-type": "application/json", ...(options.headers || {}) };
  const response = await fetch(url, { ...options, headers });
  const body = await response.json();
  if (!response.ok) {
    const error = new Error(body.error || "Something went wrong. Please try again.");
    error.status = response.status;
    throw error;
  }
  return body;
}

function updateProfile() {
  const name = state.user?.name || "Sign in";
  $("#nav-name").textContent = name;
  setAvatarContent($("#nav-avatar"), name, state.user?.avatarUrl);
  setAvatarContent($("#composer-avatar"), name, state.user?.avatarUrl);
  setAvatarContent($("#mobile-profile"), name, state.user?.avatarUrl);
  $("#post-input").placeholder = state.authenticated
    ? `What’s on your mind, ${name.split(" ")[0]}?`
    : "Log in to share a post";
  $("#post-input").readOnly = !state.authenticated;
}

function updateAccountControls() {
  $("#account-status").textContent = state.authenticated
    ? `Signed in as @${state.user.username}.`
    : "Log in or create an account to post, follow, or upload.";
  $("#auth-open").classList.toggle("hidden", state.authenticated);
  $("#logout-button").classList.toggle("hidden", !state.authenticated);
}

function setAuthMode(mode) {
  state.authMode = mode;
  const registering = mode === "register";
  $("#auth-heading").textContent = registering ? "Create your account." : "Log in.";
  $("#auth-description").textContent = registering
    ? "Choose a username and password to save your account."
    : "Sign in with your username and password.";
  $("#auth-submit").textContent = registering ? "Create account" : "Log in";
  $("#auth-password").autocomplete = registering ? "new-password" : "current-password";
  $("#auth-remember-row").classList.toggle("hidden", registering);
  $("#auth-switch-copy").textContent = registering ? "Already have an account?" : "New here?";
  $("#auth-mode-toggle").textContent = registering ? "Log in instead" : "Create an account";
}

function postCard(post) {
  const comments = post.comments.map((comment) => `<div class="comment"><strong>${escapeHtml(comment.author.name)}</strong> ${escapeHtml(comment.text)}</div>`).join("");
  return `<article class="post-card card" data-post-id="${escapeHtml(post.id)}">
    <div class="post-head">${avatar(post.author.name, "post-avatar", post.author.avatarUrl)}<div class="post-byline"><div class="post-name">${escapeHtml(post.author.name)}</div><div class="post-username">@${escapeHtml(post.author.username)}</div></div><span class="post-time">${escapeHtml(timeAgo(post.createdAt))}</span></div>
    <p class="post-copy">${escapeHtml(post.text)}</p>
    ${post.project ? `<div class="post-project-card"><span class="eyebrow">SCRATCH PROJECT</span><strong>${escapeHtml(post.project.title)}</strong><p>${escapeHtml(post.project.description || "A little creation, ready to play.")}</p><button class="primary-button" data-project-preview="${escapeHtml(post.project.id)}">Play &amp; see code <span>↗</span></button></div>` : ""}
    <div class="post-actions"><button class="action-button like-button ${post.liked ? "liked" : ""}" data-action="like"><span>${post.liked ? "♥" : "♡"}</span><span class="like-count">${post.likeCount}</span></button><button class="action-button comment-toggle" data-action="comment"><span>▢</span><span>${post.comments.length} ${post.comments.length === 1 ? "reply" : "replies"}</span></button><button class="action-button" data-action="cheer"><span>✳</span><span>Send a little love</span></button></div>
    <div class="comment-list">${comments}</div>
    <form class="comment-form ${state.commentsOpen.has(post.id) ? "open" : ""}"><input name="text" maxlength="280" placeholder="Leave a kind thought…" aria-label="Write a reply"><button type="submit">Reply</button></form>
  </article>`;
}

function renderPosts() {
  const list = state.feedSort === "popular" ? [...state.posts].sort((a, b) => b.likeCount - a.likeCount) : state.posts;
  const html = list.length ? list.map(postCard).join("") : `<div class="empty-state">${state.query ? "No little notes found. Try another search." : "It’s quiet here for now. Share the first little something."}</div>`;
  $("#feed-list").innerHTML = html;
  $("#explore-list").innerHTML = html;
}

function followButton(person, following) {
  return `<button class="follow-button ${following ? "following" : ""}" data-follow="${escapeHtml(person.id)}">${following ? "Following" : "Follow +"}</button>`;
}

function renderPeople() {
  const suggestions = state.people.slice(0, 3);
  $("#suggested-people").innerHTML = suggestions.map((person) => `<div class="suggestion">${avatar(person.name, "", person.avatarUrl)}<div class="suggestion-info"><div class="suggestion-name">${escapeHtml(person.name)}</div><div class="suggestion-handle">@${escapeHtml(person.username)}</div></div>${followButton(person, person.following)}</div>`).join("");
  $("#people-list").innerHTML = state.people.length ? state.people.map((person) => `<article class="person-card">${avatar(person.name, "", person.avatarUrl)}<h3>${escapeHtml(person.name)}</h3><div class="person-handle">@${escapeHtml(person.username)}</div><p>${escapeHtml(person.bio)}</p>${followButton(person, person.following)}</article>`).join("") : `<div class="empty-state">You’ve found everyone. The best kind of small town.</div>`;
}

function renderProjects() {
  const list = $("#project-list");
  if (!state.projects.length) {
    list.innerHTML = `<div class="empty-state project-empty"><span>▣</span><strong>No projects shared yet.</strong><span>Upload an .sb3 to get the studio started.</span></div>`;
  } else {
    list.innerHTML = state.projects.map(projectCard).join("");
  }

  renderFeaturedProjects("home-featured-section", "home-featured-projects");
  renderFeaturedProjects("explore-featured-section", "explore-featured-projects");
  const ownProjects = state.projects.filter((project) => project.author?.id === state.user?.id);
  const select = $("#post-project-select");
  select.innerHTML = `<option value="">${state.authenticated ? "Attach a project (optional)" : "Sign in to attach a project"}</option>${ownProjects.map((project) => `<option value="${escapeHtml(project.id)}">${escapeHtml(project.title)}</option>`).join("")}`;
  select.disabled = !state.authenticated || !ownProjects.length;
}

function projectCard(project) {
  const canEdit = state.authenticated && project.author?.id === state.user.id;
  return `<article class="project-card">
    <button class="project-cover" data-project-preview="${escapeHtml(project.id)}" aria-label="Play ${escapeHtml(project.title)}"><span class="project-cover-mark">▣</span><span class="project-cover-label">SCRATCH 3 PROJECT</span><span class="project-cover-play">▶</span></button>
    <div class="project-card-body"><div class="project-card-title-row"><div class="project-card-title">${escapeHtml(project.title)}</div>${project.featured ? `<span class="featured-badge">FEATURED</span>` : ""}</div><div class="project-author">by ${escapeHtml(project.author?.name || "A Scratch maker")} · ${escapeHtml(timeAgo(project.createdAt))}</div><p>${escapeHtml(project.description || "A little creation, ready to play.")}</p>
    <div class="project-card-actions"><button class="primary-button" data-project-preview="${escapeHtml(project.id)}">Play & see code <span>↗</span></button>${canEdit ? `<button class="project-edit-button" data-project-edit="${escapeHtml(project.id)}">Edit</button><button class="delete-project-button" data-project-delete="${escapeHtml(project.id)}">Delete</button>` : ""}<a class="project-download-link" href="/api/projects/${encodeURIComponent(project.id)}/download">Download ↓</a></div></div>
  </article>`;
}

function renderFeaturedProjects(sectionId, listId) {
  const featured = state.projects.filter((project) => project.featured).slice(0, 4);
  const section = $(`#${sectionId}`);
  section.classList.toggle("hidden", !featured.length);
  $(`#${listId}`).innerHTML = featured.map(projectCard).join("");
}

async function refresh() {
  const query = state.query ? `?q=${encodeURIComponent(state.query)}` : "";
  const [feed, people, projects] = await Promise.all([api(`/api/feed${query}`), api("/api/people"), api("/api/projects")]);
  state.posts = feed.posts;
  state.people = people.people;
  state.projects = projects.projects;
  renderPosts();
  renderPeople();
  renderProjects();
}

function setView(view) {
  state.view = view;
  $$(".nav-link[data-view]").forEach((button) => button.classList.toggle("active", button.dataset.view === view));
  $$(".view-panel").forEach((panel) => panel.classList.toggle("hidden", panel.id !== `${view}-view`));
  const titles = {
    home: state.user
      ? ["YOUR LITTLE CORNER", `Good morning, ${state.user.name.split(" ")[0]} ☀`]
      : ["SCRATCH COMMUNITY", "Scratch community"],
    explore: ["A WORLD OF LITTLE THINGS", "A little inspiration"],
    people: ["GOOD COMPANY", "Your kind of people"],
    projects: ["COMMUNITY PROJECTS", "Browse Projects"],
  };
  $("#eyebrow").textContent = titles[view][0];
  $("#page-title").textContent = titles[view][1];
  $("#search-input").placeholder = view === "people" ? "Find a kindred spirit" : "Find your people";
}

function openProject(project) {
  if (!project?.fileUrl) return toast("This project file is not available.");
  state.activeProject = project;
  const projectUrl = new URL(project.fileUrl, window.location.href).href;
  const viewerUrl = new URL("https://turbowarp.org/embed");
  viewerUrl.searchParams.set("project_url", projectUrl);
  viewerUrl.searchParams.set("project_title", project.title);
  const editorUrl = new URL("https://turbowarp.org/editor");
  editorUrl.searchParams.set("project_url", projectUrl);
  editorUrl.searchParams.set("project_title", project.title);
  $("#project-dialog-title").textContent = project.title;
  $("#project-dialog-description").textContent = project.description || "A little creation, ready to play.";
  $("#project-player").src = viewerUrl.href;
  $("#project-download").href = `/api/projects/${encodeURIComponent(project.id)}/download`;
  $("#project-editor").href = editorUrl.href;
  $("#project-dialog").showModal();
  history.replaceState(null, "", `/?project=${encodeURIComponent(project.id)}`);
}

function updateDisplayName() {
  if (!state.authenticated) return openAuthDialog();
  $("#profile-name").value = state.user.name;
  setAvatarContent($("#profile-avatar-preview"), state.user.name, state.user.avatarUrl);
  $("#profile-error").textContent = "";
  $("#avatar-error").textContent = "";
  $("#profile-dialog").showModal();
  $("#profile-name").focus();
}

function openAuthDialog() {
  if ($("#profile-dialog").open) $("#profile-dialog").close();
  $("#auth-error").textContent = "";
  $("#auth-form").reset();
  setAuthMode("login");
  const savedUsername = localStorage.getItem("retroos_remembered_username");
  if (savedUsername) $("#auth-username").value = savedUsername;
  $("#auth-dialog").showModal();
  $("#auth-username").focus();
}

async function logout() {
  try {
    await api("/api/auth/logout", { method: "POST" });
    state.user = null;
    state.authenticated = false;
    updateProfile();
    updateAccountControls();
    setView(state.view);
    await refresh();
    $("#profile-dialog").close();
    toast("You’re signed out.");
  } catch (error) {
    toast(error.message);
  }
}

document.addEventListener("click", async (event) => {
  const nav = event.target.closest("[data-view]");
  if (nav) { setView(nav.dataset.view); return; }
  if (event.target.closest("#profile-nav, #mobile-profile")) {
    return state.authenticated ? updateDisplayName() : openAuthDialog();
  }
  if (event.target.closest("#auth-open")) return openAuthDialog();
  if (event.target.closest("#auth-mode-toggle")) {
    $("#auth-error").textContent = "";
    $("#auth-form").reset();
    setAuthMode(state.authMode === "login" ? "register" : "login");
    return;
  }
  if (event.target.closest("#logout-button")) return logout();

  const follow = event.target.closest("[data-follow]");
  if (follow) {
    if (!state.authenticated) return openAuthDialog();
    try { await api(`/api/people/${follow.dataset.follow}/follow`, { method: "POST" }); await refresh(); }
    catch (error) { toast(error.message); }
    return;
  }

  const projectButton = event.target.closest("[data-project-preview]");
  if (projectButton) {
    const project = state.projects.find((item) => item.id === projectButton.dataset.projectPreview)
      || state.posts.find((post) => post.project?.id === projectButton.dataset.projectPreview)?.project;
    if (project) openProject(project);
    return;
  }

  const projectEditButton = event.target.closest("[data-project-edit]");
  if (projectEditButton) {
    const project = state.projects.find((item) => item.id === projectEditButton.dataset.projectEdit);
    if (!project || project.author?.id !== state.user?.id) return;
    state.editingProjectId = project.id;
    $("#edit-project-title").value = project.title;
    $("#edit-project-description").value = project.description || "";
    $("#edit-project-featured").checked = project.featured;
    $("#project-edit-error").textContent = "";
    $("#project-edit-dialog").showModal();
    return;
  }

  const projectDeleteButton = event.target.closest("[data-project-delete]");
  if (projectDeleteButton) {
    const project = state.projects.find((item) => item.id === projectDeleteButton.dataset.projectDelete);
    if (!project || project.author?.id !== state.user?.id) return;
    if (!window.confirm(`Delete “${project.title}”? This cannot be undone.`)) return;
    projectDeleteButton.disabled = true;
    try {
      await api(`/api/projects/${encodeURIComponent(project.id)}`, { method: "DELETE" });
      if (state.activeProject?.id === project.id) $("#project-dialog").close();
      await refresh();
      toast("Project deleted.");
    } catch (error) {
      toast(error.message);
      projectDeleteButton.disabled = false;
    }
    return;
  }

  const closeDialog = event.target.closest("[data-close-dialog]");
  if (closeDialog) {
    $(`#${closeDialog.dataset.closeDialog}`).close();
    return;
  }

  const action = event.target.closest("[data-action]");
  if (!action) return;
  if (!state.authenticated && ["like", "comment"].includes(action.dataset.action)) return openAuthDialog();
  const card = action.closest("[data-post-id]");
  if (action.dataset.action === "like") {
    try { await api(`/api/posts/${card.dataset.postId}/like`, { method: "POST" }); await refresh(); }
    catch (error) { toast(error.message); }
  } else if (action.dataset.action === "comment") {
    state.commentsOpen.add(card.dataset.postId);
    card.querySelector(".comment-form").classList.toggle("open");
    card.querySelector(".comment-form input").focus();
  } else if (action.dataset.action === "cheer") {
    toast("A little love sent their way ✳");
  }
});

document.addEventListener("submit", async (event) => {
  if (event.target.id === "auth-form") {
    event.preventDefault();
    const mode = state.authMode;
    const submit = $("#auth-submit");
    $("#auth-error").textContent = "";
    submit.disabled = true;
    submit.textContent = mode === "register" ? "Creating account…" : "Logging in…";
    try {
      const remember = mode === "login" && $("#auth-remember").checked;
      const result = await api(`/api/auth/${mode}`, {
        method: "POST",
        body: JSON.stringify({
          username: $("#auth-username").value,
          password: $("#auth-password").value,
          remember,
        }),
      });
      if (remember) {
        localStorage.setItem("retroos_remembered_username", $("#auth-username").value);
        if (window.PasswordCredential && navigator.credentials?.store) {
          navigator.credentials.store(new PasswordCredential({
            id: $("#auth-username").value,
            password: $("#auth-password").value,
          })).catch(() => {});
        }
      } else {
        localStorage.removeItem("retroos_remembered_username");
      }
      state.user = result.user;
      state.authenticated = true;
      updateProfile();
      updateAccountControls();
      setView(state.view);
      $("#auth-dialog").close();
      toast(mode === "register" ? "Your account is ready." : "You’re logged in.");
      refresh().catch((error) => toast(`You’re signed in, but the feed could not refresh: ${error.message}`));
    } catch (error) {
      $("#auth-error").textContent = error.message;
    } finally {
      submit.disabled = false;
      submit.textContent = state.authMode === "register" ? "Create account" : "Log in";
    }
    return;
  }

  if (event.target.id === "profile-form") {
    event.preventDefault();
    const name = $("#profile-name").value.trim();
    const errorNode = $("#profile-error");
    const submit = $("#profile-save");
    errorNode.textContent = "";
    submit.disabled = true;
    submit.textContent = "Saving…";
    try {
      const result = await api("/api/me", { method: "PATCH", body: JSON.stringify({ name }) });
      state.user = result.user;
      updateProfile();
      await refresh();
      $("#profile-dialog").close();
      toast(`You’re here as ${state.user.name}`);
    } catch (error) {
      errorNode.textContent = error.message;
    } finally {
      submit.disabled = false;
      submit.textContent = "Save name";
    }
    return;
  }

  if (event.target.id === "avatar-form") {
    event.preventDefault();
    const file = $("#profile-avatar-file").files[0];
    if (!file) return;
    const submit = $("#avatar-save");
    $("#avatar-error").textContent = "";
    submit.disabled = true;
    submit.textContent = "Uploading…";
    try {
      const result = await api("/api/me/avatar", {
        method: "POST",
        body: file,
        headers: { "content-type": file.type || "application/octet-stream" },
      });
      state.user = result.user;
      updateProfile();
      setAvatarContent($("#profile-avatar-preview"), state.user.name, state.user.avatarUrl);
      event.target.reset();
      toast("Profile picture updated.");
      refresh().catch((error) => toast(`Your picture was saved, but the page could not refresh: ${error.message}`));
    } catch (error) {
      $("#avatar-error").textContent = error.message;
    } finally {
      submit.disabled = false;
      submit.textContent = "Save picture";
    }
    return;
  }

  if (event.target.id === "project-edit-form") {
    event.preventDefault();
    const submit = $("#project-edit-save");
    $("#project-edit-error").textContent = "";
    submit.disabled = true;
    submit.textContent = "Saving…";
    try {
      await api(`/api/projects/${encodeURIComponent(state.editingProjectId)}`, {
        method: "PATCH",
        body: JSON.stringify({
          title: $("#edit-project-title").value.trim(),
          description: $("#edit-project-description").value.trim(),
          featured: $("#edit-project-featured").checked,
        }),
      });
      $("#project-edit-dialog").close();
      await refresh();
      toast("Project details updated.");
    } catch (error) {
      $("#project-edit-error").textContent = error.message;
    } finally {
      submit.disabled = false;
      submit.textContent = "Save changes";
    }
    return;
  }

  if (event.target.matches(".comment-form")) {
    event.preventDefault();
    if (!state.authenticated) return openAuthDialog();
    const card = event.target.closest("[data-post-id]");
    const input = event.target.elements.text;
    try {
      await api(`/api/posts/${card.dataset.postId}/comments`, { method: "POST", body: JSON.stringify({ text: input.value }) });
      state.commentsOpen.delete(card.dataset.postId);
      await refresh();
    } catch (error) { toast(error.message); }
  }

  if (event.target.id === "upload-project-form") {
    event.preventDefault();
    if (!state.authenticated) {
      $("#upload-dialog").close();
      return openAuthDialog();
    }
    const file = $("#project-file").files[0];
    const errorNode = $("#upload-error");
    const submit = $("#upload-submit");
    errorNode.textContent = "";
    if (!file || !file.name.toLowerCase().endsWith(".sb3")) {
      errorNode.textContent = "Choose a Scratch 3 project file ending in .sb3.";
      return;
    }
    if (file.size > 4 * 1024 * 1024) {
      errorNode.textContent = "This project is over the 4 MB upload limit.";
      return;
    }
    submit.disabled = true;
    submit.textContent = "Uploading…";
    try {
      const response = await fetch("/api/projects", {
        method: "POST",
        headers: {
          "content-type": "application/x.scratch.sb3",
          "x-project-title": encodeURIComponent($("#project-title-input").value.trim()),
          "x-project-description": encodeURIComponent($("#project-description-input").value.trim()),
        },
        body: file,
      });
      const result = await response.json();
      if (!response.ok) throw new Error(result.error || "Could not upload this project.");
      $("#upload-dialog").close();
      event.target.reset();
      await refresh();
      setView("projects");
      openProject(state.projects.find((project) => project.id === result.project.id));
      toast("Your project is in the studio ✨");
    } catch (error) {
      errorNode.textContent = error.message;
    } finally {
      submit.disabled = false;
      submit.innerHTML = 'Upload project <span>↑</span>';
    }
  }
});

$("#post-button").addEventListener("click", async () => {
  if (!state.authenticated) return openAuthDialog();
  try {
    await api("/api/posts", {
      method: "POST",
      body: JSON.stringify({ text: $("#post-input").value, projectId: $("#post-project-select").value || null }),
    });
    $("#post-input").value = "";
    $("#post-project-select").value = "";
    $("#char-count").textContent = "0 / 500";
    await refresh();
    toast("Your little something is out in the world ✨");
  } catch (error) { toast(error.message); }
});

$("#post-input").addEventListener("input", (event) => { $("#char-count").textContent = `${event.target.value.length} / 500`; });
$("#search-input").addEventListener("input", (event) => {
  clearTimeout($("#search-input").searchTimer);
  $("#search-input").searchTimer = setTimeout(() => {
    state.query = event.target.value.trim();
    refresh().catch((error) => toast(error.message));
  }, 180);
});
$("#feed-sort").addEventListener("click", () => {
  state.feedSort = state.feedSort === "newest" ? "popular" : "newest";
  $("#feed-sort").innerHTML = `${state.feedSort === "newest" ? "For you" : "Most loved"} <span>⌄</span>`;
  renderPosts();
});
$("#project-file").addEventListener("change", (event) => {
  const file = event.target.files[0];
  if (file && !$("#project-title-input").value) $("#project-title-input").value = file.name.replace(/\.sb3$/i, "").slice(0, 80);
});
$("#upload-open").addEventListener("click", () => {
  if (!state.authenticated) return openAuthDialog();
  $("#upload-error").textContent = "";
  $("#upload-dialog").showModal();
});
$("#project-share").addEventListener("click", async () => {
  if (!state.activeProject) return;
  const link = `${location.origin}/?project=${encodeURIComponent(state.activeProject.id)}`;
  try {
    await navigator.clipboard.writeText(link);
    toast("Share link copied ✨");
  } catch {
    toast("Copy the project link from your browser address bar.");
  }
});
$("#project-dialog").addEventListener("close", () => {
  $("#project-player").src = "about:blank";
  state.activeProject = null;
  if (new URLSearchParams(location.search).has("project")) history.replaceState(null, "", "/");
});
$("#date-stamp").textContent = new Date().toLocaleDateString(undefined, { weekday: "long", month: "long", day: "numeric" });

async function start() {
  try {
    try {
      const response = await api("/api/me");
      state.user = response.user;
      state.authenticated = true;
    } catch (error) {
      if (error.status !== 401) throw error;
      state.user = null;
      state.authenticated = false;
    }
    updateProfile();
    updateAccountControls();
    updateAccountControls();
    setView("home");
    await refresh();
    const projectId = new URLSearchParams(location.search).get("project");
    const sharedProject = state.projects.find((project) => project.id === projectId);
    if (sharedProject) openProject(sharedProject);
  } catch (error) {
    $("#feed-list").innerHTML = `<div class="empty-state">${escapeHtml(error.message)} Make sure the app server is running.</div>`;
  }
}

start();
