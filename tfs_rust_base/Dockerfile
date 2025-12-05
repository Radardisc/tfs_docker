# TVS Rust Base Image
# Unified runtime base for all Rust services (tvs_node, tfs_http, tfs_visualizer_server)
# Uses rustls (pure Rust TLS) - no OpenSSL dependency required

FROM debian:bookworm-slim

# Install common runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create common non-root user
RUN useradd -m -u 1000 -s /bin/bash appuser && \
    mkdir -p /app /data /logs && \
    chown -R appuser:appuser /app /data /logs

# Set working directory
WORKDIR /app

# Switch to non-root user
USER appuser

# Common environment variables for Rust services
ENV LOG_JSON=true \
    LOG_DISABLE_FILE=false

# Metadata
LABEL maintainer="tfs-team" \
      description="Base image for TFS Rust services with rustls" \
      version="1.0.0" \
      base="debian:bookworm-slim"
