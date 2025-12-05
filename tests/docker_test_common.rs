use reqwest::Client;
use serde::Deserialize;
use tfs_http_cluster::http_cluster_state_trait::HttpClusterStateTrait;
use tfs_http_cluster::{AMBHttpClusterState, ExternalHttpAppInterface, HttpEndpoints, HttpNodeInstance};
use core::num;
use std::collections::HashMap;
use std::fmt::format;
use std::fs;
use std::process::Command;
use std::time::Duration;
use tfs::tfs::node_id::NodeId;
use tokio::runtime::Runtime;
use uuid::Uuid;

/// RAII guard for managing Docker Compose lifecycle
///
/// Automatically starts docker-compose on creation and stops it on drop.
/// This ensures proper cleanup even if tests panic.
pub struct DockerComposeGuard {
    compose_file: String,
}

impl DockerComposeGuard {
    /// Get the docker-compose file path for a given number of nodes
    pub fn get_compose_file_for_nodes(num_nodes: usize) -> Result<String, String> {
        Ok(format!("docker-compose.local.{}.yml", num_nodes))
    }

    /// Start docker-compose for a specific number of nodes and return the cluster state
    ///
    /// Automatically:
    /// 1. Selects the appropriate docker-compose file based on node count
    /// 2. Parses the docker-compose file to get node configurations
    /// 3. Starts docker-compose containers
    /// 4. Waits for all nodes to become accessible
    /// 5. Creates and returns the HttpClusterState
    ///
    /// Currently supports: 2, 20 nodes
    ///
    /// Returns a tuple of (DockerComposeGuard, HttpClusterState).
    /// The guard must be kept alive to keep containers running.
    ///
    /// # Example
    /// ```
    /// let (_guard, cluster_state) = DockerComposeGuard::load_nodes(2)?;
    /// ```
    pub fn load_nodes(num_nodes: usize) -> Result<(Self, AMBHttpClusterState), String> {
        // 1. Get compose file path for node count
        let compose_file = Self::get_compose_file_for_nodes(num_nodes)?;

        // 2. Parse docker-compose file
        let docker_nodes = parse_docker_compose(&compose_file)?;

        // 3. Start docker-compose
        let guard = Self::new(&compose_file)?;

        // 4. Wait for nodes to be ready
        guard.wait_for_nodes(&docker_nodes)?;

        // 5. Create cluster state
        let http_cluster_state = DockerHttpClusterState::from_docker_node_configs(docker_nodes);

        Ok((guard, http_cluster_state))
    }

