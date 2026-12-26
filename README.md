<div align="center">

# p1mo.dev

### A portfolio with an engineering mindset.

**Rust-powered. Thoughtfully built. Focused on the work.** A living showcase of projects, experiments, and open-source work — brought together by a purpose-built web application.

<p>
  <a href="https://p1mo.dev"><img src="https://img.shields.io/badge/EXPLORE-p1mo.dev-416ed8?style=for-the-badge" alt="Explore p1mo.dev"></a>
  <a href="https://github.com/p1mo/p1mo.dev"><img src="https://img.shields.io/badge/SOURCE-GitHub-181717?style=for-the-badge&logo=github" alt="Source code on GitHub"></a>
</p>

<p>
  <img src="https://img.shields.io/badge/Rust-Edition%202024-orange?style=flat-square&logo=rust" alt="Rust 2024">
  <img src="https://img.shields.io/badge/Salvo-1.3-416ed8?style=flat-square" alt="Salvo 1.3">
  <img src="https://img.shields.io/badge/Vite-8-646cff?style=flat-square&logo=vite" alt="Vite 8">
  <img src="https://img.shields.io/badge/License-Apache--2.0-blue?style=flat-square" alt="Apache 2.0 license">
  <img src="https://img.shields.io/github/last-commit/p1mo/p1mo.dev?style=flat-square" alt="Last commit">
</p>

</div>

---

## About

