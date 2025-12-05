# Docker Tests Migration

## Summary

Moved Docker integration tests from `tfs_http/tests/` to a new dedicated crate `tfs_docker_tests/`.

## What Was Moved

### Files Moved

From `tfs_http/tests/` → `tfs_docker_tests/tests/`:

1. **`http_docker_simple_join_grid.rs`** → **`docker_compose_tests.rs`** (moved)
   - Main Docker integration test file
   - Contains all Docker Compose cluster tests
   - 795 lines of test code
   - References shared utilities from `tfs_http/tests/` via `#[path]`

From `tfs_http/` → `tfs_docker_tests/`:

2. **`docker-compose.local.2.yml`** (copied)
   - 2-node Docker Compose configuration

3. **`docker-compose.local.20.yml`** (copied)
   - 20-node Docker Compose configuration

### Files Referenced (Not Duplicated)

These files remain in `tfs_http/tests/` and are referenced by `tfs_docker_tests`:

- `http_simple_join_grid_protocol.rs` - HTTP protocol utilities
- `http_node_cluster.rs` - HTTP cluster management
- `http_app_interface/` - HTTP application interface
- `middleware_configs.rs` - Middleware configuration

**Why not duplicate?** To avoid maintenance issues and keep a single source of truth for shared test utilities.

### Files Created

- `tfs_docker_tests/Cargo.toml` - New crate manifest
- `tfs_docker_tests/README.md` - Documentation
- `tfs_docker_tests/MIGRATION.md` - This file

## Project Structure

```
tfs_docker_tests/
├── Cargo.toml                              # Test-only crate
├── README.md                               # Usage guide
├── MIGRATION.md                            # This file
└── tests/
    ├── docker_compose_tests.rs             # Main Docker tests (795 lines)
    ├── http_simple_join_grid_protocol.rs   # HTTP protocol utility
    └── http_node_cluster.rs                # HTTP cluster management
```

## Why This Change?

### Benefits

1. **Clearer Organization**
   - Docker tests are clearly separated from HTTP unit tests
   - Easy to identify which tests require Docker

2. **Better IDE Support**
   - Test runner shows Docker tests as separate project
   - Can run/debug Docker tests independently

3. **Dependency Isolation**
   - Docker-specific dependencies (serde_yaml, etc.) isolated to this crate
   - Main `tfs_http` crate stays leaner

4. **Selective Testing**
   - Can run Docker tests separately: `cargo test -p tfs_docker_tests`
   - Can skip Docker tests easily in CI/CD

5. **Documentation**
   - Dedicated README explains Docker test setup
   - Clear prerequisites and troubleshooting guide

## Running Tests

### Before Migration

```bash
cd tfs_http
cargo test http_docker_simple_join_grid -- --ignored
```

### After Migration

```bash
# Run all Docker tests
cargo test -p tfs_docker_tests -- --ignored

# Run specific test
cargo test -p tfs_docker_tests test_connect_2_nodes -- --ignored

# List available tests
cargo test -p tfs_docker_tests --list
```

## Import Changes

### Before (in tfs_http/tests/http_docker_simple_join_grid.rs)

```rust
#[path = "./http_simple_join_grid_protocol.rs"]
mod http_simple_join_grid_protocol;

#[path = "./http_node_cluster.rs"]
mod http_node_cluster;
```

### After (in tfs_docker_tests/tests/docker_compose_tests.rs)

```rust
// Import helper modules from tfs_http/tests (shared utilities)
#[path = "../../tfs_http/tests/http_simple_join_grid_protocol.rs"]
mod http_simple_join_grid_protocol;

#[path = "../../tfs_http/tests/http_node_cluster.rs"]
mod http_node_cluster;
```

**Key difference:** References original files in `tfs_http/tests/` to avoid duplication.

## Dependencies

The new `tfs_docker_tests` crate depends on:

- `tfs` - Core TFS library
- `tfs_http` - HTTP server and client
- `tfs_node_cluster` - Test cluster utilities
- `reqwest` - HTTP client (with rustls)
- `serde`, `serde_json`, `serde_yaml` - Serialization
- `tokio` - Async runtime
- `uuid` - UUID handling

## Available Tests

### 2-Node Tests
- `test_parse_docker_compose_2_nodes`
- `test_verify_2_docker_nodes_accessible`
- `test_connect_2_nodes`
- `test_connect_2_docker_nodes_with_protocol_and_visualizer`

### 20-Node Tests
- `test_parse_docker_compose`
- `test_verify_docker_nodes_accessible`
- `test_connect_single_node_to_icn`
- `test_connect_first_5_nodes_to_icn`
- `test_connect_all_20_nodes_to_icn`

All tests are marked `#[ignore]` since they require running Docker containers.

## Workspace Configuration

Added to root `Cargo.toml`:

```toml
[workspace]
members = [
    "tfs",
    "tfs_node_cluster",
    "tfs_http",
    "tfs_docker_tests",  # <-- New
    # ... other members
]
```

## Verification

```bash
# Check project compiles
cargo check -p tfs_docker_tests

# List tests
cargo test -p tfs_docker_tests --list

# Run tests (requires Docker)
cargo test -p tfs_docker_tests -- --ignored --nocapture
```

## Migration Completed

- ✅ Created `tfs_docker_tests/` project structure
- ✅ Moved Docker test files
- ✅ Updated imports (removed `#[path]` attributes)
- ✅ Added to workspace
- ✅ Verified compilation
- ✅ Removed old file from `tfs_http/tests/`
- ✅ Created documentation (README.md)

## Future Improvements

Potential enhancements:

1. Add more Docker test scenarios
2. Test different cluster topologies
3. Add failure/recovery tests
4. Performance benchmarks with Docker
5. Multi-region Docker network tests