    /// Start docker-compose with a custom compose file path
    pub fn new(compose_file: &str) -> Result<Self, String> {
        println!("\n🐳 Starting docker-compose...");
        println!("   File: {}", compose_file);

        // Start docker-compose
        let output = Command::new("docker-compose")
            .args(&["-f", compose_file, "up", "-d"])
            .output()
            .map_err(|e| format!("Failed to execute docker-compose: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("docker-compose up failed:\n{}", stderr));
        }

        println!("   ✓ Docker Compose started");

        // Initial wait for containers to initialize
        println!("   ⏳ Waiting for containers to initialize...");
        std::thread::sleep(Duration::from_secs(3));

        Ok(Self {
            compose_file: compose_file.to_string(),
        })
    }

    /// Wait for Docker nodes to be accessible and ready
    pub fn wait_for_nodes(&self, nodes: &[DockerNodeConfig]) -> Result<(), String> {
        println!("   ⏳ Waiting for {} nodes to be accessible...", nodes.len());

        let max_retries = 30;
        let retry_delay = Duration::from_secs(2);

        for retry in 0..max_retries {
            match verify_docker_nodes_accessible_simple(nodes) {
                Ok(()) => {
                    println!("   ✓ All nodes are ready!");
                    return Ok(());
                }
                Err(e) if retry < max_retries - 1 => {
                    println!("   ⏳ Retry {}/{}: {}", retry + 1, max_retries, e);
                    std::thread::sleep(retry_delay);
                }
                Err(e) => {
                    return Err(format!("Nodes failed to become ready after {} retries: {}", max_retries, e));
                }
            }
        }

        Ok(())
    }
}

impl Drop for DockerComposeGuard {
    fn drop(&mut self) {
        println!("\n🐳 Stopping docker-compose...");

        let output = Command::new("docker-compose")
            .args(&["-f", &self.compose_file, "down"])
            .output();

        match output {
            Ok(out) if out.status.success() => {
                println!("   ✓ Docker Compose stopped successfully");
            }
            Ok(out) => {
                eprintln!("   ⚠ docker-compose down failed: {}",
                         String::from_utf8_lossy(&out.stderr));
            }
            Err(e) => {
                eprintln!("   ⚠ Failed to execute docker-compose down: {}", e);
            }
        }
    }
}

/// Docker Compose service configuration
#[derive(Debug, Deserialize)]
struct DockerComposeService {
    environment: Option<HashMap<String, String>>,
    hostname: Option<String>,
}

/// Docker Compose file structure
#[derive(Debug, Deserialize)]
struct DockerComposeFile {
    services: HashMap<String, DockerComposeService>,
}

/// Represents configuration for a single Docker node
#[derive(Clone, Debug)]
pub struct DockerNodeConfig {
    pub node_index: usize,
    pub node_name: String,
    pub node_uuid: Uuid,
    pub admin_port: u16,
    pub app_port: u16,
    pub cluster_port: u16,
    pub hostname: String,
}

impl DockerNodeConfig {
    /// Parse node configuration from docker-compose service
    fn from_docker_compose_service(
        service_name: &str,
        service: &DockerComposeService,
    ) -> Result<Self, String> {
        // Extract node index from service name (e.g., "node0" -> 0)
        let node_index = service_name
            .strip_prefix("node")
            .and_then(|s| s.parse::<usize>().ok())
            .ok_or_else(|| format!("Invalid service name: {}", service_name))?;

        // Get environment variables
        let env = service
            .environment
            .as_ref()
            .ok_or_else(|| format!("No environment variables for {}", service_name))?;

        // Parse UUID
        let node_uuid = env
            .get("NODE_UUID")
            .and_then(|s| Uuid::parse_str(s).ok())
            .ok_or_else(|| format!("Invalid or missing NODE_UUID for {}", service_name))?;

        // Parse ports
        let admin_port = env
            .get("ADMIN_PORT")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| format!("Invalid or missing ADMIN_PORT for {}", service_name))?;

        let app_port = env
            .get("APP_PORT")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| format!("Invalid or missing APP_PORT for {}", service_name))?;

        let cluster_port = env
            .get("CLUSTER_MESSAGE_PORT")
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or_else(|| format!("Invalid or missing CLUSTER_MESSAGE_PORT for {}", service_name))?;

        let node_name = env
            .get("NODE_NAME")
            .cloned()
            .unwrap_or_else(|| format!("node_{}", node_index));

        // Get hostname from docker-compose, fall back to service_name
        let hostname = service
            .hostname
            .clone()
            .unwrap_or_else(|| service_name.to_string());

        Ok(Self {
            node_index,
            node_name,
            node_uuid,
            admin_port,
            app_port,
            cluster_port,
            hostname,
        })
    }

    pub fn get_node_id(&self) -> NodeId {
        NodeId {
            node_uuid: self.node_uuid,
            // Use hostname for inter-container communication within Docker network
            address: format!("http://{}:{}/tfs/cluster", self.hostname, self.cluster_port),
            name: self.node_name.clone(),
        }
    }
}

/// Parse docker-compose file for a specific number of nodes
///
/// Automatically selects the appropriate docker-compose file based on node count.
/// Currently supports: 2, 20 nodes
///
/// # Example
/// ```
/// let nodes = parse_docker_compose_for_nodes(2)?;
/// assert_eq!(nodes.len(), 2);
/// ```
pub fn parse_docker_compose_for_nodes(num_nodes: usize) -> Result<Vec<DockerNodeConfig>, String> {
    let file_path = DockerComposeGuard::get_compose_file_for_nodes(num_nodes)?;
    parse_docker_compose(&file_path)
}

