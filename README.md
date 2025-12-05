# TFS Docker Tests

Integration tests for TFS using Docker Compose to run actual Docker containers.

## Overview

This crate contains integration tests that verify TFS functionality with real Docker containers. Unlike unit tests or in-memory integration tests, these tests:

- Start actual Docker containers via docker-compose
- Connect to running TFS nodes over HTTP
- Test real network communication and cluster behavior
- Verify end-to-end workflows

## Structure

```
tfs_docker_tests/
├── Cargo.toml                           # Test-only crate (no lib.rs or main.rs)
├── README.md                            # This file
├── MIGRATION.md                         # Migration documentation
├── docker-compose.local.2.yml           # 2-node cluster configuration
├── docker-compose.local.20.yml          # 20-node cluster configuration
└── tests/
    └── docker_compose_tests.rs          # Main Docker integration tests
                                         # (references shared utilities from tfs_http/tests)
```

**Shared Test Utilities** (referenced, not duplicated):
- `../tfs_http/tests/http_simple_join_grid_protocol.rs` - HTTP protocol utilities
- `../tfs_http/tests/http_node_cluster.rs` - HTTP cluster management
- `../tfs_http/tests/http_app_interface/` - HTTP app interface utilities
- `../tfs_http/tests/middleware_configs.rs` - Middleware configuration

## Running Tests

### Prerequisites

1. **Docker must be running**
2. **Docker Compose configurations** are included in this directory:
   - `docker-compose.local.2.yml` - 2-node cluster
   - `docker-compose.local.20.yml` - 20-node cluster
3. **Start Docker nodes before running tests:**

```bash
# Navigate to tfs_docker_tests directory
cd tfs_docker_tests

# Start 2-node cluster
docker-compose -f docker-compose.local.2.yml up -d

# Or start 20-node cluster
docker-compose -f docker-compose.local.20.yml up -d
```

### Running Tests

All tests are marked with `#[ignore]` by default since they require Docker containers to be running.

```bash
# Run all Docker tests (requires Docker nodes running)
cargo test -p tfs_docker_tests -- --ignored

# Run specific test
cargo test -p tfs_docker_tests test_connect_2_nodes -- --ignored

# Run test without ignore (if you removed the #[ignore] attribute)
cargo test -p tfs_docker_tests test_connect_2_nodes

# Show test output
cargo test -p tfs_docker_tests -- --ignored --nocapture
```

## Available Tests

### 2-Node Configuration Tests

Tests for `docker-compose.local.2.yml`:

- `test_parse_docker_compose_2_nodes` - Verify docker-compose parsing
- `test_verify_2_docker_nodes_accessible` - Check nodes are reachable
- `test_connect_2_nodes` - Connect 2 Docker nodes
- `test_connect_2_docker_nodes_with_protocol_and_visualizer` - Full integration with visualizer

### 20-Node Configuration Tests

Tests for `docker-compose.local.20.yml`:

- `test_parse_docker_compose` - Verify docker-compose parsing
- `test_verify_docker_nodes_accessible` - Check all nodes are reachable
- `test_connect_single_node_to_icn` - Connect 1 node to Initial Cluster Node
- `test_connect_first_5_nodes_to_icn` - Connect first 5 nodes
- `test_connect_all_20_nodes_to_icn` - Connect all 20 nodes

## Test Utilities

### DockerNodeConfig

Represents configuration for a single Docker node parsed from docker-compose:

```rust
pub struct DockerNodeConfig {
    pub node_index: usize,
    pub node_name: String,
    pub node_uuid: Uuid,
    pub admin_port: u16,
    pub app_port: u16,
    pub cluster_port: u16,
}
```

### DockerComposeJoinGridProtocol

Protocol for connecting Docker Compose nodes using simple_join_grid:

```rust
let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state);
protocol.connect_cluster(&mut node_cluster, num_nodes);
```

### Helper Functions

- `parse_docker_compose(file_path)` - Parse docker-compose YAML and extract node configs
- `verify_docker_nodes_accessible_simple(nodes)` - Verify HTTP connectivity to nodes

## Example: Running a Docker Test

```bash
# 1. Start Docker nodes
cd tfs_docker_tests
docker-compose -f docker-compose.local.2.yml up -d

# 2. Verify nodes are running
docker ps

# 3. Run the test (from workspace root)
cd ..
cargo test -p tfs_docker_tests test_connect_2_nodes -- --ignored --nocapture

# 4. Stop Docker nodes
cd tfs_docker_tests
docker-compose -f docker-compose.local.2.yml down
```

## Integration with Visualizer

Some tests integrate with the TFS Visualizer for real-time cluster visualization:

```rust
let mut node_cluster = NodeCluster::new_with_visualizer();
// Visualizer available at http://localhost:9000
```

## Troubleshooting

### Tests fail with "connection refused"

- Make sure Docker nodes are running: `docker ps`
- Check node health: `curl http://localhost:26001/health` (port varies by config)
- Verify docker-compose file matches test expectations

### Tests timeout

- Docker nodes may be slow to start
- Increase timeout in test code
- Check Docker resource allocation (CPU/memory)

### Can't parse docker-compose file

- Verify YAML syntax: `docker-compose -f docker-compose.local.2.yml config`
- Check environment variables are set in docker-compose services
- Ensure NODE_UUID, ADMIN_PORT, APP_PORT, CLUSTER_MESSAGE_PORT are defined

## Why Separate Crate?

Docker tests were moved from `tfs_http/tests/` to this separate crate because:

1. **Clearer organization** - Docker tests are a distinct category of integration tests
2. **Better discoverability** - Easy to find all Docker-related tests in one place
3. **Test isolation** - Can run Docker tests separately from other tests
4. **IDE integration** - Test runner can report on Docker tests separately
5. **Dependencies** - Can add Docker-specific test dependencies without polluting main crates

## Files in This Directory

- `docker-compose.local.2.yml` - 2-node Docker Compose configuration
- `docker-compose.local.20.yml` - 20-node Docker Compose configuration
- `Cargo.toml` - Crate dependencies
- `README.md` - This file
- `MIGRATION.md` - Migration notes
- `tests/` - Test files directory

## Related Files

Docker node configs referenced by docker-compose files may be in `../tfs_http/` directory:
- `test_config1.json`
- `test_config2.json`
