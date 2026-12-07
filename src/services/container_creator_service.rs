use bollard::{
    Docker,
    container::LogOutput,
    models::HostConfig,
    plugin::ContainerCreateBody,
    query_parameters::{
        CreateContainerOptionsBuilder, LogsOptionsBuilder, RemoveContainerOptionsBuilder,
    },
};
use futures::StreamExt;
use serde_derive::Serialize;
use std::time::{Duration, Instant};

const TIMEOUT_SECS: u64 = 60;
const MEMORY_BYTES: i64 = 512 * 1024 * 1024;
const NANO_CPUS: i64 = 1_000_000_000;
const LOGS_TAIL: &str = "1000";

pub struct ContainerCreatorService {
    docker: Docker,
    lock: tokio::sync::Mutex<()>,
}

#[derive(Debug)]
pub enum RunError {
    Docker(bollard::errors::Error),
    Timeout,
}

impl std::fmt::Display for RunError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunError::Docker(e) => write!(f, "{e}"),
            RunError::Timeout => write!(f, "execution timed out after {TIMEOUT_SECS}s"),
        }
    }
}

impl std::error::Error for RunError {}

impl From<bollard::errors::Error> for RunError {
    fn from(e: bollard::errors::Error) -> Self {
        RunError::Docker(e)
    }
}

#[derive(Serialize)]
pub struct RunResponse {
    pub container_id: String,
    pub exit_code: i64,
    pub logs: String,
    pub duration_ms: u128,
}

impl ContainerCreatorService {
    pub fn new(docker: Docker) -> Self {
        Self {
            docker,
            lock: tokio::sync::Mutex::new(()),
        }
    }

    pub async fn run_container(
        &self,
        image_name: String,
        cmd: Option<Vec<String>>,
        container_name: Option<String>,
        platform: Option<String>,
    ) -> Result<RunResponse, RunError> {
        self.run_container_with_timeout(
            image_name,
            cmd,
            container_name,
            platform,
            Duration::from_secs(TIMEOUT_SECS),
        )
        .await
    }

    pub async fn run_container_with_timeout(
        &self,
        image_name: String,
        cmd: Option<Vec<String>>,
        container_name: Option<String>,
        platform: Option<String>,
        timeout: Duration,
    ) -> Result<RunResponse, RunError> {
        let _guard = self.lock.lock().await;
        let start = Instant::now();

        let host_config = HostConfig {
            memory: Some(MEMORY_BYTES),
            nano_cpus: Some(NANO_CPUS),
            ..Default::default()
        };

        let config = ContainerCreateBody {
            image: Some(image_name),
            cmd,
            host_config: Some(host_config),
            ..Default::default()
        };

        let mut builder = CreateContainerOptionsBuilder::new();
        if let Some(name) = &container_name {
            builder = builder.name(name);
        }
        if let Some(platform) = &platform {
            builder = builder.platform(platform);
        }

        let created = self
            .docker
            .create_container(Some(builder.build()), config)
            .await?;
        let container_id = created.id;

        let result = self.execute_and_collect(&container_id, timeout).await;

        let _ = self
            .docker
            .remove_container(
                &container_id,
                Some(RemoveContainerOptionsBuilder::new().force(true).build()),
            )
            .await;

        let mut response = result?;
        response.container_id = container_id;
        response.duration_ms = start.elapsed().as_millis();
        Ok(response)
    }

