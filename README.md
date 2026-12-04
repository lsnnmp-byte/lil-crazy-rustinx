# Scratch Community

A social app and public Scratch 3 project library. Anyone can browse public posts and Scratch projects. An account is required to post, follow, comment, or upload a project.

Accounts use a unique username (3–16 letters, numbers, or underscores) and password (8–128 characters). Passwords are stored as scrypt hashes, and sign-ins use an HTTP-only session cookie. Existing guest accounts and their posts are removed during the one-time database migration.

The database is **LibSQL**, an open-source SQLite-compatible database. Local development uses a SQLite file, and Vercel deployments use a hosted LibSQL/Turso database. Scratch project files are stored as database BLOBs, so no separate file-storage service is required.

## Run in a Codespace

```sh
npm install
npm run dev
```

Open the forwarded port **4173**. The app creates `data/gather.db`; uploaded projects are stored in the database.

The local `.env` file is loaded by `npm run dev` and `npm start`. Leave its Turso values blank to use local SQLite, or fill them with fresh hosted database credentials.

## Deploy to Vercel

1. Import this repository into your Vercel project or run `npx vercel` from the terminal.
2. Create a hosted LibSQL database and set `TURSO_DATABASE_URL` and `TURSO_AUTH_TOKEN` in the Vercel project environment variables. A local file URL works for development, but not for persistent Vercel deployments.
3. Deploy/redeploy the project. The feed, project catalogue, and uploaded project files are stored in LibSQL.

Vercel deployment and the hosted database still require the appropriate provider accounts and environment configuration. Uploads are public and limited to 4 MB; only share projects you have permission to publish.

The project player and block editor are provided by TurboWarp. The editor opens the original Scratch project so people can inspect its blocks.

Creators can attach their own uploaded projects to posts, edit project names and descriptions, and feature projects on Home and Explore.

Members can add a PNG, JPEG, or WebP profile picture up to 2 MB from the profile dialog. Profile pictures are stored in LibSQL alongside account data.
