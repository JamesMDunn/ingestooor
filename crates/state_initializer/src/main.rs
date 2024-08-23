use std::{
    path::Path,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    thread,
};

use clap::{Parser, Subcommand};
use itertools::Itertools;
use regex::Regex;
use solana_client::rpc_config::RpcBlockConfig;
use solana_snapshot_etl::{append_vec_iter, archived::ArchiveSnapshotExtractor, SnapshotExtractor};
use std::sync::mpsc;
use step_ingestooor_parsers::state_source::{
    AccountProvider, AccountProviderAccount, StateSource, StateSourceParserManager,
};
use step_ingestooor_sdk::{structs::cache_manager::CacheManager, trait_defs::cache::CacheLike};

const SCHEMA_CHANNEL_BUFFER_SIZE: usize = 5000;
const ACCT_READ_BUFFER_SIZE: usize = 10_000;
const DATA_WRITE_CHUNK_SIZE: usize = 500;

#[derive(Parser)]
pub struct Args {
    /// The name of the parser to run
    #[clap(short, long)]
    parser: String,

    /// The data to pass to the parser, if any.
    /// Interpreted as a `String`, but can be deserialized by the parser (manually) as needed
    #[clap(short, long)]
    data: Option<String>,

    /// The postgress hostname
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

    #[clap(long, env)]
    pub pg_url: Option<String>,

    #[clap(long, env)]
    pub pg_pool_size: Option<usize>,

    #[clap(subcommand)]
    pub target: StateTarget,

    #[clap(long, env, parse(try_from_str), default_value = "false")]
    pub dry_run: bool,
}

#[derive(Subcommand)]
pub enum StateTarget {
    DB(DBTarget),
    Redis(RedisTarget),
}

#[derive(Parser)]
pub struct RedisTarget {
    #[clap(long, env)]
    pub redis_url: String,
}

#[derive(Parser)]
pub struct DBTarget {
    #[clap(long, env)]
    pub snapshot_path: String,

    #[clap(long, env)]
    pub rpc_url: String,

    #[clap(long, env, default_value = "5")]
    pub pg_deadlock_retries: u8,

    #[clap(long, env, parse(try_from_str), default_value = "false")]
    pub dry_run: bool,

    #[clap(long, env, default_value = "1")]
    pub read_threads: usize,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();
    env_logger::init();
    let args = Args::parse();

    // Open db connection to start writing schemas
    log::info!("Setting up postgres connection");
    let mut config = deadpool_postgres::Config::new();

    let pg_pool_size = args.pg_pool_size.unwrap_or(5);
    // You can set url to use a connection string if desired
    if args.pg_url.is_none() {
        config.host = args.pg_host;
    }
    config.url = args.pg_url;

    config.port = args.pg_port;
    config.user = args.pg_user;
    config.password = args.pg_password;
    config.dbname = args.pg_database.clone();
    config.pool = Some(deadpool_postgres::PoolConfig {
        max_size: pg_pool_size,
        ..Default::default()
    });

    let parser_name = args.parser;
    let precursor_data = args.data;
    let dry_run = args.dry_run;

    match args.target {
        StateTarget::DB(db) => {
            init_database(config, db, parser_name, precursor_data, pg_pool_size).await?
        }
        StateTarget::Redis(redis) => {
            init_redis(config, redis, parser_name, precursor_data, dry_run).await?
        }
    };

    Ok(())
}

