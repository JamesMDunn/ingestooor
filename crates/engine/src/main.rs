use std::sync::Arc;

use anyhow::Result;
use clap::Parser;
use log::info;
use solana_client::nonblocking::rpc_client::RpcClient;
use step_ingestooor_sdk::{
    cache::{CacheInstance, CacheManager},
    rpc::RpcInstance,
};
use tokio::sync::Mutex;

mod data_access;
mod ingestooor;
mod parser_manager;
mod rabbit_factory;
mod slot_stats;

#[derive(Parser, PartialEq, Debug)]
pub struct IngestooorArgs {
    /// The address of an AMQP server to connect to
    #[clap(long, env)]
    pub rabbitmq_url: String,

    /// The queue prefix
    #[clap(long, env)]
    pub rabbitmq_queue_prefix: String,

    /// The exchange to use
    #[clap(long, env)]
    pub rabbitmq_exchange: String,

    /// Debug exchange. If true, the exchange will be created with the debug suffix
    #[clap(long, env, parse(try_from_str), default_value = "false")]
    pub debug_exchange: bool,

    /// Debug user name. If not defined then no suffix is used
    #[clap(long, env)]
    pub debug_user: Option<String>,

    /// The rabbitMQ prefetch count to use when reading from queues
    /// This loosely translates to # simultaneous messages being processed
    #[clap(long, env)]
    pub rabbitmq_prefetch: Option<u16>,

    /// The postgress hostname
    #[clap(long, env)]
    pub pg_host: Option<String>,

    /// The postgress port
    #[clap(long, env)]
    pub pg_port: Option<u16>,

    /// The postgress username
    #[clap(long, env)]
    pub pg_user: Option<String>,

    /// The postgress password
    #[clap(long, env)]
    pub pg_password: Option<String>,

    /// The postgress database
    #[clap(long, env)]
    pub pg_database: Option<String>,

    /// The postgress port
    #[clap(long, env)]
    pub pg_pool_size: Option<usize>,

    #[clap(long, env)]
    pub redis_url: String,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_parsing: bool,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_db_writes: bool,

    #[clap(long, env)]
    pub rpc_url: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv::dotenv().ok();
    env_logger::init();

    let args = IngestooorArgs::parse();

    let queue_info = rabbit_factory::get_queue_info(
        args.rabbitmq_queue_prefix,
        args.rabbitmq_exchange,
        args.debug_user.clone(),
        args.debug_exchange,
    );

    //create rabbit schema
    let rabbit_connection = rabbit_factory::connect_to_rabbit(&args.rabbitmq_url).await?;
    //build up the names of queues and such
    //assert the schema on the rabbit server (creates exchanges, queues, and bindings)
    rabbit_factory::assert_rabbit_schema(&rabbit_connection, &queue_info).await?;

    //setup rpc
    let rpc_client: RpcInstance = Arc::new(RpcClient::new(args.rpc_url.to_string()));

    //setup redis
    let cache_manager: CacheInstance =
        Arc::new(Mutex::new(CacheManager::new(args.redis_url).await));

    //setup postgres
    let data_writer = if args.pg_host.is_some() {
        info!("Setting up postgres connection");
        let mut config = deadpool_postgres::Config::new();
        config.host = args.pg_host;
        config.port = args.pg_port;
        config.user = args.pg_user;
        config.password = args.pg_password;
        config.dbname = args.pg_database;
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: args.pg_pool_size.unwrap_or(5),
            ..Default::default()
        });
        let data_writer = data_access::DataWriter::new(config).await?;
        Some(data_writer)
    } else {
        None
    };

    //setup metrics
    init_metrics().await;

    //start our tasks to do work
    let ingestooor = ingestooor::Ingestooor::new(
        rabbit_connection,
        rpc_client,
        cache_manager,
        queue_info,
        data_writer,
        args.debug_user.clone(),
        args.rabbitmq_prefetch.unwrap_or(1),
    )?;
    log::info!("Enable parsing: {}", args.enable_parsing);
    log::info!("Enable db writes: {}", args.enable_db_writes);
    let fut_ingestooor = ingestooor.run(args.enable_parsing, args.enable_db_writes);

    //run the ingestooor!
    fut_ingestooor.await?;

    Ok(())
}

async fn init_metrics() {
    //check if we're running as a task in aws
    match std::env::var("ECS_CONTAINER_METADATA_URI") {
        Ok(u) => {
            log::warn!("Running in AWS");
            let json = reqwest::get(u).await;
            match json {
                Ok(j) => {
                    let j = j.json::<serde_json::Value>().await;
                    match j {
                        Ok(j) => {
                            log::debug!("Metadata: {:?}", j);
                            let m_obj = j
                                .as_object()
                                .and_then(|v| v.get("Labels"))
                                .and_then(|v| v.as_object())
                                .and_then(|v| v.get("metrics"))
                                .and_then(|v| v.as_object());
                            match m_obj {
                                Some(m) => {
                                    log::debug!("Metrics: {:?}", m);
                                    let cluster_name =
                                        m.get("com.amazonaws.ecs.cluster").and_then(|v| v.as_str());
                                    let task_arn = m
                                        .get("com.amazonaws.ecs.task-arn")
                                        .and_then(|v| v.as_str());
                                    match (cluster_name, task_arn) {
                                        (Some(c), Some(t)) => {
                                            log::warn!("Cluster: {}", c);
                                            log::warn!("Task: {}", t);
                                            let metrics =
                                                metrics_cloudwatch_embedded::Builder::new()
                                                    .cloudwatch_namespace("Ingestooor")
                                                    .with_dimension("cluster", c.to_string())
                                                    .with_dimension("task", t.to_string())
                                                    .init();
                                            match metrics {
                                                Ok(_m) => {
                                                    log::warn!("Cloudwatch collector initialized");
                                                }
                                                Err(e) => {
                                                    log::error!("Error initializing cloudwatch collector: {}", e);
                                                }
                                            }
                                        }
                                        _ => {
                                            log::error!("Cluster or task not found");
                                        }
                                    }
                                }
                                None => {
                                    log::error!("No metrics found");
                                }
                            }
                        }
                        Err(e) => {
                            log::error!("Error parsing metadata: {}", e);
                        }
                    }
                }
                Err(e) => {
                    log::error!("Error fetching metadata: {}", e);
                }
            }
        }
        Err(_) => {
            log::warn!("Not logging metrics: Not running in AWS");
        }
    }
}