**p1mo.dev** is the personal portfolio and full-stack web application of [p1mo](https://github.com/p1mo). It is built to present more than a collection of links: it brings together projects, development history, technical interests, curated references, and automatically refreshed open-source statistics in one cohesive experience.

The application pairs a **Rust-powered server** with a lightweight frontend toolchain. Its content and assets are structured, its repository metrics are persisted in SQLite, and its pages are rendered and served by the application itself.

The guiding idea is straightforward: keep the experience focused, the architecture understandable, and the implementation intentional.

<p align="center">
  <a href="https://p1mo.dev"><strong>Visit the live portfolio →</strong></a>
</p>

## Inside the portfolio

| Section | What it covers |
| --- | --- |
| **Home** | Introduction, professional focus, skills, and ways to get in touch. |
| **Projects** | Selected projects, descriptions, links, and development details. |
| **History** | A timeline of programming, experiments, and milestones. |
| **GitHub** | Open-source repositories, project links, development information, and GitHub statistics. |

## Engineering highlights

- **Rust application server** — an asynchronous web application built on [Salvo](https://salvo.rs/), with [sawe](https://crates.io/crates/sawe) providing a dedicated toolkit built specifically for developing applications on top of Salvo.
- **Server-rendered pages** — Handlebars templates are managed through the `sawe` template layer.
- **Structured portfolio content** — JSON-backed content and application resources are loaded through dedicated modules.
- **Embedded frontend assets** — Vite builds the client assets into `temp/app`; the Rust application embeds the generated assets, templates, and logos.
- **SQLite persistence** — a local SQLite database stores GitHub repository, commit, and language information. Migrations are applied during startup.
- **Automated GitHub synchronisation** — configured GitHub accounts are synchronised on startup and then hourly.
- **Rate-limit-aware API access** — the GitHub client reads rate-limit headers, handles `403` and `429` responses with backoff, and supports authenticated requests through `GITHUB_TOKEN`.
- **Production-oriented server setup** — automatic Let's Encrypt certificates, panic handling, compression and rate-limiter support, logging, and graceful shutdown through the server layer.
- **SEO essentials** — the sitemap is generated from the application router and `robots.txt` is served by the application.
- **Optional secondary service** — a separate `parker` listener can be enabled in the runtime configuration.

## Technology

The project is split into a Rust backend and a small frontend build pipeline.

### Backend

| Area | Technology | Role |
| --- | --- | --- |
| Language | [Rust](https://www.rust-lang.org/) · Edition 2024 | Application and server-side logic. |
| HTTP server | [Salvo](https://salvo.rs/) | Routing, handlers, and HTTP middleware. |
| Salvo application toolkit | [`sawe`](https://crates.io/crates/sawe) · [docs](https://docs.rs/sawe/latest/sawe/) | A toolkit for the Salvo web framework, adding reusable application-level building blocks such as server setup, templates, database integration, embedded resources, and convenient re-exports. |
| Async runtime | [Tokio](https://tokio.rs/) | Asynchronous tasks and periodic background synchronisation, accessed through `sawe`. |
| Templates | [Handlebars](https://handlebarsjs.com/) | Server-side templates, exposed through `sawe`. |
| Database | [SQLite](https://www.sqlite.org/) via [SQLx](https://github.com/launchbadge/sqlx) | Persistent repository and language metrics, accessed through `sawe`. |
| HTTP client | [Reqwest](https://docs.rs/reqwest/latest/reqwest/) | GitHub REST API requests. |
| Serialization | [Serde](https://serde.rs/) and JSON | Configuration, structured data, and API responses. |
| Logging | [Tracing](https://tracing.rs/) | Structured application logging and diagnostics. |

### Frontend

| Package | Version requirement | Role |
| --- | ---: | --- |
| [Vite](https://www.npmjs.com/package/vite) | `^8.3.4` | Frontend development server and production asset build. |
| [TypeScript](https://www.npmjs.com/package/typescript) | `7.0.2` | Typed client-side code and build-time checking. |
| [Tailwind CSS](https://www.npmjs.com/package/tailwindcss) | `^4.3.3` | Utility-first styling. |
| [Tailwind Vite plugin](https://www.npmjs.com/package/@tailwindcss/vite) | `^4.3.3` | Tailwind CSS integration with Vite. |
| HTML | — | Semantic page and template structure. |

The frontend package versions and scripts are defined in [`app/package.json`](app/package.json). The Vite configuration emits production assets into `temp/app`.

## Rust dependencies

These are the direct dependencies declared in [`Cargo.toml`](Cargo.toml). Each crate name links to its crates.io page; the documentation links open its docs.rs reference.

### Application, server, and data

| Crate | Version requirement | Used for |
| --- | ---: | --- |
| [`salvo`](https://crates.io/crates/salvo) · [docs](https://docs.rs/salvo/latest/salvo/) | `1.3.0` | HTTP server framework. Enabled features: `catch-panic`, `compression`, `rate-limiter`, and `proxy`. |
| [`sawe`](https://crates.io/crates/sawe) · [docs](https://docs.rs/sawe/latest/sawe/) | `0.1.16` | Toolkit for the Salvo web framework, providing higher-level application building blocks. The application enables `all` and `db-sqlite`; it is also used as a build dependency with `templates-build`. |
| [`serde`](https://crates.io/crates/serde) · [docs](https://docs.rs/serde/latest/serde/) | `1.0.230` | Serialization and deserialization. |
| [`serde_json`](https://crates.io/crates/serde_json) · [docs](https://docs.rs/serde_json/latest/serde_json/) | `1.0.152` | JSON parsing and generation. |
| [`schemars`](https://crates.io/crates/schemars) · [docs](https://docs.rs/schemars/latest/schemars/) | `1.2.2` | JSON Schema support. |
| [`reqwest`](https://crates.io/crates/reqwest) · [docs](https://docs.rs/reqwest/latest/reqwest/) | `0.13.5` | Asynchronous HTTP client. Enabled features: `json`, `stream`, `socks`, `rustls`, `zstd`, `gzip`, `brotli`, and `deflate`. |
| [`url`](https://crates.io/crates/url) · [docs](https://docs.rs/url/latest/url/) | `2.5.9` | URL parsing and handling. |
| [`time`](https://crates.io/crates/time) · [docs](https://docs.rs/time/latest/time/) | `0.3.55` | Time and timestamp handling. |

### Errors, diagnostics, and utilities

| Crate | Version requirement | Used for |
| --- | ---: | --- |
| [`anyhow`](https://crates.io/crates/anyhow) · [docs](https://docs.rs/anyhow/latest/anyhow/) | `1.0.105` | Application error context and propagation. |
| [`thiserror`](https://crates.io/crates/thiserror) · [docs](https://docs.rs/thiserror/latest/thiserror/) | `2.0.24` | Typed error definitions. |
| [`tracing`](https://crates.io/crates/tracing) · [docs](https://docs.rs/tracing/latest/tracing/) | `0.1.45` | Structured diagnostics and instrumentation. |
| [`tracing-subscriber`](https://crates.io/crates/tracing-subscriber) · [docs](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/) | `0.3.24` | Subscriber formatting and configurable log-level output. Enabled features: `env-filter` and `fmt`. |
| [`base64`](https://crates.io/crates/base64) · [docs](https://docs.rs/base64/latest/base64/) | `0.23.1` | Base64 encoding and decoding. |
| [`regex`](https://crates.io/crates/regex) · [docs](https://docs.rs/regex/latest/regex/) | `1.13.2` | Regular-expression matching. |
| [`globset`](https://crates.io/crates/globset) · [docs](https://docs.rs/globset/latest/globset/) | `0.4.22` | Glob-pattern matching. |
| [`mime_guess`](https://crates.io/crates/mime_guess) · [docs](https://docs.rs/mime_guess/latest/mime_guess/) | `2.0.5` | MIME-type detection. |
| [`ufs`](https://crates.io/crates/ufs) · [docs](https://docs.rs/ufs/latest/ufs/) | `0.2.0` | Filesystem and resource handling. Default features are disabled in this project. |

> **A note on the dependency graph:** Tokio, SQLx, and Handlebars are used through `sawe`'s public re-exports and feature-gated modules. They are not listed as separate direct dependencies in this project's `Cargo.toml`.

### First-party Rust crates

The application also uses crates from the same development ecosystem:

- [`sawe`](https://crates.io/crates/sawe) — a toolkit for [Salvo](https://salvo.rs/), designed to make building Salvo applications easier by bringing together reusable server functionality, template integration, database support, embedded resources, and other application-level utilities.
- [`ufs`](https://crates.io/crates/ufs) — the resource and filesystem layer used by the application and the `sawe` ecosystem.

## Architecture & data flow

Two connected paths power the site: **request delivery** renders the portfolio, while a **scheduled GitHub pipeline** refreshes the open-source metrics shown on the GitHub page. The diagram is a self-contained SVG with restrained, animated data markers — no glow, blur, JavaScript, or external assets.

<p align="center">
  <a href=".github/images/architecture.svg"><img src=".github/images/architecture.svg" alt="p1mo.dev system architecture: Salvo and sawe request handling, embedded portfolio content and assets, and the GitHub metrics pipeline backed by SQLite" width="100%"></a>
</p>

<p align="center"><sub>System architecture · animated data flow · <a href=".github/images/architecture.svg">open the full-resolution SVG</a></sub></p>

### GitHub statistics pipeline

The background synchroniser reads the GitHub owners from `config.json` and performs an initial sync when the application starts. It then repeats the sync hourly.

For each configured owner, it collects repository metadata, commit totals, and language byte counts. Repository and language records are stored in SQLite, while aggregate totals are calculated for the GitHub statistics view. Language data is refreshed when a repository is new or its tracked star/fork values have changed.

Set `GITHUB_TOKEN` to use authenticated GitHub API requests and increase the available rate limit. The application can run without a token, but unauthenticated API limits are lower.

## Getting started

### Requirements

- A Rust toolchain that supports **Edition 2024**.
- [Bun](https://bun.sh/) for frontend dependencies, scripts, and the development server.
- Git.

### 1. Clone the repository

```bash
git clone https://github.com/p1mo/p1mo.dev.git
cd p1mo.dev
```

### 2. Build the frontend

```bash
cd app
bun install
bun run build
cd ..
```

Vite writes the production output to `temp/app`, which is consumed by the Rust application.

For frontend development, run the Vite development server from `app`:

```bash
cd app
bun run dev
```

### 3. Build the Rust application

```bash
cargo build --release
```

The release executable is created at:

```text
target/release/p1mo_dev
```

The repository's [`build.rs`](build.rs) also runs the `sawe` build helper during the Cargo build. `sawe` is a toolkit for Salvo; it complements the framework with higher-level building blocks used throughout this application.

### 4. Configure and run

The application loads `config.json` from the current working directory by default. Override the location with `P1MO_CONFIG`.

```bash
P1MO_CONFIG=./config.json P1MO_LOG_LEVEL=info ./target/release/p1mo_dev
```

On Windows PowerShell:

```powershell
$env:P1MO_CONFIG = ".\config.json"
$env:P1MO_LOG_LEVEL = "info"
.\target\release\p1mo_dev.exe
```

## Configuration

The configuration is deserialized into the structures in [`src/config.rs`](src/config.rs). It defines the main listener, the ACME settings for the certificates, an optional secondary `parker` listener, and the GitHub accounts to synchronise.

Example:

```json
{
  "host": "127.0.0.1",
  "port": 2222,
  "acme": {
    "email": "you@example.com",
    "cache_path": "temp/acme",
    "staging": false
  },
  "parker": null,
  "github": [
    "p1mo"
  ],
  "domains": [
    ["p1mo.dev", "http://127.0.0.1:2222"]
  ]
}
```

### Environment variables

| Variable | Purpose | Default / behavior |
| --- | --- | --- |
| `P1MO_CONFIG` | Path to the runtime JSON configuration. | `config.json` in the working directory. |
| `P1MO_LOG_LEVEL` | Maximum log level. Accepted values: `info`, `debug`, `error`, `trace`. | `info` |
| `GITHUB_TOKEN` | Optional GitHub token for authenticated REST API requests. | Unauthenticated requests when unset. |

> Keep access tokens and the certificate cache out of version control. Provide secrets through your process environment or service manager.

## Data and generated files

| Path | Purpose |
| --- | --- |
| `src/` | Rust application, routes, GitHub synchronisation, configuration, and supporting modules. |
| `app/` | Frontend source, Vite configuration, templates, logos, and static resources. |
| `database/` | Structured portfolio data embedded by the application. |
| `_migrations/` | SQLite schema migrations. |
| `temp/app/` | Generated Vite output consumed and embedded by the Rust application. |
| `temp/p1mo.db` | Local SQLite database created by the application. |
| `Cargo.toml` | Rust package metadata, direct dependencies, and feature flags. |
| `build.rs` | Build-time integration with `sawe`. |
| `config.json` | Runtime server, ACME, and GitHub configuration. |
| `p1mo_dev.service` | Example systemd service unit. |

The `temp/` directory contains generated assets and runtime database files. Ensure it is writable by the application user in production and do not treat it as source content.

## Deployment

A systemd unit is included in [`p1mo_dev.service`](p1mo_dev.service). It provides a starting point for running the release binary as a dedicated service user.

The checked-in unit uses `/opt/p1modev` as its working directory and restricts writable access to `/opt/p1modev/temp`. Adjust the user, group, binary path, configuration, and permissions for your deployment before enabling it.

A typical deployment flow:

1. Build the frontend and Rust release binary.
2. Copy the executable and runtime configuration to the server.
3. Point the proxied domains at the server and keep ports 80 and 443 reachable.
4. Ensure the application can write to its `temp/` directory.
5. Install and enable the adjusted systemd unit.

The built-in reverse proxy listens on ports 80 and 443 and manages the certificates through `acme`. Each entry in `domains` is a domain and the address it is forwarded to. The main server is configured through `host` and `port` and speaks plain HTTP, so keep it on a loopback address. The optional `parker` configuration starts a second listener with its own host and port.

In development (`cargo run`) no certificates are requested and the reverse proxy stays off. Both listeners serve HTTPS with self-signed certificates that are created in `tls/web` and `tls/park`. Release builds use `acme`.

## Contributing

Ideas, bug reports, and improvements are welcome through [GitHub Issues](https://github.com/p1mo/p1mo.dev/issues). For larger changes, opening an issue first helps align on the direction before implementation.

## License

This project is distributed under the **Apache License 2.0**. See [`LICENSE`](LICENSE) for the full license text.

---

<div align="center">

**Built with intention. Powered by Rust.**

[Website](https://p1mo.dev) · [GitHub](https://github.com/p1mo) · [Repository](https://github.com/p1mo/p1mo.dev)

</div>
