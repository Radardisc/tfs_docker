use tfs::tfs::node_id::NodeId;

// Import common Docker test utilities
mod docker_test_common;
use docker_test_common::DockerComposeGuard;

// Re-export http_node_cluster so protocol files can find it

use http_join_grid_protocol::HttpJoinGridProtocol;
use tfs_http_cluster::{AMBHttpClusterState, node_connection_protocol::http_join_grid_protocol};
use tfs_node_cluster::node_connection_protocol::NodeConnectionProtocol;

/// Protocol for connecting Docker Compose nodes using join_grid
///
/// This wraps HttpJoinGridProtocol but skips cluster setup
/// since Docker nodes are pre-configured via their config files
pub struct DockerComposeJoinGridProtocol {
    inner: HttpJoinGridProtocol,
}

impl DockerComposeJoinGridProtocol {
    pub fn new(http_cluster_state: AMBHttpClusterState) -> Self {
        let mut inner =HttpJoinGridProtocol::new(http_cluster_state);
        inner.disable_state_machine_state_assertions();
        Self {
            inner
        }
    }

    pub fn new_with_admin_headers(
        http_cluster_state: AMBHttpClusterState,
        admin_headers: Vec<(String, String)>
    ) -> Self {
        let mut inner =  HttpJoinGridProtocol::new_with_admin_headers(
            http_cluster_state,
            admin_headers
        );

        inner.disable_state_machine_state_assertions();
        Self {
            inner:inner
        }
    }
}

impl NodeConnectionProtocol for DockerComposeJoinGridProtocol {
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
     // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_single_node_to_icn() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting Single Docker Node to ICN (Join Grid) ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(2)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state.clone());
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
    #[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_3_nodes() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting 3 Docker Nodes (Join Grid) ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(20)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state.clone());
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

        // 5. Register 3 external nodes
        println!("\n5. Registering 3 external Docker nodes...");
        node_cluster.start_nodes(3);
        println!("   ✓ 3 external nodes registered");

        // 6. Setup cluster (NO-OP for Docker)
        println!("\n6. Setting up cluster...");
        protocol.setup_cluster(&mut node_cluster);

        // 7. Connect nodes using protocol
        println!("\n7. Connecting nodes...");
        let icn_id = node_cluster.get_node_id(0);
        let can_node_1 = node_cluster.get_node_id(1);
        let can_node_2 = node_cluster.get_node_id(2);

        println!("   ICN: {} ({})", icn_id.name, icn_id.node_uuid);
        println!("   Candidate 1: {} ({})", can_node_1.name, can_node_1.node_uuid);
        println!("   Candidate 2: {} ({})", can_node_2.name, can_node_2.node_uuid);

        protocol.connect_node(&mut node_cluster, &icn_id, &can_node_1);
        protocol.connect_node(&mut node_cluster, &icn_id, &can_node_2);

        // 8. Verify all nodes are connected
        println!("\n8. Verifying all nodes are connected...");
        use tfs_node_cluster::cluster_assertion::AllNodesConnectedClusterAssertion;
        node_cluster.wait_until_true(
            "All 3 nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        assert!(node_cluster.all_nodes_connected());
        println!("\n✓ Successfully connected 3 nodes!\n");
    }

    #[test]
    //#[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_5_nodes() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting 5 Docker Nodes (Join Grid) ===\n");

        // 1. Load Docker nodes (all 20, but we'll only use first 5)
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(20)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state.clone());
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

        // 7. Connect all 5 nodes using protocol
        println!("\n7. Connecting first 5 nodes...");
        protocol.connect_cluster(&mut node_cluster, 5);

        // 8. Verify all nodes are connected
        println!("\n8. Verifying all 5 nodes are connected...");
        use tfs_node_cluster::cluster_assertion::AllNodesConnectedClusterAssertion;

        node_cluster.wait_until_true(
            "All 5 nodes connected",
            &AllNodesConnectedClusterAssertion{}
        );

        assert!(node_cluster.all_nodes_connected());
        println!("\n✓ Successfully connected first 5 nodes!\n");
    }

    #[test]
    //#[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_connect_all_20_nodes_to_icn() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting All 20 Docker Nodes (Join Grid) ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(20)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state.clone());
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

    // ========================================================================
    // Tests for 2-node docker-compose configuration
    // ========================================================================

    #[test]
    #[serial]
    fn test_connect_2_nodes() {
        use tfs_node_cluster::node_cluster::NodeCluster;

        println!("\n=== Connecting 2 Docker Nodes (Join Grid) ===\n");

        // 1. Load Docker nodes and create cluster state
        println!("1. Loading Docker nodes...");
        let (_docker_guard, http_cluster_state) = DockerComposeGuard::load_nodes(2)
            .expect("Failed to load Docker nodes");
        println!("   ✓ Docker nodes loaded and accessible");

        // 2. Create protocol
        println!("\n2. Creating DockerComposeJoinGridProtocol...");
        let protocol = DockerComposeJoinGridProtocol::new(http_cluster_state.clone());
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
}
