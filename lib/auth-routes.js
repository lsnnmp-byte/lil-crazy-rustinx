const crypto = require("node:crypto");
const community = require("./community");
const {
  clearSessionCookie,
  hashPassword,
  hashSessionToken,
  normalizeUsername,
  readSessionToken,
  setSessionCookie,
  validPassword,
  verifyPassword,
} = require("./auth-utils");

const SESSION_LIFETIME_MS = 30 * 24 * 60 * 60 * 1000;
const SESSION_ONLY_LIFETIME_MS = 24 * 60 * 60 * 1000;

function fail(message, status = 400) {
  return Object.assign(new Error(message), { status });
}

function sendJson(res, status, value) {
  res.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" });
  res.end(JSON.stringify(value));
}

async function readJson(req) {
  const chunks = [];
  let size = 0;
  for await (const chunk of req) {
    size += chunk.length;
    if (size > 32_000) throw fail("Request body is too large.", 413);
    chunks.push(chunk);
  }
  try {
    return JSON.parse(Buffer.concat(chunks).toString("utf8") || "{}");
  } catch {
    throw fail("Request body must be valid JSON.");
  }
}

function requireObject(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) {
    throw fail("Request body must be a JSON object.");
  }
  return value;
}

async function createLoginSession(user, req, res, remember = true) {
  const token = crypto.randomBytes(32).toString("base64url");
  const lifetime = remember ? SESSION_LIFETIME_MS : SESSION_ONLY_LIFETIME_MS;
  const expiresAt = new Date(Date.now() + lifetime).toISOString();
  await community.createSession(hashSessionToken(token), user.id, expiresAt);
  setSessionCookie(res, token, req, remember);
}

async function handleAuthRequest(req, res, pathname) {
  if (req.method === "POST" && pathname === "/api/auth/register") {
    const body = requireObject(await readJson(req));
    const username = normalizeUsername(body.username);
    if (!username) throw fail("Username must be 3–16 characters using letters, numbers, or underscores.");
    if (!validPassword(body.password)) throw fail("Password must be between 8 and 128 characters.");
    const passwordHash = await hashPassword(body.password);
    const user = await community.createAccount(username, passwordHash);
    if (!user) throw fail("That username is already taken.", 409);
    await createLoginSession(user, req, res, body.remember !== false);
    return sendJson(res, 201, { user, authenticated: true });
  }

  if (req.method === "POST" && pathname === "/api/auth/login") {
    const body = requireObject(await readJson(req));
    const username = normalizeUsername(body.username);
    const account = username ? await community.getAccountByUsername(username) : null;
    const valid = account && await verifyPassword(body.password, account.passwordHash);
    if (!valid) throw fail("Username or password is incorrect.", 401);
    const user = community.publicUser(account);
    await createLoginSession(user, req, res, body.remember !== false);
    return sendJson(res, 200, { user, authenticated: true });
  }

  if (req.method === "POST" && pathname === "/api/auth/logout") {
    const token = readSessionToken(req);
    if (token) await community.deleteSession(hashSessionToken(token));
    clearSessionCookie(res, req);
    return sendJson(res, 200, { authenticated: false });
  }

  return false;
}

module.exports = { handleAuthRequest };
