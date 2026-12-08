# Speedster

A small Windows desktop app that measures your download and upload speed, latency and jitter against free public test servers, then keeps a local history of every result.

## Stack

- Tauri v2 (Rust backend, all transfers run natively)
- Vue 3 + TypeScript + Vite
- Tailwind CSS v4
- Cloudflare (`speed.cloudflare.com`) as the primary provider, LibreSpeed public servers as an automatic fallback
- Light and dark themes, accent color, font family and text size settings, Ctrl + mouse wheel zoom

## Features

- One-click test: latency, download (~8 s) and upload (~8 s) with a live dial
- Download and upload in Mbps/Gbps, ping and jitter in milliseconds
- WAN IP address and the test server that was used (e.g. `Miami (MIA)`)
- Local history of the last 50 tests, stored in the app data folder
- Optional automatic test every 15, 30, 60 or 120 minutes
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

The `Release` GitHub Actions workflow builds the macOS and Linux packages on native runners and attaches them to the same GitHub Release when a `v*` tag is pushed. Builds are unsigned; macOS users must approve the app on first launch.
