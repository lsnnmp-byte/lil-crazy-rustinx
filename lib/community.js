const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const { createClient } = require("@libsql/client");
const { hashSessionToken, readSessionToken } = require("./auth-utils");

const localDatabaseFile = path.join(__dirname, "..", "data", "gather.db");
const databaseUrl = process.env.TURSO_DATABASE_URL || process.env.DATABASE_URL || `file:${localDatabaseFile}`;
if (databaseUrl.startsWith("file:")) fs.mkdirSync(path.dirname(databaseUrl.slice("file:".length)), { recursive: true });

const database = createClient({
  url: databaseUrl,
  authToken: process.env.TURSO_AUTH_TOKEN || undefined,
});
let initialization;

function publicUser(user) {
  return {
    id: user.id,
    name: user.name,
    username: user.username,
    bio: user.bio,
    avatarUrl: user.avatarUpdatedAt
      ? `/api/users/${encodeURIComponent(user.id)}/avatar?v=${encodeURIComponent(user.avatarUpdatedAt)}`
      : null,
  };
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
      for (const [name, definition] of [
        ["password_hash", "TEXT"],
        ["avatar_data", "BLOB"],
        ["avatar_type", "TEXT"],
        ["avatar_updated_at", "TEXT"],
      ]) {
        if (!userColumns.rows.some((column) => column.name === name)) {
          await database.execute(`ALTER TABLE users ADD COLUMN ${name} ${definition}`);
        }
      }
      await database.execute("CREATE TABLE IF NOT EXISTS sessions (token_hash TEXT PRIMARY KEY, user_id TEXT NOT NULL, expires_at TEXT NOT NULL, created_at TEXT NOT NULL)");
      await database.execute("CREATE INDEX IF NOT EXISTS sessions_user_id ON sessions(user_id)");
      await database.execute("CREATE TABLE IF NOT EXISTS follows (follower_id TEXT NOT NULL, followed_id TEXT NOT NULL, PRIMARY KEY (follower_id, followed_id))");
      await database.execute("CREATE TABLE IF NOT EXISTS posts (id TEXT PRIMARY KEY, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL, project_id TEXT)");
      const postColumns = await database.execute("PRAGMA table_info(posts)");
      if (!postColumns.rows.some((column) => column.name === "project_id")) {
        await database.execute("ALTER TABLE posts ADD COLUMN project_id TEXT");
      }
      await database.execute("CREATE TABLE IF NOT EXISTS likes (post_id TEXT NOT NULL, user_id TEXT NOT NULL, PRIMARY KEY (post_id, user_id))");
      await database.execute("CREATE TABLE IF NOT EXISTS comments (id TEXT PRIMARY KEY, post_id TEXT NOT NULL, user_id TEXT NOT NULL, text TEXT NOT NULL, created_at TEXT NOT NULL)");
      await database.execute("CREATE TABLE IF NOT EXISTS projects (id TEXT PRIMARY KEY, title TEXT NOT NULL, description TEXT NOT NULL DEFAULT '', user_id TEXT NOT NULL, created_at TEXT NOT NULL, size INTEGER NOT NULL, file_url TEXT NOT NULL, blob_path TEXT NOT NULL, file_data BLOB, featured INTEGER NOT NULL DEFAULT 0)");
      const projectColumns = await database.execute("PRAGMA table_info(projects)");
      if (!projectColumns.rows.some((column) => column.name === "file_data")) {
        await database.execute("ALTER TABLE projects ADD COLUMN file_data BLOB");
      }
      if (!projectColumns.rows.some((column) => column.name === "featured")) {
        await database.execute("ALTER TABLE projects ADD COLUMN featured INTEGER NOT NULL DEFAULT 0");
      }
      await database.execute("CREATE TABLE IF NOT EXISTS app_migrations (name TEXT PRIMARY KEY)");
      const cleanup = await database.execute("SELECT 1 FROM app_migrations WHERE name = 'remove_guest_content'");
      if (!cleanup.rows.length) {
        await database.execute("DELETE FROM comments WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL) OR post_id IN (SELECT id FROM posts WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL))");
        await database.execute("DELETE FROM likes WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL) OR post_id IN (SELECT id FROM posts WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL))");
        await database.execute("DELETE FROM follows WHERE follower_id IN (SELECT id FROM users WHERE password_hash IS NULL) OR followed_id IN (SELECT id FROM users WHERE password_hash IS NULL)");
        await database.execute("DELETE FROM posts WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL)");
        await database.execute("DELETE FROM sessions WHERE user_id IN (SELECT id FROM users WHERE password_hash IS NULL)");
        await database.execute("DELETE FROM users WHERE password_hash IS NULL");
        await database.execute("INSERT OR IGNORE INTO app_migrations (name) VALUES ('remove_guest_content')");
      }
    })().catch((error) => {
      initialization = null;
      throw error;
    });
  }
  await initialization;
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
    sql: "SELECT id, name, username, bio, avatar_updated_at AS avatarUpdatedAt FROM users WHERE id = ?",
    args: [id],
  });
  return account.rows.length ? publicUser(account.rows[0]) : null;
}

