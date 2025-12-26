use axum::{Router, routing::get};
use deadpool_lapin::{Config, Runtime};
use membership::api::http::{AppState, app};
use membership::application::handlers::CommandHandler;
use membership::infrastructure::persistence::postgres::PostgresSubscriptionRepository;
use metrics_exporter_prometheus::PrometheusBuilder;
use opentelemetry::global;
use redis::Client as RedisClient;
use sqlx::postgres::PgPoolOptions;
use std::env;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Setup Environment
    dotenv::dotenv().ok();

    // 2. Setup Observability
    init_tracing()?;
    let metrics_handle = init_metrics()?;

    let database_url = env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let redis_url = env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".to_string());
    let rabbitmq_url = env::var("RABBITMQ_URL")
        .unwrap_or_else(|_| "amqp://user:password@localhost:5672".to_string());

    // 3. Setup Infrastructure
    let db_pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&db_pool).await?;

    let redis_client = RedisClient::open(redis_url)?;

    let mut cfg = Config::default();
    cfg.url = Some(rabbitmq_url);
    let rabbit_pool = cfg.create_pool(Some(Runtime::Tokio1))?;

    // 4. Setup Application
    let repository = PostgresSubscriptionRepository::new(db_pool);
    let command_handler = CommandHandler::new(
        Arc::new(repository),
        Some(redis_client.clone()),
        Some(rabbit_pool.clone()),
    );
    let state = Arc::new(AppState {
        command_handler,
        redis_client,
        rabbit_pool,
    });

    let app_router = app(state);
    let app = Router::new().merge(app_router).route(
        "/metrics",
        get(move || std::future::ready(metrics_handle.render())),
    );

    let listener = TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("Listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;

    Ok(())
}

fn init_tracing() -> Result<(), Box<dyn std::error::Error>> {
    global::set_text_map_propagator(opentelemetry_sdk::propagation::TraceContextPropagator::new());

    let tracer = opentelemetry_otlp::new_pipeline()
        .tracing()
        .with_exporter(opentelemetry_otlp::new_exporter().tonic())
        .install_batch(opentelemetry_sdk::runtime::Tokio)?;

    let opentelemetry = tracing_opentelemetry::layer().with_tracer(tracer);

    tracing_subscriber::registry()
        .with(tracing_subscriber::EnvFilter::new(
            std::env::var("RUST_LOG").unwrap_or_else(|_| "info".into()),
        ))
        .with(opentelemetry)
        .with(tracing_subscriber::fmt::layer())
        .try_init()?;

    Ok(())
}

fn init_metrics()
-> Result<metrics_exporter_prometheus::PrometheusHandle, Box<dyn std::error::Error>> {
    let builder = PrometheusBuilder::new();
    let handle = builder.install_recorder()?;
    Ok(handle)
}
