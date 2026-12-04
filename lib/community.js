const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { createClient } = require("@libsql/client");
const { hashSessionToken, readSessionToken } = require("./auth-utils");

const root = path.join(__dirname, "..");
const legacyDataFile = process.env.SOCIAL_DATA_FILE || path.join(root, "social-data.json");
const localDatabaseFile = path.join(root, "data", "gather.db");
const defaultUsers = [
  { id: "u-maya", name: "Maya Chen", username: "mayacreates", bio: "Making little things with big feelings ✨", following: ["u-jules", "u-ari"] },
  { id: "u-jules", name: "Jules Rivera", username: "julesmakes", bio: "Analog mornings, digital afternoons.", following: ["u-maya"] },
  { id: "u-ari", name: "Ari Okafor", username: "arioutside", bio: "Collecting sky colors and good stories.", following: ["u-maya"] },
  { id: "u-sam", name: "Sam Park", username: "samplestudio", bio: "Tiny studio, endless experiments.", following: [] },
];
const defaultPosts = [
  { id: "p-1", userId: "u-jules", text: "Took the long way home and found this tiny bookstore tucked behind the station. A reminder that the best things rarely show up when you’re in a hurry. 📚", createdAt: new Date(Date.now() - 1000 * 60 * 34).toISOString(), likes: ["u-maya", "u-ari"], comments: [{ id: "c-1", userId: "u-maya", text: "Adding this to my weekend wander list!" }] },
  { id: "p-2", userId: "u-ari", text: "The sky did that thing again where it looks like it’s been painted just for you. Took the scenic route back, obviously. 🌤️", createdAt: new Date(Date.now() - 1000 * 60 * 60 * 3).toISOString(), likes: ["u-maya"], comments: [] },
  { id: "p-3", userId: "u-sam", text: "A little reminder for your Monday: you don’t have to have the whole map. Just take the next kind step. 💛", createdAt: new Date(Date.now() - 1000 * 60 * 60 * 22).toISOString(), likes: ["u-jules", "u-ari"], comments: [{ id: "c-2", userId: "u-jules", text: "Needed this today." }] },
];

const databaseUrl = process.env.TURSO_DATABASE_URL || process.env.DATABASE_URL || `file:${localDatabaseFile}`;
if (databaseUrl.startsWith("file:")) fs.mkdirSync(path.dirname(databaseUrl.slice("file:".length)), { recursive: true });

const database = createClient({
  url: databaseUrl,
  authToken: process.env.TURSO_AUTH_TOKEN || undefined,
});
let initialization;

function publicUser(user) {
  return { id: user.id, name: user.name, username: user.username, bio: user.bio };
}

function legacyData() {
  try {
    return JSON.parse(fs.readFileSync(legacyDataFile, "utf8"));
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
    return { users: defaultUsers, posts: defaultPosts };
  }
}

async function seedFrom(source) {
  for (const user of source.users || []) {
    await database.execute({
      sql: "INSERT OR IGNORE INTO users (id, name, username, bio) VALUES (?, ?, ?, ?)",
      args: [user.id, user.name, user.username, user.bio || ""],
    });
    for (const followedId of user.following || []) {
      await database.execute({
        sql: "INSERT OR IGNORE INTO follows (follower_id, followed_id) VALUES (?, ?)",
        args: [user.id, followedId],
      });
    }
  }
  for (const post of source.posts || []) {
    await database.execute({
      sql: "INSERT OR IGNORE INTO posts (id, user_id, text, created_at) VALUES (?, ?, ?, ?)",
      args: [post.id, post.userId, post.text, post.createdAt || new Date().toISOString()],
    });
    for (const userId of post.likes || []) {
      await database.execute({ sql: "INSERT OR IGNORE INTO likes (post_id, user_id) VALUES (?, ?)", args: [post.id, userId] });
    }
    for (const comment of post.comments || []) {
      await database.execute({
        sql: "INSERT OR IGNORE INTO comments (id, post_id, user_id, text, created_at) VALUES (?, ?, ?, ?, ?)",
        args: [comment.id || crypto.randomUUID(), post.id, comment.userId, comment.text, comment.createdAt || new Date().toISOString()],
      });
    }
  }
}

