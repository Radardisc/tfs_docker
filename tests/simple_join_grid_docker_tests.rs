use tfs::tfs::node_id::NodeId;

// Import common Docker test utilities
mod docker_test_common;
use docker_test_common::DockerComposeGuard;





use http_simple_join_grid_protocol::HttpSimpleJoinGridProtocol;
use tfs_http_cluster::{AMBHttpClusterState, node_connection_protocol::http_simple_join_grid_protocol};
use tfs_node_cluster::node_connection_protocol::NodeConnectionProtocol;

/// Protocol for connecting Docker Compose nodes using simple_join_grid
///
/// This wraps HttpSimpleJoinGridProtocol but skips cluster setup
/// since Docker nodes are pre-configured via their config files
pub struct DockerComposeSimpleJoinGridProtocol {
    inner: HttpSimpleJoinGridProtocol,
}

impl DockerComposeSimpleJoinGridProtocol {
    pub fn new(http_cluster_state: AMBHttpClusterState) -> Self {
        Self {
            inner: HttpSimpleJoinGridProtocol::new(http_cluster_state),
        }
    }

    pub fn new_with_admin_headers(
        http_cluster_state: AMBHttpClusterState,
        admin_headers: Vec<(String, String)>
    ) -> Self {
        Self {
            inner: HttpSimpleJoinGridProtocol::new_with_admin_headers(
                http_cluster_state,
                admin_headers
            ),
        }
    }
}

impl NodeConnectionProtocol for DockerComposeSimpleJoinGridProtocol {
    fn setup_cluster(&self, _cluster: &mut tfs_node_cluster::node_cluster::NodeCluster) {
        // NO-OP: Docker nodes are already configured via their config files
        // They already have:
        // - State machines registered (via tfs_config)
        // - Message dispatchers set up (via app_config)
        // - Visualizer configured (via VISUALIZER_SERVER_URL env var)
        println!("✓ Skipping cluster setup - Docker nodes are pre-configured");
    }

    fn connect_node(
        &self,
        cluster: &mut tfs_node_cluster::node_cluster::NodeCluster,
        icn_id: &NodeId,
        new_node_id: &NodeId
    ) {
        // Delegate to inner protocol for actual HTTP connection logic
        self.inner.connect_node(cluster, icn_id, new_node_id);
    }

