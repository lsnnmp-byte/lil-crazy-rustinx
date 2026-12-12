# RetroOS Website Deployment Guide

This guide explains how to deploy the RetroOS marketing website to Vercel with automatic updates on release.

## 🌐 Quick Deploy to Vercel

### Option 1: One-Click Deploy (Recommended)

[![Deploy with Vercel](https://vercel.com/button)](https://vercel.com/new/clone?repository-url=https%3A%2F%2Fgithub.com%2Fretro-os%2Fretro_os&project-name=retro-os&repository-name=retro-os&demo-title=RetroOS&demo-description=Ultra-lightweight%20Rust%20Linux%20distribution&demo-url=https%3A%2F%2Fretro-os.org)

### Option 2: Manual Vercel CLI

```bash
# Install Vercel CLI
npm install -g vercel@latest

# Login
vercel login

# Deploy from project root
vercel --prod
```

## ⚙️ Vercel Project Configuration

### Project Settings

| Setting | Value |
|---------|-------|
| Framework Preset | Other |
| Build Command | `echo "Static site - no build needed"` |
| Output Directory | `website` |
| Install Command | `echo "No dependencies"` |
| Development Command | `vercel dev` |

### Environment Variables

Add these in Vercel Dashboard → Settings → Environment Variables:

| Name | Value | Environment |
|------|-------|-------------|
| `VERCEL_PROJECT` | `retro-os` | All |
| `VERCEL_ORG` | `your-org-name` | All |

### Custom Domain

1. Go to Settings → Domains
2. Add `retro-os.org` and `www.retro-os.org`
3. Configure DNS:
   - Type: `CNAME`, Name: `@`, Value: `cname.vercel-dns.com`
   - Type: `CNAME`, Name: `www`, Value: `cname.vercel-dns.com`
4. Enable "Automatic HTTPS"

## 🔄 Automatic Deployment on Release

The GitHub Actions workflow (`.github/workflows/build-and-release.yml`) automatically deploys to Vercel when a new release is created.

### Required Secrets

Add these in GitHub Repository Settings → Secrets and variables → Actions:

| Secret | Description | Required |
|--------|-------------|----------|
| `VERCEL_TOKEN` | Vercel access token | Yes |
| `VERCEL_ORG` | Vercel organization name | Yes |
| `VERCEL_PROJECT` | Vercel project name | Yes |
| `DISCORD_WEBHOOK` | Discord webhook URL | No |
| `MATRIX_WEBHOOK` | Matrix webhook URL | No |

### Get Vercel Token

1. Go to https://vercel.com/account/tokens
2. Create new token with "Full Access"
3. Copy and add as `VERCEL_TOKEN` secret

### Get Vercel Org/Project IDs

```bash
# After first deploy, get IDs
vercel inspect <deployment-url> --token=<token>
```

Or find in Vercel Dashboard → Settings → General

## 📁 Website Structure

```
website/
├── index.html          # Main landing page
├── favicon.svg         # SVG favicon
├── favicon-32.png      # 32x32 PNG (generate from SVG)
├── favicon-16.png      # 16x16 PNG
├── apple-touch-icon.png # 180x180 PNG
└── og-image.png        # 1200x630 Open Graph image
```

### Generate Favicon Variants

```bash
# Install imagemagick
sudo apt-get install imagemagick

# Generate PNG variants
convert website/favicon.svg -resize 32x32 website/favicon-32.png
convert website/favicon.svg -resize 16x16 website/favicon-16.png
convert website/favicon.svg -resize 180x180 website/apple-touch-icon.png

# Generate OG image (1200x630)
convert website/favicon.svg -resize 1200x630 -background "#1e1e2e" -gravity center -extent 1200x630 website/og-image.png
```

## 🔧 Vercel Configuration (vercel.json)

The `vercel.json` in project root configures:

- Static file serving from `website/`
- Security headers (CSP, HSTS, etc.)
- Clean URLs (no `.html` extension)
- Cache control for assets
- GitHub integration for auto-deploy

## 🚀 Deploy Workflow

### Automatic (on Release)

1. Push tag: `git tag v0.1.0 && git push origin v0.1.0`
2. GitHub Actions builds ISO, creates release
3. Workflow updates `index.html` with new version/size
4. Deploys to Vercel production
5. Invalidates Vercel cache

### Manual Deploy

```bash
# Deploy preview
vercel

# Deploy production
vercel --prod

# Deploy specific directory
vercel --prod website
```

### Preview Deployments

Every PR gets a preview deployment:
- URL format: `https://retro-os-git-<branch>-<org>.vercel.app`
- Automatic on PR open/update
- Comment with preview URL on PR

## 📊 Analytics

### Vercel Analytics

Enable in Vercel Dashboard → Analytics:
- Page views
- Unique visitors
- Top pages
- Referrers
- Geographic data
- No cookies, GDPR compliant

### Custom Events (Optional)

Add to `index.html` for download tracking:

```javascript
// Track download clicks
document.querySelectorAll('.download-btn').forEach(btn => {
  btn.addEventListener('click', () => {
    if (window.va) {
      window.va('track', 'download', {
        type: btn.dataset.type,
        version: RELEASE_INFO.version
      });
    }
  });
});
```

## 🔒 Security Headers

The `vercel.json` includes:

```
Content-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; font-src 'self' https://fonts.gstatic.com; img-src 'self' data: https:; connect-src 'self' https://github.com https://api.github.com;
X-Content-Type-Options: nosniff
X-Frame-Options: DENY
X-XSS-Protection: 1; mode=block
Referrer-Policy: strict-origin-when-cross-origin
```

## 🔄 Cache Invalidation

On new release, the workflow:
1. Updates `index.html` with new version/checksums
2. Deploys to Vercel (creates new deployment)
3. Vercel automatically serves new version
4. Old deployments remain accessible via deployment URL

To manually invalidate:
```bash
vercel purge-cache --token=$VERCEL_TOKEN
```

## 🐛 Troubleshooting

### Build Fails

| Error | Solution |
|-------|----------|
| "Build failed" | Check Vercel build logs; ensure `website/` exists |
| "404 on refresh" | Ensure `cleanUrls: true` in vercel.json |
| "CORS error" | Check CSP headers in vercel.json |
| "Font not loading" | Verify `font-src` in CSP includes `https://fonts.gstatic.com` |

### Domain Issues

| Issue | Solution |
|-------|----------|
| "Domain not verified" | Check DNS propagation (up to 48h) |
| "SSL certificate error" | Wait for Let's Encrypt provisioning |
| "www redirect loop" | Ensure both `@` and `www` CNAMEs point to `cname.vercel-dns.com` |

### Performance

- Enable Vercel Edge Functions for dynamic content
- Use `vercel-edge` for API routes
- Enable Brotli compression (automatic)
- Use `Cache-Control` headers for static assets

## 📈 Monitoring

### Vercel Dashboard

Monitor:
- **Functions**: Invocation count, duration, errors
- **Bandwidth**: Data transfer, cache hit ratio
- **Performance**: Core Web Vitals (LCP, FID, CLS)
- **Logs**: Real-time function logs

### Uptime Monitoring

Add uptime checks:
- https://uptimerobot.com
- https://betteruptime.com
- https://statuscake.com

Check endpoint: `https://retro-os.org/`

## 📝 Maintenance

### Update Process

1. Create release tag: `git tag v0.1.1 && git push origin v0.1.1`
2. GitHub Actions builds and releases
3. Website auto-updates with new version
4. Verify at `https://retro-os.org`

### Rollback

```bash
# Rollback to previous deployment
vercel rollback <deployment-url> --token=$VERCEL_TOKEN

# Or promote old deployment
vercel promote <deployment-url> --token=$VERCEL_TOKEN
```

### Backup

- Vercel deployments are immutable and retained
- Export DNS records regularly
- Keep Vercel token secure (rotate periodically)

## 📞 Support

- **Vercel Docs**: https://vercel.com/docs
- **Vercel Community**: https://github.com/vercel/vercel/discussions
- **RetroOS Issues**: https://github.com/retro-os/retro_os/issues