async function getAccountByUsername(username) {
  await initDatabase();
  const result = await database.execute({
    sql: "SELECT id, name, username, bio, avatar_updated_at AS avatarUpdatedAt, password_hash AS passwordHash FROM users WHERE username = ?",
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
    sql: `SELECT u.id, u.name, u.username, u.bio, u.avatar_updated_at AS avatarUpdatedAt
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

async function updateUserName(userId, name) {
  await initDatabase();
  await database.execute({ sql: "UPDATE users SET name = ? WHERE id = ?", args: [name, userId] });
  const result = await database.execute({
    sql: "SELECT id, name, username, bio, avatar_updated_at AS avatarUpdatedAt FROM users WHERE id = ?",
    args: [userId],
  });
  return result.rows.length ? publicUser(result.rows[0]) : null;
}

async function getFeed(userId, search = "") {
  await initDatabase();
  const needle = search.toLowerCase();
  const result = await database.execute({
    sql: `SELECT p.id, p.user_id AS userId, p.text, p.created_at AS createdAt,
                 attached.id AS sharedProjectId, attached.title AS sharedProjectTitle,
                 attached.description AS sharedProjectDescription, attached.file_url AS sharedProjectFileUrl,
                 attached_owner.id AS sharedProjectAuthorId,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio,
                 u.avatar_updated_at AS authorAvatarUpdatedAt,
                 (SELECT COUNT(*) FROM likes l WHERE l.post_id = p.id) AS likeCount,
                 EXISTS(SELECT 1 FROM likes l WHERE l.post_id = p.id AND l.user_id = ?) AS liked
          FROM posts p JOIN users u ON u.id = p.user_id
          LEFT JOIN projects attached ON attached.id = p.project_id
          LEFT JOIN users attached_owner ON attached_owner.id = attached.user_id AND attached_owner.password_hash IS NOT NULL
          WHERE u.password_hash IS NOT NULL
            AND (? = '' OR LOWER(p.text || ' ' || u.name || ' ' || u.username) LIKE ?)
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
    author: publicUser({
      id: row.authorId,
      name: row.authorName,
      username: row.authorUsername,
      bio: row.authorBio,
      avatarUpdatedAt: row.authorAvatarUpdatedAt,
    }),
    project: row.sharedProjectAuthorId ? {
      id: row.sharedProjectId,
      title: row.sharedProjectTitle,
      description: row.sharedProjectDescription,
      fileUrl: row.sharedProjectFileUrl,
    } : null,
    comments: [],
  }));
  if (!posts.length) return posts;
  const placeholders = posts.map(() => "?").join(", ");
  const comments = await database.execute({
    sql: `SELECT c.id, c.post_id AS postId, c.text, c.created_at AS createdAt,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio,
                 u.avatar_updated_at AS authorAvatarUpdatedAt
          FROM comments c JOIN users u ON u.id = c.user_id
          WHERE c.post_id IN (${placeholders}) AND u.password_hash IS NOT NULL ORDER BY c.created_at`,
    args: posts.map((post) => post.id),
  });
  const byPost = new Map(posts.map((post) => [post.id, post]));
  for (const comment of comments.rows) {
    byPost.get(comment.postId).comments.push({
      id: comment.id,
      text: comment.text,
      createdAt: comment.createdAt,
      author: publicUser({
        id: comment.authorId,
        name: comment.authorName,
        username: comment.authorUsername,
        bio: comment.authorBio,
        avatarUpdatedAt: comment.authorAvatarUpdatedAt,
      }),
    });
  }
  return posts;
}

