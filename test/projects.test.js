const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const { deflateRawSync } = require("node:zlib");
const { after, before, test } = require("node:test");
const { createClient } = require("@libsql/client");

const temporaryDirectory = fs.mkdtempSync(path.join(os.tmpdir(), "gather-projects-test-"));
let server;
let baseUrl;
let port;

async function startServer() {
  server = spawn(process.execPath, ["server.js"], {
    cwd: path.join(__dirname, ".."),
    env: {
      ...process.env,
      HOST: "127.0.0.1",
      PORT: String(port),
      TURSO_DATABASE_URL: "",
      TURSO_AUTH_TOKEN: "",
      DATABASE_URL: `file:${path.join(temporaryDirectory, "gather.db")}`,
      PROJECT_STORAGE_DIR: path.join(temporaryDirectory, "projects"),
    },
    stdio: "ignore",
  });
  for (let attempt = 0; attempt < 50; attempt += 1) {
    if (server.exitCode !== null) throw new Error(`Test server exited with code ${server.exitCode}`);
    try {
      const response = await fetch(`${baseUrl}/api/me`);
      if (response.ok || response.status === 401) return;
    } catch {}
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error("Test server did not start.");
}

async function stopServer() {
  if (server && server.exitCode === null) {
    server.kill("SIGTERM");
    await once(server, "exit");
  }
}

function crc32(buffer) {
  let crc = 0xffffffff;
  for (const byte of buffer) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
  }
  return (crc ^ 0xffffffff) >>> 0;
}

function makeProjectArchive(withStage = true) {
  const name = Buffer.from("project.json");
  const project = Buffer.from(JSON.stringify({ targets: [{ isStage: withStage, name: "Stage" }] }));
  const compressed = deflateRawSync(project);
  const checksum = crc32(project);
  const local = Buffer.alloc(30 + name.length);
  local.writeUInt32LE(0x04034b50, 0);
  local.writeUInt16LE(20, 4);
  local.writeUInt16LE(8, 8);
  local.writeUInt32LE(checksum, 14);
  local.writeUInt32LE(compressed.length, 18);
  local.writeUInt32LE(project.length, 22);
  local.writeUInt16LE(name.length, 26);
  name.copy(local, 30);
  const central = Buffer.alloc(46 + name.length);
  central.writeUInt32LE(0x02014b50, 0);
  central.writeUInt16LE(20, 4);
  central.writeUInt16LE(20, 6);
  central.writeUInt16LE(8, 10);
  central.writeUInt32LE(checksum, 16);
  central.writeUInt32LE(compressed.length, 20);
  central.writeUInt32LE(project.length, 24);
  central.writeUInt16LE(name.length, 28);
  name.copy(central, 46);
  const directoryOffset = local.length + compressed.length;
  const end = Buffer.alloc(22);
  end.writeUInt32LE(0x06054b50, 0);
  end.writeUInt16LE(1, 8);
  end.writeUInt16LE(1, 10);
  end.writeUInt32LE(central.length, 12);
  end.writeUInt32LE(directoryOffset, 16);
  return Buffer.concat([local, compressed, central, end]);
}

async function availablePort() {
  const listener = net.createServer();
  listener.listen(0, "127.0.0.1");
  await once(listener, "listening");
  const { port } = listener.address();
  await new Promise((resolve, reject) => listener.close((error) => error ? reject(error) : resolve()));
  return port;
}

