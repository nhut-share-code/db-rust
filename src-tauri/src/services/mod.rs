pub mod mongodb;
pub mod mysql;
pub mod php;
pub mod postgres;
pub mod redis;

use std::collections::HashMap;
use std::sync::Arc;

use crate::core::traits::ManagedService;

/// Builds the default registry of all supported portable services.
pub fn build_default_registry() -> HashMap<String, Arc<dyn ManagedService>> {
    let services: Vec<Arc<dyn ManagedService>> = vec![
        Arc::new(php::PhpService),
        Arc::new(mysql::MysqlService),
        Arc::new(postgres::PostgresService),
        Arc::new(mongodb::MongodbService),
        Arc::new(redis::RedisService),
    ];

    services
        .into_iter()
        .map(|s| (s.id().to_string(), s))
        .collect()
}