async function initDatabase() {
  if (!initialization) {
    initialization = (async () => {
      if (process.env.VERCEL && !process.env.TURSO_DATABASE_URL) {
        throw Object.assign(
          new Error("Set TURSO_DATABASE_URL to a hosted LibSQL database in Vercel."),
          { code: "MISSING_TURSO_DATABASE_URL" },
        );
      }
      await database.execute("CREATE TABLE IF NOT EXISTS users (id TEXT PRIMARY KEY, name TEXT NOT NULL, username TEXT NOT NULL UNIQUE, bio TEXT NOT NULL DEFAULT '', password_hash TEXT)");
      const userColumns = await database.execute("PRAGMA table_info(users)");
      if (!userColumns.rows.some((column) => column.name === "password_hash")) {
        await database.execute("ALTER TABLE users ADD COLUMN password_hash TEXT");
      }
      await database.execute("CREATE TABLE IF NOT EXISTS sessions (token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL, expires_at TEXT NOT NULL, created_at TEXT NOT NULL)");
      await database.execute("CREATE INDEX IF NOT EXISTS sessions_user_id ON sessions(user_id)");
      await database.execute("CREATE TABLE IF NOT EXISTS follows (follower_id TEXT NOT NULL, followed_id TEXT NOT NULL, PRIMARY KEY (follower_id, followed_id))");
      await database.execute("CREATE TABLE IF NOT EXISTS posts (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL)");
      await database.execute("CREATE TABLE IF NOT EXISTS likes (post_id TEXT NOT NULL, user_id TEXT NOT NULL, PRIMARY KEY (post_id, user_id))");
      await database.execute("CREATE TABLE IF NOT EXISTS comments (id TEXT PRIMARY KEY, post_id TEXT NOT NULL, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL)");
      await database.execute("CREATE TABLE IF NOT EXISTS projects (id TEXT PRIMARY KEY, title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', user_id TEXT NOT NULL, created_at TEXT NOT NULL, size INTEGER NOT NULL, file_url TEXT NOT NULL, blob_path TEXT NOT NULL)");
      const users = await database.execute("SELECT COUNT(*) AS count FROM users");
      if (Number(users.rows[0].count) === 0) await seedFrom(legacyData());
    })().catch((error) => {
      initialization = null;
      throw error;
    });
  }
  await initialization;
}

function usernameFor(name, id) {
  const base = name.toLowerCase().replace(/[^a-z0-9]+/g, "").slice(0, 12) || "friend";
  return `${base}${id.replace(/-/g, "").slice(0, 5)}`;
}

async function getOrCreateVisitor(req) {
  await initDatabase();
  const authenticatedUser = await getAuthenticatedUser(req);
  if (authenticatedUser) return { ...authenticatedUser, authenticated: true };

  const requestedId = String(req.headers["x-visitor-id"] || "");
  const id = /^[a-z0-9-]{8,64}$/i.test(requestedId) ? requestedId : crypto.randomUUID();
  let requestedName = "";
  try {
    requestedName = decodeURIComponent(String(req.headers["x-visitor-name"] || "")).trim().slice(0, 48);
  } catch {
    requestedName = "";
  }
  const name = requestedName.length >= 2 ? requestedName : "Gather guest";
  let result = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [id] });
  if (!result.rows.length) {
    await database.execute({
      sql: "INSERT OR IGNORE INTO users (id, name, username, bio) VALUES (?, ?, ?, ?)",
      args: [id, name, usernameFor(name, id), "Finding my people, one post at a time."],
    });
    result = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [id] });
  } else if (result.rows[0].name !== name) {
    await database.execute({ sql: "UPDATE users SET name = ? WHERE id = ?", args: [name, id] });
    result = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [id] });
  }
  return { ...publicUser(result.rows[0]), authenticated: false };
}

async function createAccount(username, passwordHash) {
  await initDatabase();
  const id = crypto.randomUUID();
  const result = await database.execute({
    sql: "INSERT INTO users (id, name, username, bio, password_hash) VALUES (?, ?, ?, ?, ?) ON CONFLICT(username) DO NOTHING",
    args: [id, username, username, "Finding my people, one post at a time.", passwordHash],
  });
  if (!result.rowsAffected) return null;
  const account = await database.execute({
    sql: "SELECT id, name, username, bio FROM users WHERE id = ?",
    args: [id],
  });
  return account.rows.length ? publicUser(account.rows[0]) : null;
}

async function getAccountByUsername(username) {
  await initDatabase();
  const result = await database.execute({
    sql: "SELECT id, name, username, bio, password_hash AS passwordHash FROM users WHERE username = ?",
    args: [username],
  });
  return result.rows[0] || null;
}