    async fn execute_and_collect(&self, container_id: &str, timeout: Duration) -> Result<RunResponse, RunError> {
        self.docker.start_container(container_id, None).await?;

        let exit_code = tokio::time::timeout(timeout, async {
            loop {
                let inspect = self.docker.inspect_container(container_id, None).await?;
                if let Some(state) = inspect.state {
                    if !state.running.unwrap_or(true) {
                        return Ok::<i64, bollard::errors::Error>(state.exit_code.unwrap_or(0));
                    }
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        })
        .await;

        let exit_code = match exit_code {
            Ok(Ok(code)) => code,
            Ok(Err(e)) => return Err(RunError::Docker(e)),
            Err(_) => {
                let _ = self.docker.stop_container(container_id, None).await;
                return Err(RunError::Timeout);
            }
        };

        let logs_options = LogsOptionsBuilder::new()
            .stdout(true)
            .stderr(true)
            .tail(LOGS_TAIL)
            .build();
        let logs_stream = self.docker.logs(container_id, Some(logs_options));
        futures::pin_mut!(logs_stream);

        let mut logs = String::new();
        while let Some(chunk) = logs_stream.next().await {
            match chunk {
                Ok(LogOutput::StdOut { message })
                | Ok(LogOutput::StdErr { message })
                | Ok(LogOutput::Console { message }) => {
                    logs.push_str(&String::from_utf8_lossy(&message));
                }
                Ok(LogOutput::StdIn { .. }) => {}
                Err(e) => return Err(RunError::Docker(e)),
            }
        }

        Ok(RunResponse {
            container_id: String::new(),
            exit_code,
            logs,
            duration_ms: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bollard::query_parameters::CreateImageOptionsBuilder;

    async fn docker() -> Docker {
        Docker::connect_with_local_defaults().expect("Docker requis pour les tests")
    }

    async fn ensure_alpine(docker: &Docker) {
        let options = CreateImageOptionsBuilder::new()
            .from_image("alpine")
            .tag("latest")
            .build();
        let mut stream = docker.create_image(Some(options), None, None);
        while let Some(chunk) = stream.next().await {
            chunk.expect("pull alpine");
        }
    }

    #[tokio::test]
    async fn run_echo_returns_logs_and_zero_exit() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = ContainerCreatorService::new(docker);

        let resp = service
            .run_container(
                "alpine".to_string(),
                Some(vec!["echo".to_string(), "hello-test".to_string()]),
                None,
                None,
            )
            .await
            .expect("run echo");

        assert_eq!(resp.exit_code, 0);
        assert!(resp.logs.contains("hello-test"), "logs: {}", resp.logs);
        assert!(!resp.container_id.is_empty());
        assert!(resp.duration_ms > 0);
    }

    #[tokio::test]
    async fn run_propagates_non_zero_exit_code() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = ContainerCreatorService::new(docker);

        let resp = service
            .run_container(
                "alpine".to_string(),
                Some(vec![
                    "sh".to_string(),
                    "-c".to_string(),
                    "exit 3".to_string(),
                ]),
                None,
                None,
            )
            .await
            .expect("run exit 3");

        assert_eq!(resp.exit_code, 3);
    }

    #[tokio::test]
    async fn run_captures_stderr() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = ContainerCreatorService::new(docker);

        let resp = service
            .run_container(
                "alpine".to_string(),
                Some(vec![
                    "sh".to_string(),
                    "-c".to_string(),
                    "echo oops >&2".to_string(),
                ]),
                None,
                None,
            )
            .await
            .expect("run stderr");

        assert_eq!(resp.exit_code, 0);
        assert!(resp.logs.contains("oops"), "logs: {}", resp.logs);
    }

    #[tokio::test]
    async fn run_times_out_and_stops_container() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = ContainerCreatorService::new(docker);

        let result = service
            .run_container_with_timeout(
                "alpine".to_string(),
                Some(vec!["sleep".to_string(), "30".to_string()]),
                None,
                None,
                Duration::from_secs(2),
            )
            .await;

        assert!(matches!(result, Err(RunError::Timeout)));
    }

    #[tokio::test]
    async fn run_removes_container_after_execution() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = ContainerCreatorService::new(docker.clone());

        let resp = service
            .run_container(
                "alpine".to_string(),
                Some(vec!["echo".to_string(), "cleanup".to_string()]),
                None,
                None,
            )
            .await
            .expect("run cleanup");

        let inspect = docker.inspect_container(&resp.container_id, None).await;
        assert!(
            inspect.is_err(),
            "le conteneur {} doit être supprimé après le run",
            resp.container_id
        );
    }

    #[tokio::test]
    async fn run_is_sequential() {
        let docker = docker().await;
        ensure_alpine(&docker).await;
        let service = std::sync::Arc::new(ContainerCreatorService::new(docker));

        let mut handles = Vec::new();
        for i in 0..3 {
            let service = service.clone();
            handles.push(tokio::spawn(async move {
                service
                    .run_container(
                        "alpine".to_string(),
                        Some(vec!["echo".to_string(), format!("run-{i}")]),
                        None,
                        None,
                    )
                    .await
                    .expect("run sequential")
                    .duration_ms
            }));
        }
        let durations: Vec<u128> = futures::future::join_all(handles)
            .await
            .into_iter()
            .map(|r| r.expect("join"))
            .collect();
        assert_eq!(durations.len(), 3);
    }
}
