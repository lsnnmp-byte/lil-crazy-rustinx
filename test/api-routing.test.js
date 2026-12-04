const assert = require("node:assert/strict");
const { EventEmitter } = require("node:events");
const fs = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const handler = require("../api/index");
const { resolveApiPath } = handler;
const { getQueryRoute } = handler;

test("Vercel rewrites map supported API routes to the shared handler", () => {
  const config = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "vercel.json"), "utf8"));
  const rewrites = new Map(config.rewrites.map(({ source, destination }) => [source, destination]));
  assert.equal(rewrites.get("/api/me"), "/api/index?route=me");
  assert.equal(rewrites.get("/api/projects/:projectId/download"), "/api/index?route=projects/:projectId/download");
  assert.equal(rewrites.get("/api/posts/:postId/comments"), "/api/index?route=posts/:postId/comments");
});

test("resolves direct and Vercel-rewritten API paths consistently", () => {
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects/")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?route=projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?route=projects/")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index"), "projects"), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/?path=projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/"), "projects"), "/api/projects");
});

test("reads rewritten route from Vercel query parameters", () => {
  assert.equal(getQueryRoute({ route: "projects" }), "projects");
  assert.equal(getQueryRoute({ endpoint: "projects" }), "projects");
  assert.equal(getQueryRoute({ path: ["projects"] }), "projects");
});

test("reports when Vercel is missing its hosted database URL", async () => {
  const originalVercel = process.env.VERCEL;
  const originalDatabaseUrl = process.env.TURSO_DATABASE_URL;
  process.env.VERCEL = "1";
  process.env.TURSO_DATABASE_URL = "";

  const req = new EventEmitter();
  req.method = "GET";
  req.url = "/api/me";
  req.query = {};
  req.headers = {};

  const res = new EventEmitter();
  res.writeHead = (statusCode) => { res.statusCode = statusCode; };
  res.end = (body) => {
    res.body = JSON.parse(body);
    res.emit("finish");
  };

  try {
    await handler(req, res);
    assert.equal(res.statusCode, 503);
    assert.match(res.body.error, /Add TURSO_DATABASE_URL and TURSO_AUTH_TOKEN/);
  } finally {
    if (originalVercel === undefined) delete process.env.VERCEL;
    else process.env.VERCEL = originalVercel;
    if (originalDatabaseUrl === undefined) delete process.env.TURSO_DATABASE_URL;
    else process.env.TURSO_DATABASE_URL = originalDatabaseUrl;
  }
});