/// Parse docker-compose file and extract node configurations
pub fn parse_docker_compose(file_path: &str) -> Result<Vec<DockerNodeConfig>, String> {
    println!("Reading docker-compose file: {}", file_path);

    let contents = fs::read_to_string(file_path)
        .map_err(|e| format!("Failed to read docker-compose file: {}", e))?;

    let compose: DockerComposeFile = serde_yaml::from_str(&contents)
        .map_err(|e| format!("Failed to parse docker-compose YAML: {}", e))?;

    let mut nodes = Vec::new();

    // Extract all node services (services named "nodeN")
    for (service_name, service) in &compose.services {
        if service_name.starts_with("node") {
            match DockerNodeConfig::from_docker_compose_service(service_name, service) {
                Ok(config) => nodes.push(config),
                Err(e) => {
                    println!("Warning: Skipping service {}: {}", service_name, e);
                }
            }
        }
    }

    // Sort nodes by index
    nodes.sort_by_key(|n| n.node_index);

    println!("Parsed {} nodes from docker-compose file", nodes.len());
    for node in &nodes {
        println!(
            "  Node {}: UUID={}, admin={}, app={}, cluster={}",
            node.node_index, node.node_uuid, node.admin_port, node.app_port, node.cluster_port
        );
    }

    Ok(nodes)
}

/// Helper function to verify Docker nodes are accessible
pub fn verify_docker_nodes_accessible_simple(nodes: &[DockerNodeConfig]) -> Result<(), String> {
    println!("\nVerifying {} nodes are accessible...", nodes.len());

    let client = Client::new();
    let runtime = Runtime::new().unwrap();

    for node in nodes {
        let health_url = format!("http://localhost:{}/health", node.app_port);

        let result = runtime.block_on(async {
            client
                .get(&health_url)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
        });

        match result {
            Ok(resp) if resp.status().is_success() => {
                println!("  ✓ Node {} is accessible at port {}", node.node_index, node.app_port);
            }
            Ok(resp) => {
                return Err(format!(
                    "Node {} returned non-success status: {}",
                    node.node_index,
                    resp.status()
                ));
            }
            Err(e) => {
                return Err(format!(
                    "Failed to connect to node {} at port {}: {}",
                    node.node_index, node.app_port, e
                ));
            }
        }
    }

    println!("✓ All {} nodes are accessible!\n", nodes.len());
    Ok(())
}



use tfs::tfs::node_service::NodeStatus;
use std::sync::Arc;

// Docker-specific implementation of HttpClusterState
pub struct DockerHttpClusterState {
    pub instances: HashMap<usize, HttpNodeInstance>,
}

impl DockerHttpClusterState {
    pub fn new() -> Self {
        DockerHttpClusterState {
            instances: HashMap::new(),
        }
    }

    /// Create an HttpNodeInstance for an EXTERNAL Docker node
    /// (not managed by this process, just tracking it)
    pub fn setup_external_node_instance(
        _index: usize,
        node_id: NodeId,
        admin_port: u16,
        app_port: u16,
        cluster_port: u16,
    ) -> Result<HttpNodeInstance, String> {
        
        use tfs_http::server_ports::ServerPorts;

        let port_config = ServerPorts {
            admin_port,
            app_port,
            cluster_message_port: cluster_port,
            extension_port: None,
        };

        // Create endpoints pointing to external Docker node
        let endpoints = HttpEndpoints::new(
            "http://localhost",
            &port_config,
            "/tfs"
        );

        // Create a minimal runtime for HTTP client
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("Failed to create tokio runtime");

        let tokio_handle = runtime.handle().clone();

        // Create default headers (empty for now, could add admin headers if needed)
        let default_headers: Vec<(String, String)> = vec![];

        // Create app interface for external nodes with HTTP client
        let http_app_interface = Arc::new(std::sync::Mutex::new(
            Box::new(ExternalHttpAppInterface::new(
                node_id.clone(),
                tokio_handle,
                endpoints.clone(),
                default_headers
            )) as Box<dyn tfs::app_interface::AppInterface + Send + Sync>
        ));

        Ok(HttpNodeInstance {
            node_id,
            web_server: None, // No web server for external nodes
            http_app_interface,
            runtime: Some(runtime), // Need runtime for HTTP client
            endpoints,
        })
    }