async function registerAccount(username, password = "correct horse battery staple") {
  const response = await fetch(`${baseUrl}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username, password }),
  });
  assert.equal(response.status, 201);
  return {
    user: (await response.json()).user,
    cookie: response.headers.get("set-cookie").split(";", 1)[0],
  };
}

before(async () => {
  const legacyDatabase = createClient({ url: `file:${path.join(temporaryDirectory, "gather.db")}` });
  await legacyDatabase.execute("CREATE TABLE users (id TEXT PRIMARY KEY, name TEXT NOT NULL, username TEXT NOT NULL UNIQUE, bio TEXT NOT NULL DEFAULT '')");
  await legacyDatabase.execute("CREATE TABLE posts (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL)");
  await legacyDatabase.execute("CREATE TABLE comments (id TEXT PRIMARY KEY, post_id TEXT NOT NULL, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL)");
  await legacyDatabase.execute("CREATE TABLE likes (post_id TEXT NOT NULL, user_id TEXT NOT NULL, PRIMARY KEY (post_id, user_id))");
  await legacyDatabase.execute("CREATE TABLE follows (follower_id TEXT NOT NULL, followed_id TEXT NOT NULL, PRIMARY KEY (follower_id, followed_id))");
  await legacyDatabase.execute("CREATE TABLE projects (id TEXT PRIMARY KEY, title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', user_id TEXT NOT NULL, created_at TEXT NOT NULL, size INTEGER NOT NULL, file_url TEXT NOT NULL, blob_path TEXT NOT NULL)");
  await legacyDatabase.execute({
    sql: "INSERT INTO users (id, name, username) VALUES (?, ?, ?), (?, ?, ?)",
    args: ["u-maya", "Maya Chen", "mayacreates", "old-guest-0001", "Old Guest", "oldguest"],
  });
  await legacyDatabase.execute({
    sql: "INSERT INTO posts (id, user_id, text, created_at) VALUES (?, ?, ?, ?), (?, ?, ?, ?)",
    args: ["p-1", "u-maya", "placeholder post", "2026-01-01", "old-post-0001", "old-guest-0001", "guest post", "2026-01-02"],
  });
  await legacyDatabase.execute({
    sql: "INSERT INTO comments (id, post_id, user_id, text, created_at) VALUES (?, ?, ?, ?, ?)",
    args: ["old-comment-0001", "old-post-0001", "u-maya", "old comment", "2026-01-03"],
  });
  await legacyDatabase.execute({
    sql: "INSERT INTO likes (post_id, user_id) VALUES (?, ?)",
    args: ["old-post-0001", "u-maya"],
  });
  await legacyDatabase.execute({
    sql: "INSERT INTO follows (follower_id, followed_id) VALUES (?, ?)",
    args: ["old-guest-0001", "u-maya"],
  });
  await legacyDatabase.close();
  port = await availablePort();
  baseUrl = `http://127.0.0.1:${port}`;
  await startServer();
});

after(async () => {
  await stopServer();
  fs.rmSync(temporaryDirectory, { recursive: true, force: true });
});

test("Scratch Community favicon is served as SVG", async () => {
  const response = await fetch(`${baseUrl}/favicon.svg`);
  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type"), /image\/svg\+xml/);
  assert.match(await response.text(), /<svg/);
});

test("legacy guest and placeholder data is removed without seeding replacement content", async () => {
  const [feedResponse, peopleResponse, projectResponse, meResponse] = await Promise.all([
    fetch(`${baseUrl}/api/feed`),
    fetch(`${baseUrl}/api/people`),
    fetch(`${baseUrl}/api/projects`),
    fetch(`${baseUrl}/api/me`),
  ]);
  assert.deepEqual((await feedResponse.json()).posts, []);
  assert.deepEqual((await peopleResponse.json()).people, []);
  assert.deepEqual((await projectResponse.json()).projects, []);
  assert.equal(meResponse.status, 401);

  const database = createClient({ url: `file:${path.join(temporaryDirectory, "gather.db")}` });
  const projectColumns = await database.execute("PRAGMA table_info(projects)");
  const postColumns = await database.execute("PRAGMA table_info(posts)");
  const userColumns = await database.execute("PRAGMA table_info(users)");
  assert.ok(projectColumns.rows.some((column) => column.name === "file_data"));
  assert.ok(projectColumns.rows.some((column) => column.name === "featured"));
  assert.ok(postColumns.rows.some((column) => column.name === "project_id"));
  assert.ok(userColumns.rows.some((column) => column.name === "avatar_data"));
  assert.ok(userColumns.rows.some((column) => column.name === "avatar_type"));
  assert.ok(userColumns.rows.some((column) => column.name === "avatar_updated_at"));
  await database.close();
});

test("unauthenticated visitors cannot create accounts or content implicitly", async () => {
  const meResponse = await fetch(`${baseUrl}/api/me`, { headers: { "x-visitor-id": "not-an-account-01" } });
  assert.equal(meResponse.status, 401);

  const postResponse = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ text: "Should require an account." }),
  });
  assert.equal(postResponse.status, 401);

  const uploadResponse = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: { "content-type": "application/x.scratch.sb3", "x-project-title": "Unauthorized upload" },
    body: makeProjectArchive(),
  });
  assert.equal(uploadResponse.status, 401);

  const [feedResponse, peopleResponse] = await Promise.all([
    fetch(`${baseUrl}/api/feed`),
    fetch(`${baseUrl}/api/people`),
  ]);
  assert.deepEqual((await feedResponse.json()).posts, []);
  assert.deepEqual((await peopleResponse.json()).people, []);
  assert.equal(fs.existsSync(path.join(temporaryDirectory, "projects")), false);
});

