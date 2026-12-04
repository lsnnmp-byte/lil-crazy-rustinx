const http = require("node:http");
const fs = require("node:fs");
const path = require("node:path");
const crypto = require("node:crypto");
const community = require("./lib/community");
const { handleAuthRequest } = require("./lib/auth-routes");
const { isScratchProject } = require("./lib/sb3");
const { detectAvatarType } = require("./lib/avatar-image");

const PORT = Number(process.env.PORT || 4173);
const HOST = process.env.HOST || "127.0.0.1";
const MAX_PROJECT_SIZE = 4 * 1024 * 1024;
const MAX_AVATAR_SIZE = 2 * 1024 * 1024;

function log(event, fields = {}) {
  console.log(JSON.stringify({ timestamp: new Date().toISOString(), event, ...fields }));
}

function sendJson(res, status, value) {
  res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
  res.end(JSON.stringify(value));
}

function fail(message, status = 400) {
  return Object.assign(new Error(message), { status });
}

function readBody(req, limit) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let size = 0;
    let tooLarge = false;
    req.on("data", (chunk) => {
      size += chunk.length;
      if (size > limit) {
        tooLarge = true;
        return;
      }
      if (!tooLarge) chunks.push(chunk);
    });
    req.on("end", () => {
      if (tooLarge) {
        const message = limit === MAX_PROJECT_SIZE
          ? "Project files must be 4 MB or smaller."
          : limit === MAX_AVATAR_SIZE
            ? "Profile pictures must be 2 MB or smaller."
            : "Request body is too large.";
        return reject(fail(message, 413));
      }
      resolve(Buffer.concat(chunks));
    });
    req.on("error", reject);
  });
}

async function readJson(req) {
  try {
    return JSON.parse((await readBody(req, 32_000)).toString("utf8") || "{}");
  } catch (error) {
    if (error.status) throw error;
    throw fail("Request body must be valid JSON.");
  }
}

function projectHeader(req, name, limit) {
  try {
    return decodeURIComponent(String(req.headers[name] || "")).trim().slice(0, limit);
  } catch {
    throw fail("Project details contain invalid characters.");
  }
}

async function loadProjectFile(project) {
  const file = await community.getProjectFile(project.id);
  if (file) return file;
  if (project.blobPath && fs.existsSync(project.blobPath)) return fs.readFileSync(project.blobPath);
  return null;
}

