use std::{
    rc::Rc,
    sync::{atomic::AtomicBool, Arc},
};

use anyhow::Result;
use clap::Parser;
use data_access::PGDataWriter;
use hybrid_cache_manager::HybridCacheManager;
use log::info;
use step_ingestooor_sdk::utils::step_utils::StepUtils;

mod ch_cache_manager;
mod ch_cache_sql;
mod data_access;
mod hybrid_cache_manager;
mod ingestooor;
mod parser_manager;
mod rabbit_factory;
mod slot_stats;
mod ts_cache_manager;
mod ts_cache_sql;

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct IngestooorArgs {
    #[clap(flatten)]
    pub amqp_params: AMQPParams,
    #[clap(flatten)]
    pub postgres_params: PostgresParams,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_parsing: bool,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_pg_writes: bool,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_clickhouse_writes: bool,

    #[clap(long, env)]
    pub ipfs_url: Option<String>,

    #[clap(flatten)]
    pub clickhouse_params: ClickhouseParams,
}

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct AMQPParams {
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

    /// Set to false to disable auto-delete queues
    #[clap(long, env)]
    pub auto_delete_queues: Option<bool>,
}

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct PostgresParams {
    /// The postgres hostname
    #[clap(long, env)]
    pub pg_host: Option<String>,

    /// The postgres port
    #[clap(long, env)]
    pub pg_port: Option<u16>,

    /// The postgres username
    #[clap(long, env)]
    pub pg_user: Option<String>,

    /// The postgres password
    #[clap(long, env)]
    pub pg_password: Option<String>,

    /// The postgres database
    #[clap(long, env)]
    pub pg_database: Option<String>,

    /// The postgres data_writer pool size
    #[clap(long, env)]
    pub pg_pool_size: Option<usize>,

    // The cache pool size
    #[clap(long, env, default_value = "3")]
    pub pg_cache_pool_size: usize,

    /// The postgres port
    #[clap(long, env, default_value = "5")]
    pub pg_deadlock_retries: u8,
}

#[derive(Parser, PartialEq, Eq, Debug)]
pub struct ClickhouseParams {
    #[clap(long, env)]
    pub clickhouse_url: String,

    #[clap(long, env)]
    pub clickhouse_user: String,

    #[clap(long, env)]
    pub clickhouse_password: Option<String>,

    #[clap(long, env, default_value = "default")]
    pub clickhouse_database: String,

    /// See https://docs.rs/clickhouse/latest/clickhouse/inserter/struct.Inserter.html#method.with_period_bias
    /// Default 0.05 (5%)
    #[clap(long, env, default_value = "500")]
    pub clickhouse_period_bias_bps: u16,

    /// The maximum flush time in milliseconds
    #[clap(long, env, default_value = "25000")]
    pub clickhouse_max_flush_ms: u64,
}

#[tokio::main]
async fn main() -> Result<()> {
    dotenv::dotenv().ok();
    env_logger::init();

    //setup metrics
    if let Err(e) = step_common_rust::init_metrics("Ingestooor").await {
        log::error!("Error initializing metrics: {}", e);
    }

    let args = IngestooorArgs::parse();

    let amqp_params = args.amqp_params;
    let queue_info = rabbit_factory::get_queue_info(
        amqp_params.rabbitmq_queue_prefix,
        amqp_params.rabbitmq_exchange,
        amqp_params.debug_user.clone(),
        amqp_params.debug_exchange,
        amqp_params.auto_delete_queues,
    );

    //create rabbit dooot
    let rabbit_connection = rabbit_factory::connect_to_rabbit(&amqp_params.rabbitmq_url).await?;
    //build up the names of queues and such
    //assert the dooot on the rabbit server (creates exchanges, queues, and bindings)
    rabbit_factory::assert_amqp_topology(&rabbit_connection, &queue_info).await?;

    // setup step utils
    let step_utils = Rc::new(StepUtils::new(args.ipfs_url));

    //setup postgres for writing
    let pg_params = args.postgres_params;
    let data_writer = if pg_params.pg_host.is_some() {
        info!("Setting up postgres connection");
        let mut config = deadpool_postgres::Config::new();
        config.host.clone_from(&pg_params.pg_host);
        config.port = pg_params.pg_port;
        config.user.clone_from(&pg_params.pg_user);
        config.password.clone_from(&pg_params.pg_password);
        config.dbname.clone_from(&pg_params.pg_database);
        let max_pool_size = pg_params.pg_pool_size.unwrap_or(5);
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: max_pool_size,
            ..Default::default()
        });
        info!("PG deadlock retries: {}", pg_params.pg_deadlock_retries);
        info!("PG pool size: {}", max_pool_size);
        let data_writer = PGDataWriter::new(config, pg_params.pg_deadlock_retries).await?;
        Some(data_writer)
    } else {
        None
    };

    // setup postgres for caching
    let cache_pg_client = if pg_params.pg_host.is_some() {
        let mut config = deadpool_postgres::Config::new();
        config.host.clone_from(&pg_params.pg_host);
        config.port = pg_params.pg_port;
        config.user.clone_from(&pg_params.pg_user);
        config.password.clone_from(&pg_params.pg_password);
        config.dbname.clone_from(&pg_params.pg_database);
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: pg_params.pg_cache_pool_size,
            ..Default::default()
        });
        Some(config)
    } else {
        None
    };

    // Setup clickhouse, don't connect if clickhouse_writes is false;
    let clickhouse_client = if args.enable_clickhouse_writes {
        let clickhouse_params = &args.clickhouse_params;
        let mut client = clickhouse::Client::default()
            .with_url(clickhouse_params.clickhouse_url.clone())
            .with_user(clickhouse_params.clickhouse_user.clone());

        if let Some(password) = clickhouse_params.clickhouse_password.clone() {
            client = client.with_password(password);
        }
        Some(client)
    } else {
        None
    };

    let cache_manager =
        Arc::new(HybridCacheManager::new_manager(cache_pg_client, clickhouse_client.clone()).await);

    let term_signal_incoming = Arc::new(AtomicBool::new(false));
    let term_signal_dooot = Arc::new(AtomicBool::new(false));
    let term_signal_clickhouse = Arc::new(AtomicBool::new(false));

    let ch_period_bias_pct = args.clickhouse_params.clickhouse_period_bias_bps as f64 / 10000.0;
    let ch_max_flush_ms = args.clickhouse_params.clickhouse_max_flush_ms;

    //start our tasks to do work
    let ingestooor = ingestooor::Ingestooor::new(
        rabbit_connection,
        cache_manager,
        queue_info,
        data_writer,
        clickhouse_client,
        ch_period_bias_pct,
        ch_max_flush_ms,
        amqp_params.debug_user.clone(),
        amqp_params.rabbitmq_prefetch.unwrap_or(1),
        step_utils,
        term_signal_incoming,
        term_signal_dooot,
        term_signal_clickhouse,
    )?;

    log::info!("Enable parsing: {}", args.enable_parsing);
    log::info!("Enable db writes: {}", args.enable_pg_writes);
    log::info!(
        "Enable clickhouse writes: {}",
        args.enable_clickhouse_writes
    );

    let fut_ingestooor = ingestooor.run(
        args.enable_parsing,
        args.enable_pg_writes,
        args.enable_clickhouse_writes,
    );

    //run the ingestooor!
    fut_ingestooor.await?;

    Ok(())
}