test("valid Scratch project uploads are public, listed, and downloadable", async () => {
  const { user, cookie } = await registerAccount("studio_creator");
  const accountHeaders = { cookie };
  const meResponse = await fetch(`${baseUrl}/api/me`, { headers: accountHeaders });
  assert.equal(meResponse.status, 200);
  assert.equal((await meResponse.json()).user.id, user.id);
  const archive = makeProjectArchive();

  const uploadResponse = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      ...accountHeaders,
      "content-type": "application/x.scratch.sb3",
      "x-project-title": encodeURIComponent("A small café ✨"),
      "x-project-description": "Walk around and explore.",
    },
    body: archive,
  });
  assert.equal(uploadResponse.status, 201);
  const { project } = await uploadResponse.json();
  assert.equal(project.title, "A small café ✨");
  assert.match(project.fileUrl, /^\/api\/projects\/.+\/file$/);
  assert.equal(fs.existsSync(path.join(temporaryDirectory, "projects")), false);

  const database = createClient({ url: `file:${path.join(temporaryDirectory, "gather.db")}` });
  const storedProject = await database.execute({
    sql: "SELECT file_data FROM projects WHERE id = ?",
    args: [project.id],
  });
  assert.deepEqual(Buffer.from(storedProject.rows[0].file_data), archive);
  await database.close();

  const listResponse = await fetch(`${baseUrl}/api/projects`);
  const projects = await listResponse.json();
  assert.equal(projects.projects.length, 1);
  assert.equal(projects.projects[0].id, project.id);

  const updateResponse = await fetch(`${baseUrl}/api/projects/${project.id}`, {
    method: "PATCH",
    headers: { ...accountHeaders, "content-type": "application/json" },
    body: JSON.stringify({ title: "A Little Café", description: "A new description.", featured: true }),
  });
  assert.equal(updateResponse.status, 200);
  const editedProject = (await updateResponse.json()).project;
  assert.equal(editedProject.title, "A Little Café");
  assert.equal(editedProject.featured, true);

  const otherAccount = await registerAccount("other_creator");
  const unauthorizedEdit = await fetch(`${baseUrl}/api/projects/${project.id}`, {
    method: "PATCH",
    headers: { cookie: otherAccount.cookie, "content-type": "application/json" },
    body: JSON.stringify({ title: "Not yours", description: "", featured: false }),
  });
  assert.equal(unauthorizedEdit.status, 404);
  const unauthorizedDelete = await fetch(`${baseUrl}/api/projects/${project.id}`, {
    method: "DELETE",
    headers: { cookie: otherAccount.cookie },
  });
  assert.equal(unauthorizedDelete.status, 404);

  const unauthorizedShare = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { cookie: otherAccount.cookie, "content-type": "application/json" },
    body: JSON.stringify({ text: "Sharing someone else's project.", projectId: project.id }),
  });
  assert.equal(unauthorizedShare.status, 404);

  const postResponse = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { ...accountHeaders, "content-type": "application/json" },
    body: JSON.stringify({ text: "Try my new project!", projectId: project.id }),
  });
  assert.equal(postResponse.status, 201);
  assert.equal((await postResponse.json()).post.project.title, "A Little Café");
  const feedResponse = await fetch(`${baseUrl}/api/feed`);
  assert.equal((await feedResponse.json()).posts[0].project.id, project.id);

  const featuredProject = (await (await fetch(`${baseUrl}/api/projects`)).json()).projects[0];
  assert.equal(featuredProject.featured, true);

  const fileResponse = await fetch(`${baseUrl}${project.fileUrl}`);
  assert.equal(fileResponse.headers.get("access-control-allow-origin"), "*");
  assert.deepEqual(Buffer.from(await fileResponse.arrayBuffer()), archive);

  const downloadResponse = await fetch(`${baseUrl}/api/projects/${project.id}/download`);
  assert.match(downloadResponse.headers.get("content-disposition"), /attachment; filename="A_Little_Caf_\.sb3"/);
  assert.deepEqual(Buffer.from(await downloadResponse.arrayBuffer()), archive);

  await stopServer();
  await startServer();
  const persistedFileResponse = await fetch(`${baseUrl}${project.fileUrl}`);
  assert.deepEqual(Buffer.from(await persistedFileResponse.arrayBuffer()), archive);

  const deleteResponse = await fetch(`${baseUrl}/api/projects/${project.id}`, {
    method: "DELETE",
    headers: accountHeaders,
  });
  assert.equal(deleteResponse.status, 200);
  assert.deepEqual(await deleteResponse.json(), { deleted: true });
  const deletedProject = await fetch(`${baseUrl}/api/projects/${project.id}`);
  assert.equal(deletedProject.status, 404);
  const feedAfterDelete = await fetch(`${baseUrl}/api/feed`);
  const retainedPost = (await feedAfterDelete.json()).posts.find((post) => post.text === "Try my new project!");
  assert.ok(retainedPost);
  assert.equal(retainedPost.project, null);
});