async function getPeople(userId = "") {
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT u.id, u.name, u.username, u.bio, u.avatar_updated_at AS avatarUpdatedAt,
                 EXISTS(SELECT 1 FROM follows f WHERE f.follower_id = ? AND f.followed_id = u.id) AS following
          FROM users u WHERE u.password_hash IS NOT NULL AND (? = '' OR u.id != ?) ORDER BY u.name LIMIT 100`,
    args: [userId, userId || "", userId || ""],
  });
  return result.rows.map((row) => ({ ...publicUser(row), following: Boolean(row.following) }));
}

async function createPost(userId, text, projectId = null) {
  await initDatabase();
  if (projectId) {
    const project = await database.execute({
      sql: "SELECT id FROM projects WHERE id = ? AND user_id = ?",
      args: [projectId, userId],
    });
    if (!project.rows.length) return null;
  }
  const post = { id: crypto.randomUUID(), userId, text, projectId, createdAt: new Date().toISOString() };
  await database.execute({
    sql: "INSERT INTO posts (id, user_id, text, created_at, project_id) VALUES (?, ?, ?, ?, ?)",
    args: [post.id, userId, text, post.createdAt, projectId],
  });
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
  const user = await database.execute({ sql: "SELECT id, name, username, bio, avatar_updated_at AS avatarUpdatedAt FROM users WHERE id = ?", args: [userId] });
  return { id: comment.id, text, createdAt: comment.createdAt, author: publicUser(user.rows[0]) };
}

async function updateUserAvatar(userId, avatarData, avatarType) {
  await initDatabase();
  const avatarUpdatedAt = new Date().toISOString();
  await database.execute({
    sql: "UPDATE users SET avatar_data = ?, avatar_type = ?, avatar_updated_at = ? WHERE id = ?",
    args: [avatarData, avatarType, avatarUpdatedAt, userId],
  });
  const result = await database.execute({
    sql: "SELECT id, name, username, bio, avatar_updated_at AS avatarUpdatedAt FROM users WHERE id = ?",
    args: [userId],
  });
  return result.rows.length ? publicUser(result.rows[0]) : null;
}

async function getUserAvatar(userId) {
  await initDatabase();
  const result = await database.execute({
    sql: "SELECT avatar_data AS avatarData, avatar_type AS avatarType FROM users WHERE id = ? AND password_hash IS NOT NULL",
    args: [userId],
  });
  const row = result.rows[0];
  if (!row || row.avatarData === null || row.avatarData === undefined) return null;
  return { data: Buffer.from(row.avatarData), type: row.avatarType };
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
    `SELECT p.id, p.title, p.description, p.created_at AS createdAt, p.size, p.file_url AS fileUrl, p.featured,
            u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio
     FROM projects p JOIN users u ON u.id = p.user_id WHERE u.password_hash IS NOT NULL ORDER BY p.created_at DESC LIMIT 100`,
  );
  return result.rows.map((row) => ({
    id: row.id,
    title: row.title,
    description: row.description,
    createdAt: row.createdAt,
    size: Number(row.size),
    fileUrl: row.fileUrl,
    featured: Boolean(row.featured),
    author: { id: row.authorId, name: row.authorName, username: row.authorUsername, bio: row.authorBio },
  }));
}

async function createProject(project) {
  await initDatabase();
  await database.execute({
    sql: "INSERT INTO projects (id, title, description, user_id, created_at, size, file_url, blob_path, file_data) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    args: [project.id, project.title, project.description, project.userId, project.createdAt, project.size, project.fileUrl, project.blobPath, project.fileData],
  });
  const author = await database.execute({ sql: "SELECT id, name, username, bio FROM users WHERE id = ?", args: [project.userId] });
  return {
    id: project.id,
    title: project.title,
    description: project.description,
    userId: project.userId,
    createdAt: project.createdAt,
    size: project.size,
    fileUrl: project.fileUrl,
    blobPath: project.blobPath,
    featured: false,
    author: publicUser(author.rows[0]),
  };
}

async function getProject(id) {
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT p.id, p.title, p.description, p.created_at AS createdAt, p.size, p.file_url AS fileUrl, p.featured,
                 p.blob_path AS blobPath, p.user_id AS userId,
                 u.id AS authorId, u.name AS authorName, u.username AS authorUsername, u.bio AS authorBio
          FROM projects p JOIN users u ON u.id = p.user_id WHERE p.id = ? AND u.password_hash IS NOT NULL`,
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
    featured: Boolean(row.featured),
    blobPath: row.blobPath,
    userId: row.userId,
    author: { id: row.authorId, name: row.authorName, username: row.authorUsername, bio: row.authorBio },
  };
}

