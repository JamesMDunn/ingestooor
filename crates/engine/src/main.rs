use std::{
    rc::Rc,
    sync::{atomic::AtomicBool, Arc},
};

use anyhow::Result;
use clap::Parser;
use log::info;
use step_ingestooor_sdk::{trait_defs::cache::TimeSeriesCacheLike, utils::step_utils::StepUtils};
use ts_cache_manager::TsCacheManager;

mod data_access;
mod ingestooor;
mod parser_manager;
mod rabbit_factory;
mod slot_stats;
mod ts_cache_manager;
mod ts_cache_sql;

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

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_parsing: bool,

    #[clap(long, env, parse(try_from_str), default_value = "true")]
    pub enable_db_writes: bool,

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

    //setup metrics
    if let Err(e) = step_common_rust::init_metrics("Ingestooor").await {
        log::error!("Error initializing metrics: {}", e);
    }

    let args = IngestooorArgs::parse();

    let queue_info = rabbit_factory::get_queue_info(
        args.rabbitmq_queue_prefix,
        args.rabbitmq_exchange,
        args.debug_user.clone(),
        args.debug_exchange,
        args.auto_delete_queues,
    );

    //create rabbit dooot
    let rabbit_connection = rabbit_factory::connect_to_rabbit(&args.rabbitmq_url).await?;
    //build up the names of queues and such
    //assert the dooot on the rabbit server (creates exchanges, queues, and bindings)
    rabbit_factory::assert_rabbit_dooot(&rabbit_connection, &queue_info).await?;

    // setup step utils
    let step_utils = Rc::new(StepUtils::new(args.ipfs_url));

    //setup postgres for writing
    let data_writer = if args.pg_host.is_some() {
        info!("Setting up postgres connection");
        let mut config = deadpool_postgres::Config::new();
        config.host.clone_from(&args.pg_host);
        config.port = args.pg_port;
        config.user.clone_from(&args.pg_user);
        config.password.clone_from(&args.pg_password);
        config.dbname.clone_from(&args.pg_database);
        let max_pool_size = args.pg_pool_size.unwrap_or(5);
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: max_pool_size,
            ..Default::default()
        });
        info!("PG deadlock retries: {}", args.pg_deadlock_retries);
        info!("PG pool size: {}", max_pool_size);
        let data_writer = data_access::DataWriter::new(config, args.pg_deadlock_retries).await?;
        Some(data_writer)
    } else {
        None
    };

    // setup postgres for caching
    let cache_pg_client = if args.pg_host.is_some() {
        let mut config = deadpool_postgres::Config::new();
        config.host.clone_from(&args.pg_host);
        config.port = args.pg_port;
        config.user.clone_from(&args.pg_user);
        config.password.clone_from(&args.pg_password);
        config.dbname.clone_from(&args.pg_database);
        config.pool = Some(deadpool_postgres::PoolConfig {
            max_size: args.pg_cache_pool_size,
            ..Default::default()
        });
        Some(config)
    } else {
        None
    };

    let cache_manager = Arc::new(TsCacheManager::new(cache_pg_client).await);

    let term_signal_incoming = Arc::new(AtomicBool::new(false));
    let term_signal_dooot = Arc::new(AtomicBool::new(false));

    //start our tasks to do work
    let ingestooor = ingestooor::Ingestooor::new(
        rabbit_connection,
        cache_manager,
        queue_info,
        data_writer,
        args.debug_user.clone(),
        args.rabbitmq_prefetch.unwrap_or(1),
        step_utils,
        term_signal_incoming,
        term_signal_dooot,
    )?;
    log::info!("Enable parsing: {}", args.enable_parsing);
    log::info!("Enable db writes: {}", args.enable_db_writes);
    let fut_ingestooor = ingestooor.run(args.enable_parsing, args.enable_db_writes);

    //run the ingestooor!
    fut_ingestooor.await?;

    Ok(())
}