async function createSession(tokenHash, userId, expiresAt) {
  await initDatabase();
  await database.execute({ sql: "DELETE FROM sessions WHERE expires_at <= ?", args: [new Date().toISOString()] });
  await database.execute({
    sql: "INSERT INTO sessions (token_hash, user_id, expires_at, created_at) VALUES (?, ?, ?, ?)",
    args: [tokenHash, userId, expiresAt, new Date().toISOString()],
  });
}

async function getAuthenticatedUser(req) {
  const token = readSessionToken(req);
  if (!token) return null;
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT u.id, u.name, u.username, u.bio
          FROM sessions s JOIN users u ON u.id = s.user_id
          WHERE s.token_hash = ? AND s.expires_at > ?`,
    args: [hashSessionToken(token), new Date().toISOString()],
  });
  return result.rows.length ? publicUser(result.rows[0]) : null;
}

async function deleteSession(tokenHash) {
  await initDatabase();
  await database.execute({ sql: "DELETE FROM sessions WHERE token_hash = ?", args: [tokenHash] });
}

async function updateVisitorName(visitorId, name) {
  await initDatabase();
  await database.execute({ sql: "UPDATE users SET name = ? WHERE id = ?", args: [name, visitorId] });
  const result = await database.execute({
    sql: "SELECT id, name, username, bio FROM users WHERE id = ?",
    args: [visitorId],
  });
  return result.rows.length ? publicUser(result.rows[0]) : null;
}

async function getFeed(userId, search = "") {
  await initDatabase();
  const needle = search.toLowerCase();
  const result = await database.execute({
    sql: `SELECT p.id, p.user_id AS userId, p.text, p.created_at AS createdAt,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio,
                 (SELECT COUNT(*) FROM likes l WHERE l.post_id = p.id) AS likeCount,
                 EXISTS(SELECT 1 FROM likes l WHERE l.post_id = p.id AND l.user_id = ?) AS liked
          FROM posts p JOIN users u ON u.id = p.user_id
          WHERE ? = '' OR LOWER(p.text || ' ' || u.name || ' ' || u.username) LIKE ?
          ORDER BY p.created_at DESC LIMIT 100`,
    args: [userId || "", needle, `%${needle}%`],
  });
  const posts = result.rows.map((row) => ({
    id: row.id,
    userId: row.userId,
    text: row.text,
    createdAt: row.createdAt,
    likeCount: Number(row.likeCount),
    liked: Boolean(row.liked),
    author: { id: row.authorId, name: row.authorName, username: row.authorUsername, bio: row.authorBio },
    comments: [],
  }));
  if (!posts.length) return posts;
  const placeholders = posts.map(() => "?").join(", ");
  const comments = await database.execute({
    sql: `SELECT c.id, c.post_id AS postId, c.text, c.created_at AS createdAt,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio
          FROM comments c JOIN users u ON u.id = c.user_id
          WHERE c.post_id IN (${placeholders}) ORDER BY c.created_at`,
    args: posts.map((post) => post.id),
  });
  const byPost = new Map(posts.map((post) => [post.id, post]));
  for (const comment of comments.rows) {
    byPost.get(comment.postId).comments.push({
      id: comment.id,
      text: comment.text,
      createdAt: comment.createdAt,
      author: { id: comment.authorId, name: comment.authorName, username: comment.authorUsername, bio: comment.authorBio },
    });
  }
  return posts;
}

async function getPeople(visitorId) {
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT u.id, u.name, u.username, u.bio,
                 EXISTS(SELECT 1 FROM follows f WHERE f.follower_id = ? AND f.followed_id = u.id) AS following
          FROM users u WHERE u.id != ? ORDER BY u.name LIMIT 100`,
    args: [visitorId, visitorId],
  });
  return result.rows.map((row) => ({ ...publicUser(row), following: Boolean(row.following) }));
}

async function createPost(userId, text) {
  await initDatabase();
  const post = { id: crypto.randomUUID(), userId, text, createdAt: new Date().toISOString() };
  await database.execute({ sql: "INSERT INTO posts (id, user_id, text, created_at) VALUES (?, ?, ?, ?)", args: [post.id, userId, text, post.createdAt] });
  return (await getFeed(userId)).find((item) => item.id === post.id);
}