async function updateProject(projectId, userId, title, description, featured) {
  await initDatabase();
  const result = await database.execute({
    sql: "UPDATE projects SET title = ?, description = ?, featured = ? WHERE id = ? AND user_id = ?",
    args: [title, description, Number(featured), projectId, userId],
  });
  if (!result.rowsAffected) return null;
  return getProject(projectId);
}

async function deleteProject(projectId, userId) {
  await initDatabase();
  const result = await database.execute({
    sql: "DELETE FROM projects WHERE id = ? AND user_id = ?",
    args: [projectId, userId],
  });
  if (!result.rowsAffected) return false;
  await database.execute({
    sql: "UPDATE posts SET project_id = NULL WHERE project_id = ?",
    args: [projectId],
  });
  return true;
}

async function getProjectFile(id) {
  await initDatabase();
  const result = await database.execute({
    sql: `SELECT p.file_data AS fileData, p.file_url AS fileUrl FROM projects p
          JOIN users u ON u.id = p.user_id
          WHERE p.id = ? AND u.password_hash IS NOT NULL`,
    args: [id],
  });
  const project = result.rows[0];
  if (!project) return null;
  if (project.fileData !== null && project.fileData !== undefined) return Buffer.from(project.fileData);

  let fileUrl;
  try {
    fileUrl = new URL(project.fileUrl);
  } catch {
    return null;
  }
  if (fileUrl.protocol !== "https:" || !fileUrl.hostname.endsWith(".public.blob.vercel-storage.com")) return null;
  const response = await fetch(fileUrl, { redirect: "error" });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(`Could not retrieve legacy project file (HTTP ${response.status}).`);
  return Buffer.from(await response.arrayBuffer());
}

module.exports = {
  addComment,
  createAccount,
  createPost,
  createProject,
  createSession,
  deleteProject,
  deleteSession,
  getFeed,
  getAccountByUsername,
  getAuthenticatedUser,
  getPeople,
  getProject,
  getProjectFile,
  getUserAvatar,
  initDatabase,
  listProjects,
  publicUser,
  toggleFollow,
  toggleLike,
  updateProject,
  updateUserAvatar,
  updateUserName,
};