    /// Create DockerHttpClusterState from Docker node configurations
    pub fn from_docker_node_configs(docker_nodes: Vec<DockerNodeConfig>) -> AMBHttpClusterState {
        let mut http_state = DockerHttpClusterState::new();

        for node_config in docker_nodes {
            let instance = Self::setup_external_node_instance(
                node_config.node_index,
                node_config.get_node_id(),
                node_config.admin_port,
                node_config.app_port,
                node_config.cluster_port,
            ).expect("Failed to create external node instance");

            http_state.instances.insert(node_config.node_index, instance);
        }

        Arc::new(std::sync::Mutex::new(Box::new(http_state)))
    }
}

impl HttpClusterStateTrait for DockerHttpClusterState {
    fn get_instances(&self) -> &HashMap<usize, HttpNodeInstance> {
        &self.instances
    }

    fn get_instances_mut(&mut self) -> &mut HashMap<usize, HttpNodeInstance> {
        &mut self.instances
    }

    fn get_admin_path_for_node(&self, node_id: &NodeId, further_path: &str) -> Result<String, String> {
        let instance = self.instances.values().find(|instance| instance.node_id == *node_id);
        if let Some(instance) = instance {
            Ok(instance.get_admin_path(further_path))
        } else {
            Err("Node not found".to_string())
        }
    }

    fn get_transactions_path_for_node(&self, node_id: &NodeId, further_path: &str) -> Result<String, String> {
        let instance = self.instances.values().find(|instance| instance.node_id == *node_id);
        if let Some(instance) = instance {
            Ok(instance.get_transactions_path(further_path))
        } else {
            Err("Node not found".to_string())
        }
    }

    fn get_list_nodes_path_for_node(&self, node_id: &NodeId, node_status: NodeStatus) -> Result<String, String> {
        let status_type = serde_json::to_string(&node_status).unwrap();
        let instance = self.instances.values().find(|instance| instance.node_id == *node_id);
        if let Some(instance) = instance {
            Ok(instance.get_node_admin_path(&format!("list?{}", status_type)))
        } else {
            Err("Node not found".to_string())
        }
    }

    fn shutdown(&mut self) {
        for instance in self.instances.values_mut() {
            let rt = instance.runtime.take();
            if let Some(rt) = rt {
                rt.shutdown_background();
            }
        }
        self.instances.clear();
    }
}

