use actix_web::{HttpResponse, Responder, get, post, web};
use crate::services::{ContainerCreatorService, ContainerViewerService, RunError};
use serde_derive::Deserialize;

#[get("/healthcheck")]
async fn healthcheck(container_service: web::Data<ContainerViewerService>) -> impl Responder {
    match container_service.is_docker_running().await {
        true => HttpResponse::Ok().body("OK"),
        false => HttpResponse::ServiceUnavailable().body("Docker not running"),
    }
}

#[get("/")]
async  fn home() -> impl Responder {
    HttpResponse::Ok().body("welcome home")
}


#[derive(Deserialize)]
struct StatusParam {
    status : Option<String>
}

#[get("/containers")]
async fn list_running_containers(container_service: web::Data<ContainerViewerService>, status: web::Query<StatusParam>) -> impl Responder {
    let result = if let Some(status) = &status.status {
        container_service.list_containers_by_status(status.clone()).await
    } else {
        container_service.list_all_containers().await
    };
    match result {
        Ok(containers) => HttpResponse::Ok().json(containers),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}


#[derive(Deserialize)]
struct CreateBody {
    image : Option<String>,
    cmd : Option<Vec<String>>,
    name : Option<String>,
    platform : Option<String>
}

#[post("/up")]
async fn create_container(container_service: web::Data<ContainerCreatorService>, body: web::Json<CreateBody>) -> impl Responder {
    let Some(image) = body.image.clone() else {
        return HttpResponse::BadRequest().body("`image` is required");
    };

    match container_service.run_container(image, body.cmd.clone(), body.name.clone(), body.platform.clone()).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(RunError::Timeout) => HttpResponse::GatewayTimeout().body("execution timed out after 60s"),
        Err(e) => HttpResponse::InternalServerError().body(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, test};
    use bollard::Docker;
    use bollard::query_parameters::CreateImageOptionsBuilder;
    use futures::StreamExt;

    async fn pull_alpine(docker: &Docker) {
        let options = CreateImageOptionsBuilder::new()
            .from_image("alpine")
            .tag("latest")
            .build();
        let mut stream = docker.create_image(Some(options), None, None);
        while let Some(chunk) = stream.next().await {
            chunk.expect("pull alpine");
        }
    }

    #[actix_web::test]
    async fn home_returns_welcome_home() {
        let app = test::init_service(App::new().service(home)).await;
        let req = test::TestRequest::get().uri("/").to_request();
        let resp = test::call_service(&app, req).await;
        assert!(resp.status().is_success());
        let body = test::read_body(resp).await;
        assert_eq!(body, "welcome home");
    }

    #[actix_web::test]
    async fn healthcheck_ok_when_docker_running() {
        let docker = Docker::connect_with_local_defaults().expect("Docker requis");
        let viewer = web::Data::new(ContainerViewerService::new(docker));
        let app = test::init_service(App::new().app_data(viewer).service(healthcheck)).await;
        let req = test::TestRequest::get().uri("/healthcheck").to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), 200);
        let body = test::read_body(resp).await;
        assert_eq!(body, "OK");
    }

    #[actix_web::test]
    async fn up_without_image_returns_400() {
        let docker = Docker::connect_with_local_defaults().expect("Docker requis");
        let creator = web::Data::new(ContainerCreatorService::new(docker));
        let app = test::init_service(
            App::new().app_data(creator).service(create_container),
        )
        .await;
        let req = test::TestRequest::post()
            .uri("/up")
            .insert_header(("Content-Type", "application/json"))
            .set_payload(r#"{"cmd":["echo","x"]}"#)
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), 400);
    }

    #[actix_web::test]
    async fn up_nominal_returns_run_json() {
        let docker = Docker::connect_with_local_defaults().expect("Docker requis");
        pull_alpine(&docker).await;
        let creator = web::Data::new(ContainerCreatorService::new(docker));
        let app = test::init_service(
            App::new().app_data(creator).service(create_container),
        )
        .await;
        let req = test::TestRequest::post()
            .uri("/up")
            .insert_header(("Content-Type", "application/json"))
            .set_payload(r#"{"image":"alpine","cmd":["echo","hi-route"]}"#)
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), 200);
        let body = test::read_body(resp).await;
        let body = String::from_utf8_lossy(&body);
        assert!(body.contains("\"exit_code\":0"), "body: {body}");
        assert!(body.contains("hi-route"), "body: {body}");
        assert!(body.contains("\"container_id\""), "body: {body}");
        assert!(body.contains("\"duration_ms\""), "body: {body}");
    }
}