async function route(req, res) {
  const url = new URL(req.url, `http://${req.headers.host || "localhost"}`);
  const { pathname } = url;
  if (req.method === "GET" && !pathname.startsWith("/api/")) {
    const file = pathname === "/" ? "index.html" : path.basename(pathname);
    const filePath = path.join(__dirname, "public", file);
    const types = { ".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".svg": "image/svg+xml" };
    try {
      const contents = fs.readFileSync(filePath);
      res.writeHead(200, { "content-type": types[path.extname(filePath)] || "application/octet-stream", "cache-control": "no-cache" });
      return res.end(contents);
    } catch (error) {
      if (error.code === "ENOENT") return sendJson(res, 404, { error: "Not found." });
      throw error;
    }
  }
  if (!pathname.startsWith("/api/")) throw fail("Not found.", 404);
  if (await handleAuthRequest(req, res, pathname)) return;
  const user = await community.getAuthenticatedUser(req);
  if (req.method === "GET" && pathname === "/api/me") {
    if (!user) throw fail("Log in or create an account to continue.", 401);
    return sendJson(res, 200, { user, authenticated: true });
  }
  if (req.method === "PATCH" && pathname === "/api/me") {
    if (!user) throw fail("Log in or create an account to continue.", 401);
    const body = await readJson(req);
    const name = typeof body.name === "string" ? body.name.trim() : "";
    if (name.length < 2 || name.length > 48) throw fail("Display names must be between 2 and 48 characters.");
    const updatedUser = await community.updateUserName(user.id, name);
    if (!updatedUser) throw fail("Account not found.", 404);
    return sendJson(res, 200, { user: updatedUser });
  }
  if (req.method === "POST" && pathname === "/api/me/avatar") {
    if (!user) throw fail("Log in or create an account to continue.", 401);
    const image = await readBody(req, MAX_AVATAR_SIZE);
    const type = detectAvatarType(image);
    if (!type) throw fail("Choose a PNG, JPEG, or WebP image.");
    const updatedUser = await community.updateUserAvatar(user.id, image, type);
    if (!updatedUser) throw fail("Account not found.", 404);
    return sendJson(res, 200, { user: updatedUser });
  }
  const avatarMatch = pathname.match(/^\/api\/users\/([0-9a-f-]{36})\/avatar$/i);
  if (req.method === "GET" && avatarMatch) {
    const image = await community.getUserAvatar(avatarMatch[1]);
    if (!image) throw fail("Profile picture not found.", 404);
    res.writeHead(200, {
      "content-type": image.type,
      "content-length": image.data.length,
      "cache-control": "public, max-age=31536000, immutable",
      "x-content-type-options": "nosniff",
    });
    return res.end(image.data);
  }
  if (req.method === "GET" && pathname === "/api/feed") {
    return sendJson(res, 200, { posts: await community.getFeed(user?.id || "", url.searchParams.get("q") || "") });
  }
  if (req.method === "GET" && pathname === "/api/people") return sendJson(res, 200, { people: await community.getPeople(user?.id || "") });
  if (req.method === "GET" && pathname === "/api/projects") return sendJson(res, 200, { projects: await community.listProjects() });

  const isProjectRead = req.method === "GET" && /^\/api\/projects\/[0-9a-f-]{36}(?:\/(?:file|download))?$/i.test(pathname);
  if (!user && !isProjectRead) throw fail("Log in or create an account to continue.", 401);
  const projectEdit = pathname.match(/^\/api\/projects\/([0-9a-f-]{36})$/i);
  if (req.method === "DELETE" && projectEdit) {
    const deleted = await community.deleteProject(projectEdit[1], user.id);
    if (!deleted) throw fail("Project not found.", 404);
    return sendJson(res, 200, { deleted: true });
  }
  if (req.method === "PATCH" && projectEdit) {
    const body = await readJson(req);
    const title = typeof body.title === "string" ? body.title.trim() : "";
    const description = typeof body.description === "string" ? body.description.trim() : "";
    if (!title || title.length > 80) throw fail("Project names must be between 1 and 80 characters.");
    if (description.length > 280) throw fail("Project descriptions must be 280 characters or fewer.");
    if (typeof body.featured !== "boolean") throw fail("Choose whether this project should be featured.");
    const project = await community.updateProject(projectEdit[1], user.id, title, description, body.featured);
    if (!project) throw fail("Project not found.", 404);
    return sendJson(res, 200, { project });
  }
  if (req.method === "POST" && pathname === "/api/posts") {
    const body = await readJson(req);
    const text = typeof body.text === "string" ? body.text.trim() : "";
    if (!text || text.length > 500) throw fail("Posts must be between 1 and 500 characters.");
    const projectId = body.projectId ?? null;
    if (projectId !== null && typeof projectId !== "string") throw fail("Choose a valid project to attach.");
    const post = await community.createPost(user.id, text, projectId);
    if (!post) throw fail("Choose one of your projects to attach.", 404);
    return sendJson(res, 201, { post });
  }

  const likeMatch = pathname.match(/^\/api\/posts\/([^/]+)\/like$/);
  if (req.method === "POST" && likeMatch) {
    const result = await community.toggleLike(likeMatch[1], user.id);
    if (!result) throw fail("Post not found.", 404);
    return sendJson(res, 200, result);
  }

  const commentMatch = pathname.match(/^\/api\/posts\/([^/]+)\/comments$/);
  if (req.method === "POST" && commentMatch) {
    const body = await readJson(req);
    const text = typeof body.text === "string" ? body.text.trim() : "";
    if (!text || text.length > 280) throw fail("Comments must be between 1 and 280 characters.");
    const comment = await community.addComment(commentMatch[1], user.id, text);
    if (!comment) throw fail("Post not found.", 404);
    return sendJson(res, 201, { comment });
  }

  const followMatch = pathname.match(/^\/api\/people\/([^/]+)\/follow$/);
  if (req.method === "POST" && followMatch) {
    const following = await community.toggleFollow(user.id, followMatch[1]);
    if (following === null) throw fail("Person not found.", 404);
    return sendJson(res, 200, { following });
  }

  if (req.method === "POST" && pathname === "/api/projects") {
    const title = projectHeader(req, "x-project-title", 80);
    const description = projectHeader(req, "x-project-description", 280);
    if (!title) throw fail("Give your project a name before uploading.");
    const file = await readBody(req, MAX_PROJECT_SIZE);
    if (!isScratchProject(file)) throw fail("Upload a valid Scratch 3 .sb3 project containing project.json and a stage.");
    const id = crypto.randomUUID();
    const project = await community.createProject({
      id,
      title,
      description,
      userId: user.id,
      createdAt: new Date().toISOString(),
      size: file.length,
      fileUrl: `/api/projects/${id}/file`,
      blobPath: "",
      fileData: file,
    });
    return sendJson(res, 201, { project });
  }

  const downloadMatch = pathname.match(/^\/api\/projects\/([0-9a-f-]{36})\/download$/i);
  if (req.method === "GET" && downloadMatch) {
    const project = await community.getProject(downloadMatch[1]);
    if (!project) throw fail("Project not found.", 404);
    const file = await loadProjectFile(project);
    if (!file) throw fail("Project file not found.", 404);
    const safeTitle = project.title.replace(/[^a-z0-9_-]/gi, "_");
    res.writeHead(200, {
      "content-type": "application/x.scratch.sb3",
      "content-length": file.length,
      "content-disposition": `attachment; filename="${safeTitle}.sb3"`,
    });
    return res.end(file);
  }

  const fileMatch = pathname.match(/^\/api\/projects\/([0-9a-f-]{36})\/file$/i);
  if (req.method === "GET" && fileMatch) {
    const project = await community.getProject(fileMatch[1]);
    if (!project) throw fail("Project not found.", 404);
    const file = await loadProjectFile(project);
    if (!file) throw fail("Project file not found.", 404);
    res.writeHead(200, {
      "content-type": "application/x.scratch.sb3",
      "content-length": file.length,
      "access-control-allow-origin": "*",
    });
    return res.end(file);
  }

  const projectMatch = pathname.match(/^\/api\/projects\/([0-9a-f-]{36})$/i);
  if (req.method === "GET" && projectMatch) {
    const project = await community.getProject(projectMatch[1]);
    if (!project) throw fail("Project not found.", 404);
    return sendJson(res, 200, { project });
  }

  throw fail("Not found.", 404);
}

const server = http.createServer((req, res) => {
  const requestId = crypto.randomUUID();
  const startedAt = performance.now();
  const pathname = new URL(req.url, `http://${req.headers.host || "localhost"}`).pathname;
  res.on("finish", () => log("request_complete", {
    requestId,
    method: req.method,
    path: pathname,
    status: res.statusCode,
    durationMs: Math.round((performance.now() - startedAt) * 100) / 100,
  }));
  route(req, res).catch((error) => {
    if (!res.headersSent) sendJson(res, error.status || 500, { error: error.status ? error.message : "Something went wrong on the server." });
    else res.destroy(error);
    if (!error.status) console.error(JSON.stringify({ timestamp: new Date().toISOString(), event: "request_error", requestId, method: req.method, path: pathname, error: error.message }));
  });
});

async function start() {
  await community.initDatabase();
  server.listen(PORT, HOST, () => log("server_started", {
    host: HOST,
    port: PORT,
    projectStorage: "libsql",
  }));
}

start().catch((error) => {
  console.error(JSON.stringify({ timestamp: new Date().toISOString(), event: "server_start_failed", error: error.message }));
  process.exitCode = 1;
});
