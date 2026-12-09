# Speedster

A small Windows desktop app that measures your download and upload speed, latency and jitter against free public test servers, then keeps a local history of every result.

## Stack

- Tauri v2 (Rust backend, all transfers run natively)
- Vue 3 + TypeScript + Vite
- Tailwind CSS v4
- Cloudflare (`speed.cloudflare.com`) as the primary provider, LibreSpeed public servers as an automatic fallback
- `tauri-plugin-updater` for signed updates from GitHub Releases

## Features

- One-click test: latency, download (~8 s) and upload (~8 s) with a live dial
- Download and upload in Mbps/Gbps, ping and jitter in milliseconds
- WAN IP address and the test server that was used (e.g. `Miami (MIA)`)
- Local history with a configurable size (10 to 1000 results, oldest dropped first)
- Automatic tests with a custom interval in seconds, minutes, hours or days; the shortest allowed gap is 60 seconds so the free test endpoints are not abused
- Background auto-update from GitHub Releases, with its own check interval
- Optional start on sign-in, registered for the current user without administrator rights
- Light and dark themes, accent color, font family and text size settings, Ctrl + wheel zoom
- Copy the WAN IP or a one-line result summary
- No telemetry; only test traffic and the server lookup leave the machine

## Providers

- **Cloudflare** `speed.cloudflare.com` — primary. `__down` for download, `__up` for upload, `meta` for the WAN IP and edge location.
- **LibreSpeed** — fallback. The server list is fetched from `librespeed.org/backend-servers/servers.json`, latency-probed, and the closest responding server is used (`garbage.php`, `empty.php`).

Data ceilings keep one test under roughly 420 MB: 300 MB download, 120 MB upload.

## Development

```bash
npm install
npm run tauri dev
```

The Vite dev server listens on `127.0.0.1:36000`.

## Build

Windows:

```bash
npm run tauri build
```

- Installer: `src-tauri/target/release/bundle/nsis/Speedster_1.0.1_x64-setup.exe`
- Portable: `src-tauri/target/release/speedster.exe`

macOS (universal, run on macOS):

```bash
rustup target add aarch64-apple-darwin x86_64-apple-darwin
npm run tauri build -- --target universal-apple-darwin --bundles dmg
```

Linux (run on Linux):

```bash
npm run tauri build -- --bundles appimage,deb
```

The `Release` GitHub Actions workflow builds the macOS and Linux packages on native runners, attaches them to the same GitHub Release when a `v*` tag is pushed, and writes `latest.json` for the in-app updater.

Auto-update artifacts are signed. Generate the keypair once and keep the private key out of the repository:

```bash
npx tauri signer generate -w .keys/speedster.key
```

Then export `TAURI_SIGNING_PRIVATE_KEY` (the file contents) before `npm run tauri build`, and store the same value as the `TAURI_SIGNING_PRIVATE_KEY` GitHub Actions secret. See `.env.example`.

Builds are unsigned by a Windows code-signing certificate; macOS users must approve the app on first launch.
