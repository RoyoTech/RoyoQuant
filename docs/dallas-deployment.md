# Dallas Dedicated Host Deployment Blueprint

> **Status:** Blueprint prepared — **not deployed automatically** until the owner confirms target host authorization, port allocation, and resource limits.

RoyoQuant is compiled as a single lightweight Rust binary (`royoquant-server`) plus static compiled frontend assets (`web/dist`). On a dedicated Linux server (e.g., `dallas-node1`, Ryzen 9 7950X / 128 GB RAM):

## Resource Footprint
- Idle RAM: ~25–50 MB
- Peak Research Cycle (parallel walk-forward + CSCV PBO): < 300 MB RAM, bounded CPU
- Disk: < 100 MB (binary + UI + cached market series + JSONL ledger)

## Build & Run (Linux)
```bash
# Build frontend
cd web && npm ci && npm run build && cd ..

# Build Rust release binary
cargo build --release -p royoquant-server

# Run isolated on loopback behind reverse proxy / Cloudflare Tunnel
export ROYOQUANT_BIND=127.0.0.1:8787
export ROYOQUANT_DATA_DIR=/opt/royoquant/data
export ROYOQUANT_WEB_DIR=/opt/royoquant/web/dist
export ROYOQUANT_LIVE_DATA=true
./target/release/royoquant-server
```

## Security Guidelines
- Bind strictly to `127.0.0.1` and expose via **Cloudflare Tunnel + Zero Trust Access** (never open public ports directly).
- Keep `/opt/royoquant/data` backed up and excluded from public Git commits.
- Never store live broker credentials or private wallet keys on the research node.