impl Drop for DockerHttpClusterState {
    fn drop(&mut self) {
        self.shutdown();
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;

    const DOCKER_COMPOSE_PATH: &str = "docker-compose.local.20.yml";

    #[test]
    fn test_compose_file_mapping() {
        // Test that we can get the right file for each node count
        assert_eq!(
            DockerComposeGuard::get_compose_file_for_nodes(2).unwrap(),
            "docker-compose.local.2.yml"
        );
        assert_eq!(
            DockerComposeGuard::get_compose_file_for_nodes(20).unwrap(),
            "docker-compose.local.20.yml"
        );

        // Test that invalid node counts return an error
        assert!(DockerComposeGuard::get_compose_file_for_nodes(5).is_err());
    }

    #[test]
    fn test_parse_docker_compose_for_nodes() {
        // Test using the new helper function that takes node count
        let nodes = parse_docker_compose_for_nodes(20)
            .expect("Failed to parse docker-compose for 20 nodes");
        assert_eq!(nodes.len(), 20);

        let nodes = parse_docker_compose_for_nodes(2)
            .expect("Failed to parse docker-compose for 2 nodes");
        assert_eq!(nodes.len(), 2);
    }

    #[test]
    fn test_parse_docker_compose() {
        let result = parse_docker_compose(DOCKER_COMPOSE_PATH);

        assert!(
            result.is_ok(),
            "Failed to parse docker-compose: {:?}",
            result.err()
        );

        let nodes = result.unwrap();
        assert_eq!(nodes.len(), 20, "Expected 20 nodes");

        // Verify node 0 configuration
        assert_eq!(nodes[0].node_index, 0);
        assert_eq!(nodes[0].admin_port, 24081);
        assert_eq!(nodes[0].app_port, 24082);
        assert_eq!(nodes[0].cluster_port, 24083);

        // Verify node 19 configuration
        assert_eq!(nodes[19].node_index, 19);
        assert_eq!(nodes[19].admin_port, 24271);
        assert_eq!(nodes[19].app_port, 24272);
        assert_eq!(nodes[19].cluster_port, 24273);
    }

    #[test]
    #[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_verify_docker_nodes_accessible() {
        let docker_nodes = parse_docker_compose(DOCKER_COMPOSE_PATH)
            .expect("Failed to parse docker-compose");

        assert_eq!(docker_nodes.len(), 20);

        // Start Docker Compose and wait for nodes to be ready
        let _docker_guard = DockerComposeGuard::new(DOCKER_COMPOSE_PATH)
            .expect("Failed to start docker-compose");

        _docker_guard.wait_for_nodes(&docker_nodes)
            .expect("Nodes failed to become accessible");

        let result = verify_docker_nodes_accessible_simple(&docker_nodes);

        assert!(
            result.is_ok(),
            "Failed to verify nodes are accessible: {:?}",
            result.err()
        );
    }

    // ========================================================================
    // Tests for 2-node docker-compose configuration
    // ========================================================================

    const DOCKER_COMPOSE_2_NODES_PATH: &str = "docker-compose.local.2.yml";

    #[test]
    fn test_parse_docker_compose_2_nodes() {
        let result = parse_docker_compose(DOCKER_COMPOSE_2_NODES_PATH);

        assert!(
            result.is_ok(),
            "Failed to parse docker-compose: {:?}",
            result.err()
        );

        let nodes = result.unwrap();
        assert_eq!(nodes.len(), 2, "Expected 2 nodes");

        // Verify node 0 configuration
        assert_eq!(nodes[0].node_index, 0);
        assert_eq!(nodes[0].admin_port, 26000);
        assert_eq!(nodes[0].app_port, 26001);
        assert_eq!(nodes[0].cluster_port, 26002);

        // Verify node 1 configuration
        assert_eq!(nodes[1].node_index, 1);
        assert_eq!(nodes[1].admin_port, 26010);
        assert_eq!(nodes[1].app_port, 26011);
        assert_eq!(nodes[1].cluster_port, 26012);
    }

    #[test]
    #[ignore] // Ignore by default since it requires running Docker nodes
    #[serial]
    fn test_verify_2_docker_nodes_accessible() {
        let docker_nodes = parse_docker_compose(DOCKER_COMPOSE_2_NODES_PATH)
            .expect("Failed to parse docker-compose");

        assert_eq!(docker_nodes.len(), 2);

        // Start Docker Compose and wait for nodes to be ready
        let _docker_guard = DockerComposeGuard::new(DOCKER_COMPOSE_2_NODES_PATH)
            .expect("Failed to start docker-compose");

        _docker_guard.wait_for_nodes(&docker_nodes)
            .expect("Nodes failed to become accessible");

        let result = verify_docker_nodes_accessible_simple(&docker_nodes);

        assert!(
            result.is_ok(),
            "Failed to verify nodes are accessible: {:?}",
            result.err()
        );
    }
}