# Gather + Scratch Studio

A social app and public Scratch 3 project library. Visitors can post, follow people, and upload valid `.sb3` files as guests or by creating an account. Guest identities are specific to a browser and are not verified accounts.

Accounts use a unique username (3–16 letters, numbers, or underscores) and password (8–128 characters). Passwords are stored as scrypt hashes, and sign-ins use an HTTP-only session cookie. Guests can still use the app without an account.

The database is **LibSQL**, an open-source SQLite-compatible database. Local development uses a SQLite file. Vercel deployments should use a hosted LibSQL/Turso database. Scratch project files are stored in a public Vercel Blob store so they remain available after the Codespace closes.

## Run in a Codespace

```sh
npm install
npm run dev
```

Open the forwarded port **4173**. The app creates `data/gather.db` and stores local uploads in `data/projects/`. Existing `social-data.json` content is copied into SQLite on first database initialization; the JSON file is left untouched.

The local `.env` file is loaded by `npm run dev` and `npm start`. Leave its Turso values blank to use local SQLite, or fill them with fresh hosted database credentials.

## Deploy to Vercel

1. Import this repository into your Vercel project or run `npx vercel` from the terminal.
2. Create and connect a **public Vercel Blob store**. The app uses it for shared `.sb3` files.
3. Create a hosted LibSQL database and set `TURSO_DATABASE_URL` and `TURSO_AUTH_TOKEN` in the Vercel project environment variables. A local file URL works for development, but not for persistent Vercel deployments.
4. Deploy/redeploy the project. Its feed and project catalogue are stored in LibSQL; uploaded project files are stored in Blob.

Vercel deployment and managed storage still require the appropriate provider accounts and environment configuration. Uploads are public and limited to 4 MB; only share projects you have permission to publish.

The project player and block editor are provided by TurboWarp. The editor opens the original Scratch project so people can inspect its blocks.