    fn connect_cluster(&self, node_cluster: &mut tfs_node_cluster::node_cluster::NodeCluster, num_nodes: usize) {
        // Delegate to inner protocol
        self.inner.connect_cluster(node_cluster, num_nodes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use tfs_http_cluster::HttpClusterLookup;

    #[test]
    #[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_single_node_to_icn() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting Single Docker Node to ICN ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(2)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeSimpleJoinGridProtocol::new(http_cluster_state.clone());
        println!("   ✓ Protocol created");

        // 3. Create NodeCluster with visualizer
        println!("\n3. Starting NodeCluster with visualizer...");
        let mut node_cluster = NodeCluster::new();
        println!("   ✓ NodeCluster created");

        // 4. Set up generators
        println!("\n4. Setting up node/app generators...");
        let lookup = HttpClusterLookup::new(http_cluster_state.clone());
        node_cluster.set_generators(
            lookup.create_node_generator(),
            lookup.create_app_generator()
        );
        println!("   ✓ Generators configured");

        // 5. Register external nodes (only need 2)
        println!("\n5. Registering 2 external Docker nodes...");
        node_cluster.start_nodes(2);
        println!("   ✓ 2 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect node 1 to node 0 using protocol
        println!("\n7. Connecting node 1 to ICN (node 0)...");
        let icn_id = node_cluster.get_node_id(0);
        let can_id = node_cluster.get_node_id(1);
        println!("   ICN: {} ({})", icn_id.name, icn_id.node_uuid);
        println!("   Candidate: {} ({})", can_id.name, can_id.node_uuid);

        protocol.connect_node(&mut node_cluster, &icn_id, &can_id);

        // 8. Verify connection using cluster assertions
        println!("\n8. Verifying connection...");
        use tfs_node_cluster::cluster_assertion::NodeHasXActiveNodesClusterAssertion;
        node_cluster.wait_until_true(
            "ICN has 1 active node",
            &NodeHasXActiveNodesClusterAssertion {
                node_id: icn_id.clone(),
                num_confirmed_nodes: 1
            }
        );
        node_cluster.wait_until_true(
            "Candidate has 1 active node",
            &NodeHasXActiveNodesClusterAssertion {
                node_id: can_id.clone(),
                num_confirmed_nodes: 1
            }
        );

        println!("\n✓ Successfully connected node 1 to ICN!\n");
    }

    #[test]
    //#[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_all_20_nodes_to_icn() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting All 20 Docker Nodes ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(20)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeSimpleJoinGridProtocol::new(http_cluster_state.clone());
        println!("   ✓ Protocol created");

        // 3. Create NodeCluster
        println!("\n3. Starting NodeCluster...");
        let mut node_cluster = NodeCluster::new();
        println!("   ✓ NodeCluster created");

        // 4. Set up generators
        println!("\n4. Setting up node/app generators...");
        let lookup = HttpClusterLookup::new(http_cluster_state.clone());
        node_cluster.set_generators(
            lookup.create_node_generator(),
            lookup.create_app_generator()
        );
        println!("   ✓ Generators configured");

        // 5. Register all 20 external nodes
        println!("\n5. Registering 20 external Docker nodes...");
        node_cluster.start_nodes(20);
        println!("   ✓ 20 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect all nodes to ICN using protocol
        println!("\n7. Connecting all 20 nodes...");
        protocol.connect_cluster(&mut node_cluster, 20);

        // 8. Verify all nodes are connected using cluster assertions
        println!("\n8. Verifying all nodes are connected...");
        use tfs_node_cluster::cluster_assertion::AllNodesConnectedClusterAssertion;
        node_cluster.wait_until_true(
            "All 20 nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        // Also verify ICN has 19 active nodes
        use tfs_node_cluster::cluster_assertion::NodeHasXActiveNodesClusterAssertion;
        let icn_id = node_cluster.get_node_id(0);
        node_cluster.wait_until_true(
            "ICN has 19 active nodes",
            &NodeHasXActiveNodesClusterAssertion {
                node_id: icn_id.clone(),
                num_confirmed_nodes: 19
            }
        );

        assert!(node_cluster.all_nodes_connected());
        println!("\n✓ All 20 nodes successfully connected!\n");
    }

    #[test]
    //#[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_first_5_nodes_to_icn() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting First 5 Docker Nodes ===\n");

        // 1. Load Docker nodes (all 20, but we'll only use first 5)
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(5)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeSimpleJoinGridProtocol::new(http_cluster_state.clone());
        println!("   ✓ Protocol created");

        // 3. Create NodeCluster
        println!("\n3. Starting NodeCluster...");
        let mut node_cluster = NodeCluster::new();
        println!("   ✓ NodeCluster created");

        // 4. Set up generators
        println!("\n4. Setting up node/app generators...");
        let lookup = HttpClusterLookup::new(http_cluster_state.clone());
        node_cluster.set_generators(
            lookup.create_node_generator(),
            lookup.create_app_generator()
        );
        println!("   ✓ Generators configured");

        // 5. Register first 5 external nodes
        println!("\n5. Registering 5 external Docker nodes...");
        node_cluster.start_nodes(5);
        println!("   ✓ 5 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect all 5 nodes to ICN using protocol
        println!("\n7. Connecting first 5 nodes...");
        protocol.connect_cluster(&mut node_cluster, 5);

        // 8. Verify all nodes are connected using cluster assertions
        println!("\n8. Verifying all 5 nodes are connected...");
        use tfs_node_cluster::cluster_assertion::{AllNodesConnectedClusterAssertion, NodeHasXActiveNodesClusterAssertion};

        node_cluster.wait_until_true(
            "All 5 nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        // Verify ICN has 4 active nodes
        let icn_id = node_cluster.get_node_id(0);
        node_cluster.wait_until_true(
            "ICN has 4 active nodes",
            &NodeHasXActiveNodesClusterAssertion {
                node_id: icn_id.clone(),
                num_confirmed_nodes: 4
            }
        );

        assert!(node_cluster.all_nodes_connected());
        println!("\n✓ Successfully connected first 5 nodes!\n");
    }

    // ========================================================================
    // Tests for 2-node docker-compose configuration
    // ========================================================================

    #[test]
    #[serial]
    fn test_connect_2_nodes() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting 2 Docker Nodes (Automated) ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(2)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeSimpleJoinGridProtocol::new(http_cluster_state.clone());
        println!("   ✓ Protocol created");

        // 3. Create NodeCluster
        println!("\n3. Starting NodeCluster...");
        let mut node_cluster = NodeCluster::new();
        println!("   ✓ NodeCluster created");

        // 4. Set up generators
        println!("\n4. Setting up node/app generators...");
        let lookup = HttpClusterLookup::new(http_cluster_state.clone());
        node_cluster.set_generators(
            lookup.create_node_generator(),
            lookup.create_app_generator()
        );
        println!("   ✓ Generators configured");

        // 5. Register 2 external nodes
        println!("\n5. Registering 2 external Docker nodes...");
        node_cluster.start_nodes(2);
        println!("   ✓ 2 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect nodes using protocol
        println!("\n7. Connecting nodes...");
        let icn_id = node_cluster.get_node_id(0);
        let can_id = node_cluster.get_node_id(1);
        println!("   ICN: {} ({})", icn_id.name, icn_id.node_uuid);
        println!("   Candidate: {} ({})", can_id.name, can_id.node_uuid);

        protocol.connect_node(&mut node_cluster, &icn_id, &can_id);

        // 8. Verify connection using cluster assertions
        println!("\n8. Verifying connection...");
        use tfs_node_cluster::cluster_assertion::AllNodesConnectedClusterAssertion;
        node_cluster.wait_until_true(
            "All nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        assert!(node_cluster.all_nodes_connected());
        println!("\n✓ Successfully connected 2 nodes!\n");
    }

    #[test]
    //#[ignore] // Requires running Docker nodes and visualizer
    #[serial]
    fn test_connect_2_docker_nodes_with_protocol_and_visualizer() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Docker Compose Join Grid Protocol Test ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(2)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeSimpleJoinGridProtocol::new(http_cluster_state.clone());
        println!("   ✓ Protocol created");

        // 3. Start NodeCluster with visualizer (port 9000)
        println!("\n3. Starting NodeCluster with visualizer on port 9000...");
        let mut node_cluster = NodeCluster::new();
        println!("   ✓ NodeCluster created with visualizer");
        println!("   📊 Open http://localhost:9000 to view visualization");

        // 4. Set up generators (for tracking external nodes)
        println!("\n4. Setting up node/app generators...");
        let lookup = HttpClusterLookup::new(http_cluster_state.clone());
        node_cluster.set_generators(
            lookup.create_node_generator(),
            lookup.create_app_generator()
        );
        println!("   ✓ Generators configured");

        // 5. Start nodes (they're external, already running)
        println!("\n5. Registering external Docker nodes...");
        node_cluster.start_nodes(2);
        println!("   ✓ 2 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker nodes)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect nodes using protocol
        println!("\n7. Connecting nodes...");
        let icn_id = node_cluster.get_node_id(0);
        let can_id = node_cluster.get_node_id(1);
        println!("   ICN: {} ({})", icn_id.name, icn_id.node_uuid);
        println!("   Candidate: {} ({})", can_id.name, can_id.node_uuid);

        protocol.connect_node(&mut node_cluster, &icn_id, &can_id);

        // 8. Wait for connection
        println!("\n8. Waiting for nodes to connect...");
        use tfs_node_cluster::cluster_assertion::AllNodesConnectedClusterAssertion;
        node_cluster.wait_until_true(
            "All nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        println!("\n✓ Successfully connected 2 Docker nodes with visualizer!");
        println!("  View events at: http://localhost:9000\n");
    }
}