test("rejects archives without a Scratch project.json and stage", async () => {
  const { cookie } = await registerAccount("archive_tester");
  const response = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      cookie,
      "content-type": "application/x.scratch.sb3",
      "x-project-title": "Not a project",
    },
    body: Buffer.from("not a ZIP archive"),
  });
  assert.equal(response.status, 400);
  const noStageResponse = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      cookie,
      "content-type": "application/x.scratch.sb3",
      "x-project-title": "No stage",
    },
    body: makeProjectArchive(false),
  });
  assert.equal(noStageResponse.status, 400);
});

test("signed-in users can change their display name and invalid names are rejected", async () => {
  const { cookie } = await registerAccount("rename_user");
  const renamed = await fetch(`${baseUrl}/api/me`, {
    method: "PATCH",
    headers: { cookie, "content-type": "application/json" },
    body: JSON.stringify({ name: "New Display Name" }),
  });
  assert.equal(renamed.status, 200);
  assert.equal((await renamed.json()).user.name, "New Display Name");

  const invalid = await fetch(`${baseUrl}/api/me`, {
    method: "PATCH",
    headers: { cookie, "content-type": "application/json" },
    body: JSON.stringify({ name: " " }),
  });
  assert.equal(invalid.status, 400);
});

test("profile pictures are authenticated on upload and publicly served with profile data", async () => {
  const { user, cookie } = await registerAccount("avatar_creator");
  const image = Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), Buffer.from("image-data")]);

  const unauthorizedUpload = await fetch(`${baseUrl}/api/me/avatar`, {
    method: "POST",
    headers: { "content-type": "image/png" },
    body: image,
  });
  assert.equal(unauthorizedUpload.status, 401);

  const invalidUpload = await fetch(`${baseUrl}/api/me/avatar`, {
    method: "POST",
    headers: { cookie, "content-type": "image/svg+xml" },
    body: Buffer.from("<svg></svg>"),
  });
  assert.equal(invalidUpload.status, 400);

  const oversizedUpload = await fetch(`${baseUrl}/api/me/avatar`, {
    method: "POST",
    headers: { cookie, "content-type": "image/png" },
    body: Buffer.alloc(2 * 1024 * 1024 + 1),
  });
  assert.equal(oversizedUpload.status, 413);

  const upload = await fetch(`${baseUrl}/api/me/avatar`, {
    method: "POST",
    headers: { cookie, "content-type": "image/png" },
    body: image,
  });
  assert.equal(upload.status, 200);
  const updatedUser = (await upload.json()).user;
  assert.ok(updatedUser.avatarUrl.startsWith(`/api/users/${user.id}/avatar?v=`));

  const avatarResponse = await fetch(`${baseUrl}${updatedUser.avatarUrl}`);
  assert.equal(avatarResponse.status, 200);
  assert.equal(avatarResponse.headers.get("content-type"), "image/png");
  assert.equal(avatarResponse.headers.get("x-content-type-options"), "nosniff");
  assert.deepEqual(Buffer.from(await avatarResponse.arrayBuffer()), image);

  const createdPost = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { cookie, "content-type": "application/json" },
    body: JSON.stringify({ text: "Check out my new picture." }),
  });
  assert.equal(createdPost.status, 201);
  const feed = await (await fetch(`${baseUrl}/api/feed`)).json();
  assert.equal(feed.posts.find((post) => post.author.id === user.id).author.avatarUrl, updatedUser.avatarUrl);
  const people = await (await fetch(`${baseUrl}/api/people`)).json();
  assert.equal(people.people.find((person) => person.id === user.id).avatarUrl, updatedUser.avatarUrl);

  const login = await fetch(`${baseUrl}/api/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username: "avatar_creator", password: "correct horse battery staple" }),
  });
  assert.equal((await login.json()).user.avatarUrl, updatedUser.avatarUrl);

  await stopServer();
  await startServer();
  const persistedAvatar = await fetch(`${baseUrl}${updatedUser.avatarUrl}`);
  assert.deepEqual(Buffer.from(await persistedAvatar.arrayBuffer()), image);
});

test("accounts register, log in, and keep their identity in an http-only session", async () => {
  const credentials = { username: "Studio_User", password: "correct horse battery staple" };
  const registered = await fetch(`${baseUrl}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(credentials),
  });
  assert.equal(registered.status, 201);
  const registrationCookie = registered.headers.get("set-cookie");
  assert.match(registrationCookie, /HttpOnly/);
  assert.match(registrationCookie, /SameSite=Lax/);
  const registrationSession = registrationCookie.split(";", 1)[0];
  const account = await registered.json();
  assert.equal(account.user.username, "studio_user");
  assert.equal(account.authenticated, true);
  assert.equal("passwordHash" in account.user, false);

  const authenticatedHeaders = {
    cookie: registrationSession,
    "x-visitor-id": "spoofed-guest-account-01",
    "x-visitor-name": "Spoofed Guest",
  };
  const me = await fetch(`${baseUrl}/api/me`, { headers: authenticatedHeaders });
  const sessionUser = await me.json();
  assert.equal(sessionUser.authenticated, true);
  assert.equal(sessionUser.user.id, account.user.id);
  assert.equal(sessionUser.user.name, "studio_user");

  const post = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { ...authenticatedHeaders, "content-type": "application/json" },
    body: JSON.stringify({ text: "Posted from my account." }),
  });
  assert.equal(post.status, 201);
  assert.equal((await post.json()).post.userId, account.user.id);

  const duplicate = await fetch(`${baseUrl}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify(credentials),
  });
  assert.equal(duplicate.status, 409);

  const invalidUsername = await fetch(`${baseUrl}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username: "ab", password: credentials.password }),
  });
  assert.equal(invalidUsername.status, 400);

  const malformedBody = await fetch(`${baseUrl}/api/auth/register`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: "null",
  });
  assert.equal(malformedBody.status, 400);

  const login = await fetch(`${baseUrl}/api/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username: "STUDIO_USER", password: credentials.password }),
  });
  assert.equal(login.status, 200);
  assert.equal((await login.json()).user.id, account.user.id);
  const loginCookie = login.headers.get("set-cookie").split(";", 1)[0];
  assert.match(login.headers.get("set-cookie"), /Max-Age=2592000/);

  const browserSessionLogin = await fetch(`${baseUrl}/api/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username: "STUDIO_USER", password: credentials.password, remember: false }),
  });
  assert.equal(browserSessionLogin.status, 200);
  assert.doesNotMatch(browserSessionLogin.headers.get("set-cookie"), /Max-Age=/);

  const wrongPassword = await fetch(`${baseUrl}/api/auth/login`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ username: credentials.username, password: "incorrect password" }),
  });
  assert.equal(wrongPassword.status, 401);

  const logout = await fetch(`${baseUrl}/api/auth/logout`, {
    method: "POST",
    headers: { cookie: loginCookie },
  });
  assert.equal(logout.status, 200);
  assert.match(logout.headers.get("set-cookie"), /Max-Age=0/);
  const afterLogout = await fetch(`${baseUrl}/api/me`, { headers: { cookie: loginCookie } });
  assert.equal(afterLogout.status, 401);
});

