use crate::db::Database;
use deadpool_postgres::{Manager, Pool};
use tokio_postgres::NoTls;
use tracing::info;

pub struct Database {
    pool: Pool,
}

impl Database {
    pub async fn connect() -> Result<Self, deadpool_postgres::BuildError> {
        let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL required");
        let config: tokio_postgres::Config = database_url.parse().expect("invalid DATABASE_URL");
        let mgr = Manager::new(config, NoTls);
        let pool = Pool::new(mgr, 5); // small pool for 512MB
        info!("database pool connected (max 5 connections)");
        Ok(Self { pool })
    }

    pub fn pool(&self) -> &Pool {
        &self.pool
    }
}

impl Clone for Database {
    fn clone(&self) -> Self {
        Database {
            pool: self.pool.clone(),
        }
    }
}
