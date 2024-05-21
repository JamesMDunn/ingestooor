use std::{rc::Rc, sync::Arc};

use anyhow::Result;
use clap::Parser;
use log::info;
use solana_client::nonblocking::rpc_client::RpcClient;
use step_ingestooor_sdk::{
    rpc::RpcInstance, structs::cache_manager::CacheManager, trait_defs::cache::CacheLike,
    utils::step_utils::StepUtils,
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

    /// The postgress port
    #[clap(long, env, default_value = "5")]
    pub pg_deadlock_retries: u8,

    #[clap(long, env)]
    pub redis_url: String,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_parsing: bool,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_db_writes: bool,

    #[clap(long, env)]
    pub rpc_url: String,

    #[clap(long, env)]
    pub ipfs_url: Option<String>,

    /// Set to false to disable auto-delete queues
    #[clap(long, env)]
    pub auto_delete_queues: Option<bool>,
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
        args.auto_delete_queues,
    );

    //create rabbit schema
    let rabbit_connection = rabbit_factory::connect_to_rabbit(&args.rabbitmq_url).await?;
    //build up the names of queues and such
    //assert the schema on the rabbit server (creates exchanges, queues, and bindings)
    rabbit_factory::assert_rabbit_schema(&rabbit_connection, &queue_info).await?;

    //setup rpc
    let rpc_client: RpcInstance = Arc::new(RpcClient::new(args.rpc_url.to_string()));

    //setup redis
    let cache_manager = Arc::new(Mutex::new(CacheManager::new(args.redis_url).await));

    // setup step utils
    let step_utils = Rc::new(StepUtils::new(args.ipfs_url));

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
        info!("PG deadlock retries: {}", args.pg_deadlock_retries);
        info!("PG pool size: {}", config.pool.as_ref().unwrap().max_size);
        let data_writer = data_access::DataWriter::new(config, args.pg_deadlock_retries).await?;
        Some(data_writer)
    } else {
        None
    };

    //setup metrics
    if let Err(e) = init_metrics().await {
        log::error!("Error initializing metrics: {}", e);
    }

    //start our tasks to do work
    let ingestooor = ingestooor::Ingestooor::new(
        rabbit_connection,
        rpc_client,
        cache_manager,
        queue_info,
        data_writer,
        args.debug_user.clone(),
        args.rabbitmq_prefetch.unwrap_or(1),
        step_utils,
    )?;
    log::info!("Enable parsing: {}", args.enable_parsing);
    log::info!("Enable db writes: {}", args.enable_db_writes);
    let fut_ingestooor = ingestooor.run(args.enable_parsing, args.enable_db_writes);

    //run the ingestooor!
    fut_ingestooor.await?;

    Ok(())
}

async fn init_metrics() -> Result<()> {
    //check if we're running as a task in aws
    let u = std::env::var("ECS_CONTAINER_METADATA_URI")
        .map_err(|_| anyhow::anyhow!("Not logging metrics: Not running in AWS"))?;

    log::info!("Running in AWS");

    let j = reqwest::get(u)
        .await
        .map_err(|e| anyhow::anyhow!("Error fetching metadata: {e}"))?
        .json::<serde_json::Value>()
        .await
        .map_err(|e| anyhow::anyhow!("Error parsing metadata: {e}"))?;

    log::debug!("Metadata: {:?}", j);

    let m = j
        .as_object()
        .and_then(|v| v.get("Labels"))
        .and_then(|v| v.as_object())
        .ok_or_else(|| anyhow::anyhow!("No metrics found"))?;

    log::debug!("Metrics: {:?}", m);

    let c = m
        .get("com.amazonaws.ecs.task-definition-family")
        .and_then(|v| v.as_str())
        .ok_or_else(|| anyhow::anyhow!("Cluster or task not found"))?;

    log::info!("Setting up AWS logging with namespace: {}", c);

    metrics_cloudwatch::Builder::new()
        .await
        .cloudwatch_namespace("Ingestooor")
        .default_dimension("Task Family", c.to_string())
        .init_thread(metrics_cloudwatch::metrics::set_boxed_recorder)
        .map_err(|e| anyhow::anyhow!("Error initializing cloudwatch collector: {}", e))?;

    log::info!("Cloudwatch collector initialized");

    Ok(())
}