test("signed-in social activity persists across server restarts", async () => {
  const { cookie } = await registerAccount("persist_owner");
  const { user: otherUser } = await registerAccount("persist_other");
  const accountHeaders = { cookie };

  const created = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { ...accountHeaders, "content-type": "application/json" },
    body: JSON.stringify({ text: "This account post should survive a restart." }),
  });
  assert.equal(created.status, 201);
  const { post } = await created.json();

  const liked = await fetch(`${baseUrl}/api/posts/${post.id}/like`, { method: "POST", headers: accountHeaders });
  assert.deepEqual(await liked.json(), { liked: true, likeCount: 1 });
  const commented = await fetch(`${baseUrl}/api/posts/${post.id}/comments`, {
    method: "POST",
    headers: { ...accountHeaders, "content-type": "application/json" },
    body: JSON.stringify({ text: "Still here after restart." }),
  });
  assert.equal(commented.status, 201);
  const followed = await fetch(`${baseUrl}/api/people/${otherUser.id}/follow`, { method: "POST", headers: accountHeaders });
  assert.deepEqual(await followed.json(), { following: true });

  await stopServer();
  await startServer();

  const feedResponse = await fetch(`${baseUrl}/api/feed`, { headers: accountHeaders });
  const { posts } = await feedResponse.json();
  const persistedPost = posts.find((item) => item.id === post.id);
  assert.ok(persistedPost);
  assert.equal(persistedPost.liked, true);
  assert.equal(persistedPost.comments[0].text, "Still here after restart.");

  const peopleResponse = await fetch(`${baseUrl}/api/people`, { headers: accountHeaders });
  const { people } = await peopleResponse.json();
  assert.equal(people.find((person) => person.id === otherUser.id).following, true);
});
