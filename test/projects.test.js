const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const { once } = require("node:events");
const fs = require("node:fs");
const net = require("node:net");
const os = require("node:os");
const path = require("node:path");
const { deflateRawSync } = require("node:zlib");
const { after, before, test } = require("node:test");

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
      SOCIAL_DATA_FILE: path.join(temporaryDirectory, "social.json"),
      DATABASE_URL: `file:${path.join(temporaryDirectory, "gather.db")}`,
      PROJECT_STORAGE_DIR: path.join(temporaryDirectory, "projects"),
    },
    stdio: "ignore",
  });
  for (let attempt = 0; attempt < 50; attempt += 1) {
    if (server.exitCode !== null) throw new Error(`Test server exited with code ${server.exitCode}`);
    try {
      const response = await fetch(`${baseUrl}/api/me`);
      if (response.ok) return;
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

before(async () => {
  port = await availablePort();
  baseUrl = `http://127.0.0.1:${port}`;
  await startServer();
});

after(async () => {
  await stopServer();
  fs.rmSync(temporaryDirectory, { recursive: true, force: true });
});

test("valid Scratch project uploads are public, listed, and downloadable", async () => {
  const visitorHeaders = { "x-visitor-id": "studio-tester-0001", "x-visitor-name": encodeURIComponent("Studio Tester") };
  const meResponse = await fetch(`${baseUrl}/api/me`, { headers: visitorHeaders });
  assert.equal(meResponse.status, 200);
  const archive = makeProjectArchive();

  const uploadResponse = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      ...visitorHeaders,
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

  const listResponse = await fetch(`${baseUrl}/api/projects`);
  const projects = await listResponse.json();
  assert.equal(projects.projects.length, 1);
  assert.equal(projects.projects[0].id, project.id);

  const fileResponse = await fetch(`${baseUrl}${project.fileUrl}`);
  assert.equal(fileResponse.headers.get("access-control-allow-origin"), "*");
  assert.deepEqual(Buffer.from(await fileResponse.arrayBuffer()), archive);

  const downloadResponse = await fetch(`${baseUrl}/api/projects/${project.id}/download`);
  assert.match(downloadResponse.headers.get("content-disposition"), /attachment; filename="A_small_caf___\.sb3"/);
  assert.deepEqual(Buffer.from(await downloadResponse.arrayBuffer()), archive);
});

test("rejects archives without a Scratch project.json and stage", async () => {
  const visitorHeaders = { "x-visitor-id": "archive-tester-0002", "x-visitor-name": encodeURIComponent("Archive Tester") };
  const response = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      ...visitorHeaders,
      "content-type": "application/x.scratch.sb3",
      "x-project-title": "Not a project",
    },
    body: Buffer.from("not a ZIP archive"),
  });
  assert.equal(response.status, 400);
  const noStageResponse = await fetch(`${baseUrl}/api/projects`, {
    method: "POST",
    headers: {
      ...visitorHeaders,
      "content-type": "application/x.scratch.sb3",
      "x-project-title": "No stage",
    },
    body: makeProjectArchive(false),
  });
  assert.equal(noStageResponse.status, 400);
});

test("guest can change their display name and invalid names are rejected", async () => {
  const guest = { "x-visitor-id": "rename-guest-0001", "x-visitor-name": "Old Guest" };
  const renamed = await fetch(`${baseUrl}/api/me`, {
    method: "PATCH",
    headers: { ...guest, "content-type": "application/json" },
    body: JSON.stringify({ name: "New Display Name" }),
  });
  assert.equal(renamed.status, 200);
  assert.equal((await renamed.json()).user.name, "New Display Name");

  const invalid = await fetch(`${baseUrl}/api/me`, {
    method: "PATCH",
    headers: { ...guest, "content-type": "application/json" },
    body: JSON.stringify({ name: " " }),
  });
  assert.equal(invalid.status, 400);
});

test("guest social activity persists across server restarts without signing in", async () => {
  const guest = { "x-visitor-id": "persistence-tester-0001", "x-visitor-name": "Persistence Tester" };
  const otherGuest = { "x-visitor-id": "other-guest-person-0002", "x-visitor-name": "Other Guest" };
  const otherVisitor = await fetch(`${baseUrl}/api/me`, { headers: otherGuest });
  assert.equal(otherVisitor.status, 200);
  const { user: otherUser } = await otherVisitor.json();

  const created = await fetch(`${baseUrl}/api/posts`, {
    method: "POST",
    headers: { ...guest, "content-type": "application/json" },
    body: JSON.stringify({ text: "This guest post should survive a restart." }),
  });
  assert.equal(created.status, 201);
  const { post } = await created.json();

  const liked = await fetch(`${baseUrl}/api/posts/${post.id}/like`, { method: "POST", headers: guest });
  assert.deepEqual(await liked.json(), { liked: true, likeCount: 1 });
  const commented = await fetch(`${baseUrl}/api/posts/${post.id}/comments`, {
    method: "POST",
    headers: { ...guest, "content-type": "application/json" },
    body: JSON.stringify({ text: "Still here after restart." }),
  });
  assert.equal(commented.status, 201);
  const followed = await fetch(`${baseUrl}/api/people/${otherUser.id}/follow`, { method: "POST", headers: guest });
  assert.deepEqual(await followed.json(), { following: true });

  await stopServer();
  await startServer();

  const feedResponse = await fetch(`${baseUrl}/api/feed`, { headers: guest });
  const { posts } = await feedResponse.json();
  const persistedPost = posts.find((item) => item.id === post.id);
  assert.ok(persistedPost);
  assert.equal(persistedPost.liked, true);
  assert.equal(persistedPost.comments[0].text, "Still here after restart.");

  const peopleResponse = await fetch(`${baseUrl}/api/people`, { headers: guest });
  const { people } = await peopleResponse.json();
  assert.equal(people.find((person) => person.id === otherUser.id).following, true);
});
