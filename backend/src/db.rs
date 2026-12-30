use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use tokio_postgres::NoTls;

#[derive(Clone)]
pub struct Database {
    pool: Pool,
}

impl Database {
    /// Reads `DATABASE_URL`. Uses the Supabase pooler (port 6543) and a small
    /// pool because the free tier caps concurrent connections.
    pub fn connect() -> Self {
        let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| {
            tracing::warn!("DATABASE_URL not set — database calls will fail");
            "postgres://postgres@127.0.0.1:5432/postgres".to_string()
        });

        let pg_config: tokio_postgres::Config = url
            .parse()
            .expect("DATABASE_URL is not a valid postgres connection string");

        let mgr_config = ManagerConfig {
            recycling_method: RecyclingMethod::Fast,
        };
        let mgr = Manager::from_config(pg_config, NoTls, mgr_config);
        let pool = Pool::builder(mgr)
            .max_size(5)
            .build()
            .expect("failed to build postgres pool");

        tracing::info!("postgres pool ready (max 5 connections)");
        Self { pool }
    }

    pub fn pool(&self) -> &Pool {
        &self.pool
    }
}