async fn init_database(
    config: deadpool_postgres::Config,
    db: DBTarget,
    parser_name: String,
    precursor_data: Option<String>,
    pg_pool_size: usize,
) -> anyhow::Result<()> {
    log::info!("PG deadlock retries: {}", db.pg_deadlock_retries);
    log::info!("PG pool size: {}", config.pool.as_ref().unwrap().max_size);
    let data_writer = Arc::new(
        step_ingestooor_engine::data_access::DataWriter::new(config, db.pg_deadlock_retries)
            .await
            .unwrap(),
    );

    // Find the parser matching this name
    log::info!("setting up parser manager");
    let parser = StateSourceParserManager::get_parser_by_name(&parser_name)
        .unwrap_or_else(|| panic!("No parser found with this name! {}", &parser_name));
    let is_single_schema = parser.is_single_schema();

    let (tx, rx) = mpsc::sync_channel(SCHEMA_CHANNEL_BUFFER_SIZE);

    thread::spawn(move || {
        //Setup bank
        let snapshot_path = db.snapshot_path.clone();
        let slot_regex = Regex::new(r"snapshot-(\d+)-").unwrap();
        let slot = slot_regex
            .captures(&snapshot_path)
            .expect("No slot found in snapshot path")
            .get(1)
            .expect("No slot found in snapshot path")
            .as_str()
            .parse::<u64>()
            .expect("Failed to parse slot from snapshot path");

        log::info!("getting block time for slot {}", slot);
        let solana_client = solana_client::rpc_client::RpcClient::new(db.rpc_url);
        let block = solana_client
            .get_block_with_config(
                slot,
                RpcBlockConfig {
                    max_supported_transaction_version: Some(2),
                    ..Default::default()
                },
            )
            .unwrap();
        let block_time = block.block_time.unwrap();
        log::info!("blocktime is: {}", block_time);
        log::info!("setting up snapshot extrator from {}", &snapshot_path);
        let acct_provider = ArchiveSnapshotAccountProvider {
            snapshot_path,
            block_time,
        };

        log::info!("getting state data stream from parser");
        parser.get_state(precursor_data, acct_provider, tx);
    });

    let (data_tx, data_rx) = crossbeam::channel::bounded(pg_pool_size * 2);

    log::info!("starting chunker loop");
    tokio::spawn(async move {
        for schemas in &rx.into_iter().chunks(DATA_WRITE_CHUNK_SIZE) {
            let schemas = schemas.collect::<Vec<_>>();
            data_tx.send(schemas).unwrap();
        }
    });

    log::info!(
        "{} starting data writer tasks",
        if db.dry_run { "[DRY RUN]" } else { "" }
    );
    let cnt = Arc::new(AtomicU64::new(0));
    let tasks = (0..pg_pool_size).map(|_| {
        let data_rx = data_rx.clone();
        let data_writer = data_writer.clone();
        let cnt = cnt.clone();
        tokio::spawn(async move {
            while let Ok(schemas) = data_rx.recv() {
                if !db.dry_run {
                    if is_single_schema {
                        data_writer
                            .write_single_type_no_tx_no_retry(&schemas)
                            .await
                            .unwrap();
                    } else {
                        data_writer
                            .write_many_no_tx_no_retry(&schemas)
                            .await
                            .unwrap();
                    }
                }
                cnt.fetch_add(schemas.len() as u64, Ordering::Relaxed);
                let cnt = cnt.load(Ordering::Relaxed);
                if cnt % (5 * DATA_WRITE_CHUNK_SIZE as u64) == 0 {
                    log::info!(
                        "{} wrote {} schemas",
                        if db.dry_run { "[DRY RUN]" } else { "" },
                        cnt
                    );
                }
            }
        })
    });

    log::info!("waiting for data writer tasks to complete");
    futures::future::join_all(tasks).await;

    log::info!("writing state completed");

    Ok(())
}

async fn init_redis(
    config: deadpool_postgres::Config,
    redis: RedisTarget,
    parser_name: String,
    precursor_data: Option<String>,
    dry_run: bool,
) -> anyhow::Result<()> {
    let data_reader = step_ingestooor_engine::data_access::DataReader::new(config)
        .await
        .unwrap();
    let cache = CacheManager::new(redis.redis_url).await;
    log::info!("setting up parser manager");
    let parser = StateSourceParserManager::get_parser_by_name(&parser_name)
        .unwrap_or_else(|| panic!("No parser found with this name! {}", &parser_name));
    let client = data_reader.get().await?;
    parser
        .get_cache(precursor_data, client, cache, dry_run)
        .await?;

    Ok(())
}

#[derive(Clone, Debug)]
pub struct ArchiveSnapshotAccountProvider {
    snapshot_path: String,
    block_time: i64,
}

impl AccountProvider for ArchiveSnapshotAccountProvider {
    fn get_block_time(&self) -> i64 {
        self.block_time
    }
    fn all_accounts(&self) -> impl Iterator<Item = AccountProviderAccount> {
        let (tx, rx) = mpsc::sync_channel(ACCT_READ_BUFFER_SIZE);

        let path = self.snapshot_path.clone();
        //spawn a thread to read the accounts into a buffer
        std::thread::spawn(move || {
            let mut extractor = ArchiveSnapshotExtractor::open(Path::new(&path)).unwrap();
            let av_iter = extractor.iter().filter_map(|a| a.ok());
            for av in av_iter {
                let accts = append_vec_iter(&av);
                for acct in accts.filter_map(|a| {
                    a.access().map(|b| AccountProviderAccount {
                        pubkey: b.meta.pubkey,
                        account: b.clone_account(),
                    })
                }) {
                    //if all consumers have been dropped, this will err
                    if tx.send(acct).is_err() {
                        break;
                    }
                }
            }
        });

        rx.into_iter()
    }
}
