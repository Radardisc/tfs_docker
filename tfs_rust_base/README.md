# TVS Rust Base Image

Unified base image for all TVS Rust services using pure Rust TLS (rustls).

## Features

- **Base**: Debian Bookworm Slim
- **TLS**: rustls (no OpenSSL dependency)
- **User**: Non-root `appuser` (UID 1000)
- **Directories**: `/app`, `/data`, `/logs` (owned by appuser)

## Build

```bash
docker build -t tvs_rust_base:latest ./tvs_rust_base/
```

## Usage

All Rust service Dockerfiles can inherit from this base:

```dockerfile
FROM tvs_rust_base:latest

# Copy pre-built binary
COPY --chown=appuser:appuser target/release/your_service /app/your_service

# Service-specific config
EXPOSE 8080
CMD ["/app/your_service"]
```

## Services Using This Base

- `tvs_node` - Transaction Voting Service node
- `tfs_http` - TFS HTTP API server
- `tfs_visualizer_server` - Visualizer server

## No OpenSSL Required

This image uses rustls for TLS, which is pure Rust and doesn't require OpenSSL libraries at runtime. This means:

- Smaller image size
- No OpenSSL version conflicts
- Works on any host machine (Ubuntu 20.04, 22.04, 24.04, etc.)
- Simpler dependency management

## Building Rust Binaries

Make sure your Cargo.toml uses rustls:

```toml
[dependencies]
reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json"] }
```

Then build locally:

```bash
cargo build --release
```

The resulting binaries will NOT depend on OpenSSL and will work in this base image.