async function toggleLike(postId, userId) {
  await initDatabase();
  const post = await database.execute({ sql: "SELECT id FROM posts WHERE id = ?", args: [postId] });
  if (!post.rows.length) return null;
  const existing = await database.execute({ sql: "SELECT 1 FROM likes WHERE post_id = ? AND user_id = ?", args: [postId, userId] });
  const liked = !existing.rows.length;
  if (liked) await database.execute({ sql: "INSERT OR IGNORE INTO likes (post_id, user_id) VALUES (?, ?)", args: [postId, userId] });
  else await database.execute({ sql: "DELETE FROM likes WHERE post_id = ? AND user_id = ?", args: [postId, userId] });
  const count = await database.execute({ sql: "SELECT COUNT(*) AS count FROM likes WHERE post_id = ?", args: [postId] });
  return { liked, likeCount: Number(count.rows[0].count) };
}

async function addComment(postId, userId, text) {
  await initDatabase();
  const post = await database.execute({ sql: "SELECT id FROM posts WHERE id = ?", args: [postId] });
  if (!post.rows.length) return null;
  const comment = { id: crypto.randomUUID(), postId, userId, text, createdAt: new Date().toISOString() };
  await database.execute({
    sql: "INSERT INTO comments (id, post_id, user_id, text, created_at) VALUES (?, ?, ?, ?, ?)",
    args: [comment.id, postId, userId, text, comment.createdAt],
  });
  const user = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [userId] });
  return { id: comment.id, text, createdAt: comment.createdAt, author: publicUser(user.rows[0]) };
}

async function toggleFollow(followerId, followedId) {
  await initDatabase();
  const person = await database.execute({ sql: "SELECT id FROM users WHERE id = ?", args: [followedId] });
  if (!person.rows.length) return null;
  const existing = await database.execute({ sql: "SELECT 1 FROM follows WHERE follower_id = ? AND followed_id = ?", args: [followerId, followedId] });
  const following = !existing.rows.length;
  if (following) await database.execute({ sql: "INSERT OR IGNORE INTO follows (follower_id, followed_id) VALUES (?, ?)", args: [followerId, followedId] });
  else await database.execute({ sql: "DELETE FROM follows WHERE follower_id = ? AND followed_id = ?", args: [followerId, followedId] });
  return following;
}

async function listProjects() {
  await initDatabase();
  const result = await database.execute(
    `SELECT p.id, p.title, p.description, p.created_at AS createdAt, p.size, p.file_url AS fileUrl,
            u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio
     FROM projects p JOIN users u ON u.id = p.user_id ORDER BY p.created_at DESC LIMIT 100`,
  );
  return result.rows.map((row) => ({
    id: row.id,
    title: row.title,
    description: row.description,
    createdAt: row.createdAt,
    size: Number(row.size),
    fileUrl: row.fileUrl,
    author: { id: row.authorId, name: row.authorName, username: row.authorUsername, bio: row.authorBio },
  }));
}

async function createProject(project) {
  await initDatabase();
  await database.execute({
    sql: "INSERT INTO projects (id, title, description, user_id, created_at, size, file_url, blob_path) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    args: [project.id, project.title, project.description, project.userId, project.createdAt, project.size, project.fileUrl, project.blobPath],
  });
  const author = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [project.userId] });
  return { ...project, author: publicUser(author.rows[0]) };
}

async function getProject(id) {
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT p.id, p.title, p.description, p.created_at AS createdAt, p.size, p.file_url AS fileUrl,
                 p.blob_path AS blobPath, p.user_id AS userId,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio
          FROM projects p JOIN users u ON u.id = p.user_id WHERE p.id = ?`,
    args: [id],
  });
  const row = result.rows[0];
  if (!row) return null;
  return {
    id: row.id,
    title: row.title,
    description: row.description,
    createdAt: row.createdAt,
    size: Number(row.size),
    fileUrl: row.fileUrl,
    blobPath: row.blobPath,
    userId: row.userId,
    author: { id: row.authorId, name: row.authorName, username: row.authorUsername, bio: row.authorBio },
  };
}

module.exports = {
  addComment,
  createAccount,
  createPost,
  createProject,
  createSession,
  deleteSession,
  getFeed,
  getAccountByUsername,
  getAuthenticatedUser,
  getOrCreateVisitor,
  getPeople,
  getProject,
  initDatabase,
  listProjects,
  publicUser,
  toggleFollow,
  toggleLike,
  updateVisitorName,
};
